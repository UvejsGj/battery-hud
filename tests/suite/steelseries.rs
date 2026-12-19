use crate::{charging, hex, level};
use battery_hud::logitech::{OnReport, Transport};
use battery_hud::model::{DeviceId, Kind, Level};
use battery_hud::steelseries::{headsets, mice};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A connected device. `sends` are all reports that arrive after a request, as Windows gives them.
struct Fake {
    product: u16,
    sends: Vec<Vec<u8>>,
    requests: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Transport for Fake {
    fn product(&self) -> u16 { self.product }

    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, _: Duration) -> Option<Vec<u8>> {
        self.requests.lock().unwrap().push(report.to_vec());
        self.sends.iter().find(|r| is_reply(r)).cloned()
    }

    fn listen(&self, _: OnReport) {}
}

type Ask = fn(&dyn Fn(&[(u16, u8)]) -> Vec<Box<dyn Transport>>) -> Vec<battery_hud::model::Found>;

/// Connects one device and returns what is found, and what was sent to it.
fn connect(ask: Ask, product: u16, interface: u8, sends: &[&str]) -> (Option<(String, Level)>, Vec<Vec<u8>>) {
    let requests = Arc::default();
    let found = ask(&|wanted| {
        if !wanted.contains(&(product, interface)) {
            return Vec::new();
        }
        let sends = sends.iter().map(|r| hex(r)).collect();
        vec![Box::new(Fake { product, sends, requests: Arc::clone(&requests) })]
    });
    assert!(found.iter().all(|f| f.id == DeviceId::Usb { maker: 0x1038, product }));
    let device = found.into_iter().next().map(|f| (f.status.name.unwrap(), f.status.level));
    (device, std::mem::take(&mut *requests.lock().unwrap()))
}

fn mouse(product: u16, interface: u8, sends: &[&str]) -> Option<(String, Level)> {
    connect(mice, product, interface, sends).0
}

fn headset(product: u16, interface: u8, reply: &str) -> Option<Level> {
    connect(headsets, product, interface, &[reply]).0.map(|(_, level)| level)
}

fn named(name: &str, level: Level) -> Option<(String, Level)> { Some((name.into(), level)) }

#[test]
fn aerox_and_prime_count_in_steps_of_five() {
    let (found, sent) = connect(mice, 0x1838, 3, &["00 D2 0F"]);
    assert_eq!((found, sent), (named("AEROX 3", level(70)), vec![vec![0, 0xD2]]));
    let (found, sent) = connect(mice, 0x183A, 3, &["00 92 95"]); // the same mouse on its cable
    assert_eq!((found, sent), (named("AEROX 3", charging(100)), vec![vec![0, 0x92]]));
    assert_eq!(mouse(0x1848, 3, &["00 D2 01"]), named("PRIME MINI", level(0)));
}

#[test]
fn newer_aerox_gives_a_percentage() {
    assert_eq!(mouse(0x1890, 3, &["00 D2 00 2D"]), named("AEROX 3", level(45)));
    assert_eq!(mouse(0x1892, 3, &["00 92 01 5F"]), named("AEROX 3", charging(95)));
}

#[test]
fn rival_mice() {
    assert_eq!(mouse(0x1830, 3, &["00 3F 00 01"]), named("RIVAL 3", charging(63)));
    assert_eq!(mouse(0x1726, 0, &["00 3F 00 00"]), named("RIVAL 650", level(63)));
    assert_eq!(mouse(0x1880, 2, &["00 92 00 58 00 64"]), named("RIVAL PRO", level(88)));
}

/// SteelSeries GG asks the same devices, so its answers arrive here too.
#[test]
fn answers_to_other_programs_are_skipped() {
    assert_eq!(mouse(0x1838, 3, &["00 90 42", "00 D2 0F"]), named("AEROX 3", level(70)));
}

#[test]
fn mouse_that_is_off_or_silent_is_left_out() {
    let (found, sent) = connect(mice, 0x1838, 3, &["00 40 FF"]); // its receiver says that it is off
    assert_eq!((found, sent.len()), (None, 1));
    assert_eq!(mouse(0x1838, 3, &[]), None);
    assert_eq!(mouse(0x1838, 3, &["00 D2 00"]), None);
}

#[test]
fn mice_and_headsets_are_kept_apart() {
    assert_eq!(connect(headsets, 0x1838, 3, &["00 D2 0F"]).0, None);
    assert_eq!(mouse(0x2232, 3, &["00 B0 03 00 4B 00"]), None);
    let found = headsets(&|wanted| {
        assert!(wanted.contains(&(0x2232, 3)));
        vec![Box::new(Fake { product: 0x2232, sends: vec![hex("00 B0 03 00 4B 00")], requests: Arc::default() })]
    });
    assert_eq!(found[0].kind, Kind::Headset);
}

#[test]
fn headsets_that_give_a_percentage() {
    assert_eq!(headset(0x12B3, 3, "06 12 03 4B"), Some(level(75))); // Arctis 1
    assert_eq!(headset(0x12AD, 5, "06 18 4B"), Some(level(75))); // Arctis 7
    assert_eq!(headset(0x2232, 3, "00 B0 03 00 4B 00"), Some(level(75))); // Nova 5
    assert_eq!(headset(0x2232, 3, "00 B0 03 00 4B 01"), Some(charging(75)));
    assert_eq!(headset(0x227E, 3, "00 B0 00 4B 03"), Some(level(75))); // Nova 7 Gen 2
    let omni = "01 B0 00 00 00 00 4B 00 00 00 00 00 00 00 00 08"; // Nova Pro Omni
    assert_eq!(headset(0x2290, 3, omni), Some(level(75)));
}

#[test]
fn headsets_that_count_in_steps() {
    assert_eq!(headset(0x220E, 3, "00 B0 00 03 00"), Some(level(75))); // Arctis 7+, 0 to 4
    assert_eq!(headset(0x2202, 3, "00 B0 00 03 01"), Some(charging(75))); // Nova 7, 0 to 4
    assert_eq!(headset(0x12C2, 0, "00 20 00 00 7F 00"), Some(level(50))); // Arctis 9, 64 to 9A
    let nova_pro = |battery, state| format!("06 B0 00 00 00 00 {battery} 00 00 00 00 00 00 00 00 {state}");
    assert_eq!(headset(0x12E0, 4, &nova_pro("06", "08")), Some(level(75))); // 0 to 8
    assert_eq!(headset(0x12E0, 4, &nova_pro("06", "02")), Some(charging(75)));
}

#[test]
fn gamebuds_show_the_lower_one_that_is_out_of_the_case() {
    assert_eq!(headset(0x230A, 3, "00 B0 00 00 03 03 50 46"), Some(level(70)));
    assert_eq!(headset(0x230A, 3, "00 B0 00 00 03 02 50 00"), Some(level(80)));
    assert_eq!(headset(0x230A, 3, "00 B0 00 00 02 02 00 00"), None);
}

#[test]
fn headset_that_is_off_is_left_out() {
    assert_eq!(headset(0x12B3, 3, "06 12 01 4B"), None);
    assert_eq!(headset(0x12AD, 5, "06 18 00"), None);
    assert_eq!(headset(0x2232, 3, "00 B0 02 00 4B 00"), None);
    assert_eq!(headset(0x2202, 3, "00 B0 00 03 00"), None);
    assert_eq!(headset(0x220E, 3, "00 B0 01 03 00"), None);
    assert_eq!(headset(0x12E0, 4, "06 B0 00 00 00 00 06 00 00 00 00 00 00 00 00 01"), None);
}
