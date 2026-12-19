use crate::{charging, level};
use battery_hud::model::{DeviceId, Kind, Level};
use battery_hud::razer::{Port, Reader};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const VIPER: u16 = 0x00A6;
const KEYBOARD: u16 = 0x0296;

/// A device that only answers to one transaction number. All reports have the leading report number 0.
struct Fake {
    product: u16,
    transaction: u8,
    battery: u8,
    charging: u8,
    /// Replies to give before the real one: "busy", or the answer to another program.
    first: Vec<[u8; 2]>,
    status: u8,
    asked: Vec<Vec<u8>>,
}

#[derive(Clone)]
struct Shared(Arc<Mutex<Fake>>);

impl Port for Shared {
    fn product(&self) -> u16 { self.0.lock().unwrap().product }

    fn name(&self) -> Option<String> { Some("Razer Viper V2 Pro".into()) }

    fn set(&self, report: &[u8]) -> bool {
        self.0.lock().unwrap().asked.push(report.to_vec());
        true
    }

    fn get(&self, report: &mut [u8]) -> bool {
        let mut fake = self.0.lock().unwrap();
        let request = fake.asked.last().unwrap().clone();
        report.copy_from_slice(&request);
        if !fake.first.is_empty() {
            let [status, command] = fake.first.remove(0);
            (report[1], report[8]) = (status, command);
        } else if request[2] != fake.transaction && fake.status == 2 {
            report[1] = 4; // no answer
        } else {
            report[1] = fake.status;
            report[10] = if request[8] == 0x80 { fake.battery } else { fake.charging };
        }
        report[89] = report[3..89].iter().fold(0, |sum, byte| sum ^ byte);
        true
    }
}

fn device(product: u16, transaction: u8, battery: u8) -> Shared {
    let fake = Fake { product, transaction, battery, charging: 0, first: Vec::new(), status: 2, asked: Vec::new() };
    Shared(Arc::new(Mutex::new(fake)))
}

fn reader(kind: Kind, device: &Shared) -> Reader {
    let device = device.clone();
    Reader::new(kind, Duration::ZERO, move || vec![Box::new(device.clone()) as Box<dyn Port>])
}

fn read(kind: Kind, device: &Shared) -> Option<Level> {
    reader(kind, device).find().first().map(|found| found.status.level)
}

#[test]
fn mouse_is_asked_for_its_battery_and_name() {
    let viper = device(VIPER, 0x1F, 0x80);
    let found = reader(Kind::Mouse, &viper).find();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, DeviceId::Usb { maker: 0x1532, product: VIPER });
    assert_eq!((found[0].status.level, found[0].status.name.as_deref()), (level(50), Some("Viper V2 Pro")));

    let asked = &viper.0.lock().unwrap().asked[0];
    assert_eq!(asked.len(), 91);
    assert_eq!(asked[..10], [0, 0, 0x1F, 0, 0, 0, 2, 7, 0x80, 0]);
    assert_eq!(asked[89..], [0x85, 0]); // checksum
}

#[test]
fn charging_is_asked_for_too() {
    let viper = device(VIPER, 0x1F, 0xFF);
    viper.0.lock().unwrap().charging = 1;
    assert_eq!(read(Kind::Mouse, &viper), Some(charging(100)));
}

#[test]
fn older_models_use_other_transaction_numbers() {
    assert_eq!(read(Kind::Mouse, &device(VIPER, 0x3F, 0x80)), Some(level(50)));
    assert_eq!(read(Kind::Mouse, &device(VIPER, 0xFF, 0x80)), Some(level(50)));
    assert_eq!(read(Kind::Keyboard, &device(KEYBOARD, 0x9F, 0x80)), Some(level(50)));
}

#[test]
fn the_number_that_worked_is_used_first_next_time() {
    let viper = device(VIPER, 0xFF, 0x80);
    let mut reader = reader(Kind::Mouse, &viper);
    reader.find();
    viper.0.lock().unwrap().asked.clear();
    reader.find();
    assert_eq!(viper.0.lock().unwrap().asked[0][2], 0xFF);
}

#[test]
fn waits_while_the_device_is_busy_and_skips_answers_to_other_programs() {
    let viper = device(VIPER, 0x1F, 0x80);
    viper.0.lock().unwrap().first = vec![[1, 0x80], [2, 0x85]];
    assert_eq!(read(Kind::Mouse, &viper), Some(level(50)));
}

#[test]
fn sleeping_mouse_is_left_out_but_asked_again() {
    let viper = device(VIPER, 0x1F, 0);
    let mut reader = reader(Kind::Mouse, &viper);
    assert!(reader.find().is_empty());
    viper.0.lock().unwrap().battery = 0x80;
    assert_eq!(reader.find().len(), 1);
}

/// Then its receiver reports a timeout, whatever the transaction number is.
#[test]
fn mouse_that_does_not_answer_its_receiver_is_asked_again() {
    let viper = device(VIPER, 0, 0x80);
    let mut reader = reader(Kind::Mouse, &viper);
    assert!(reader.find().is_empty());
    viper.0.lock().unwrap().transaction = 0x1F;
    assert_eq!(reader.find().len(), 1);
}

/// Most Razer devices are wired.
#[test]
fn device_without_battery_is_only_asked_once() {
    let viper = device(VIPER, 0x1F, 0x80);
    viper.0.lock().unwrap().status = 5; // not supported
    let mut reader = reader(Kind::Mouse, &viper);
    assert!(reader.find().is_empty());
    viper.0.lock().unwrap().asked.clear();
    assert!(reader.find().is_empty());
    assert!(viper.0.lock().unwrap().asked.is_empty());
}

#[test]
fn mice_and_keyboards_are_kept_apart() {
    assert_eq!(read(Kind::Keyboard, &device(VIPER, 0x1F, 0x80)), None);
    assert_eq!(read(Kind::Mouse, &device(KEYBOARD, 0x9F, 0x80)), None);
    assert_eq!(read(Kind::Mouse, &device(0x0A55, 0x1F, 0x80)), None); // a headset
}
