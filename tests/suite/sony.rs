use crate::{charging, level};
use battery_hud::model::{DeviceId, Kind, Level};
use battery_hud::sony::{Controller, find};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const SECOND_MODEL: u16 = 0x09CC;
const ADAPTER: u16 = 0x0BA0;

/// A connected controller. `sends` are its next reports, as Windows gives them.
struct Fake {
    product: u16,
    bluetooth: bool,
    sends: Vec<Vec<u8>>,
    address: Option<u64>,
    asked: Rc<Cell<bool>>,
    /// When it was plugged in, and what it sends in the first moments after that.
    new: Option<(Instant, Vec<u8>)>,
    /// How often it was asked for the long reports, and what it sends from then on.
    switched: Rc<Cell<u32>>,
    long: Vec<Vec<u8>>,
}

/// In real life it is about 400.
const WRONG_FOR: Duration = Duration::from_millis(600);

impl Controller for Fake {
    fn product(&self) -> u16 { self.product }

    fn bluetooth(&self) -> bool { self.bluetooth }

    fn hear(&self, is_wanted: &dyn Fn(&[u8]) -> bool, _: Duration) -> Option<Vec<u8>> {
        let first = self.new.iter().filter(|(at, _)| at.elapsed() < WRONG_FOR).map(|(_, report)| report);
        let sends = if self.switched.get() > 0 { &self.long } else { &self.sends };
        first.chain(sends).find(|report| is_wanted(report)).cloned()
    }

    fn address(&self) -> Option<u64> {
        self.asked.set(true);
        self.address
    }

    fn connected_for(&self) -> Option<Duration> {
        self.new.as_ref().map(|(at, _)| at.elapsed())
    }

    fn ask_for_long_reports(&self) {
        self.switched.set(self.switched.get() + 1);
    }
}

/// What a controller sends on a cable, with these two bytes about its battery.
fn on_cable(battery: u8, state: u8) -> Vec<u8> {
    let mut report = vec![0x7F; 64];
    (report[0], report[30], report[31]) = (0x01, battery, state);
    report
}

/// Windows makes every report over Bluetooth as long as the longest one.
fn over_bluetooth(battery: u8) -> Vec<u8> {
    let mut report = vec![0x7F; 547];
    (report[0], report[32], report[33]) = (0x11, battery, 0);
    report
}

/// The short one, which all controllers send over Bluetooth at first.
fn without_battery() -> Vec<u8> {
    let mut report = vec![0; 547];
    report[..10].copy_from_slice(&[0x01, 0x80, 0x7F, 0x80, 0x7F, 0x08, 0, 0, 0, 0]);
    report
}

fn fake(product: u16, bluetooth: bool, sends: Vec<Vec<u8>>) -> Fake {
    let long = sends.clone();
    Fake { product, bluetooth, sends, address: None, asked: Rc::default(), new: None, switched: Rc::default(), long }
}

fn levels(controllers: Vec<Fake>) -> Vec<Level> { levels_when(false, controllers) }

/// `ask` is the setting.
fn levels_when(ask: bool, controllers: Vec<Fake>) -> Vec<Level> {
    let controllers = Cell::new(Some(controllers));
    let open = || controllers.take().unwrap().into_iter().map(|c| Box::new(c) as Box<dyn Controller>).collect();
    let found = find(&open, ask);
    assert!(found.iter().all(|f| f.kind == Kind::Controller && f.status.name.as_deref() == Some("DUALSHOCK 4")));
    found.into_iter().map(|found| found.status.level).collect()
}

fn cable(battery: u8) -> Vec<Level> { levels(vec![fake(SECOND_MODEL, false, vec![on_cable(battery, 0)])]) }

#[test]
fn a_controller_on_its_cable_charges() {
    assert_eq!(cable(0x16), [charging(65)], "what a real one said");
    assert_eq!(cable(0x10), [charging(5)]);
    assert_eq!(cable(0x19), [charging(95)]);
    assert_eq!(cable(0x1A), [charging(100)]);
    assert_eq!(cable(0x1B), [level(100)], "done");
}

#[test]
fn a_controller_that_cannot_charge_says_nothing_about_its_battery() {
    assert_eq!(cable(0x1E), [], "too hot or too cold");
    assert_eq!(cable(0x1F), []);
}

#[test]
fn only_the_lower_half_of_the_byte_is_the_level() {
    assert_eq!(cable(0x76), [charging(65)], "with something in the headphone jack");
}

#[test]
fn a_controller_over_bluetooth_has_its_battery_two_bytes_later() {
    let wireless = |battery| levels(vec![fake(0x05C4, true, vec![over_bluetooth(battery)])]);
    assert_eq!(wireless(0x06), [level(65)]);
    assert_eq!(wireless(0x01), [level(15)]);
    assert_eq!(wireless(0x00), [level(5)]);
    assert_eq!(wireless(0x0A), [level(100)]);
    assert_eq!(wireless(0x16), [charging(65)], "on a charger");
}

#[test]
fn the_short_report_over_bluetooth_is_not_taken_for_the_long_one() {
    assert_eq!(levels(vec![fake(SECOND_MODEL, true, vec![without_battery()])]), []);
    let both = vec![without_battery(), over_bluetooth(0x04)];
    assert_eq!(levels(vec![fake(SECOND_MODEL, true, both)]), [level(45)]);
}

/// What one says that was just switched on, and how often it was asked for the long reports.
fn fresh(ask: bool, long: Vec<Vec<u8>>) -> (Vec<Level>, u32) {
    let controller = Fake { long, ..fake(SECOND_MODEL, true, vec![without_battery()]) };
    let switched = Rc::clone(&controller.switched);
    (levels_when(ask, vec![controller]), switched.get())
}

#[test]
fn with_the_setting_a_controller_over_bluetooth_is_asked_for_its_battery() {
    assert_eq!(fresh(true, vec![over_bluetooth(0x06)]), (vec![level(65)], 1));
    assert_eq!(fresh(true, vec![without_battery()]), (vec![], 1), "some copies cannot do it");
}

/// Some games cannot read it after that.
#[test]
fn without_the_setting_nobody_is_asked() {
    assert_eq!(fresh(false, vec![over_bluetooth(0x06)]), (vec![], 0));
}

#[test]
fn only_a_controller_that_leaves_its_battery_out_is_asked() {
    let asked = |controller: Fake| {
        let switched = Rc::clone(&controller.switched);
        levels_when(true, vec![controller]);
        switched.get()
    };
    assert_eq!(asked(fake(SECOND_MODEL, true, vec![over_bluetooth(0x06)])), 0, "Steam did it already");
    assert_eq!(asked(fake(SECOND_MODEL, false, vec![on_cable(0x16, 0)])), 0);
    assert_eq!(asked(fake(SECOND_MODEL, false, vec![])), 0, "on a cable there is nothing to switch");
    assert_eq!(asked(fake(ADAPTER, false, vec![])), 0);
}

#[test]
fn broken_and_missing_reports_are_no_problem() {
    assert_eq!(levels(vec![]), []);
    assert_eq!(levels(vec![fake(SECOND_MODEL, false, vec![])]), [], "asleep");
    assert_eq!(levels(vec![fake(SECOND_MODEL, false, vec![vec![], vec![0x01], on_cable(0x16, 0)[..31].to_vec()])]), []);
}

#[test]
fn an_adapter_without_a_controller_is_left_out() {
    let adapter = |battery, state| levels(vec![fake(ADAPTER, false, vec![on_cable(battery, state)])]);
    assert_eq!(adapter(0x00, 0x04), []);
    assert_eq!(adapter(0x07, 0x00), [level(75)]);
    let controller = fake(SECOND_MODEL, false, vec![on_cable(0x16, 0x04)]);
    assert_eq!(levels(vec![controller]), [charging(65)], "this only means something for the adapter");
}

#[test]
fn a_controller_on_the_cable_and_on_bluetooth_is_there_once() {
    let on_both = |cable, bluetooth| {
        let wireless = Fake { address: bluetooth, ..fake(SECOND_MODEL, true, vec![over_bluetooth(0x15)]) };
        let wired = Fake { address: cable, ..fake(SECOND_MODEL, false, vec![on_cable(0x16, 0)]) };
        levels(vec![wireless, wired])
    };
    assert_eq!(on_both(Some(0xA1), Some(0xA1)), [charging(65)]);
    assert_eq!(on_both(Some(0xA1), Some(0xB2)), [charging(65), charging(55)], "two controllers");
    assert_eq!(on_both(None, None), [charging(65), charging(55)], "nobody knows");
}

#[test]
fn the_address_is_only_read_when_it_matters() {
    let (first, second) = (fake(0x05C4, false, vec![on_cable(0x16, 0)]), fake(SECOND_MODEL, false, vec![on_cable(0x15, 0)]));
    let asked = [Rc::clone(&first.asked), Rc::clone(&second.asked)];
    assert_eq!(levels(vec![first, second]), [charging(65), charging(55)]);
    assert!(asked.iter().all(|asked| !asked.get()));
}

/// A real one said 45 % without a cable for a moment, and then 55 %, every time it was plugged in.
#[test]
fn a_controller_that_was_just_plugged_in_gets_a_moment() {
    let start = Instant::now();
    let new = || Fake { new: Some((start, on_cable(0x04, 0))), ..fake(SECOND_MODEL, false, vec![on_cable(0x15, 0)]) };
    assert_eq!(levels(vec![new(), new()]), [charging(55), charging(55)]);
    assert!(start.elapsed() < Duration::from_millis(1500), "they wait together");
}

#[test]
fn a_controller_that_was_there_before_does_not_have_to_wait() {
    let start = Instant::now();
    let Some(before) = start.checked_sub(Duration::from_secs(2)) else { return }; // the PC just started
    let old = Fake { new: Some((before, on_cable(0x04, 0))), ..fake(SECOND_MODEL, false, vec![on_cable(0x15, 0)]) };
    assert_eq!(levels(vec![old]), [charging(55)]);
    assert!(start.elapsed() < Duration::from_millis(300));
}

#[test]
fn the_id_has_the_model() {
    let found = find(&|| vec![Box::new(fake(SECOND_MODEL, false, vec![on_cable(0x16, 0)]))], false);
    assert_eq!(found[0].id, DeviceId::Usb { maker: 0x054C, product: SECOND_MODEL });
}
