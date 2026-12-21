use crate::{charging, level};
use battery_hud::display::Entry;
use battery_hud::low_battery::LowBattery;
use battery_hud::model::{Kind, Level};

fn entry(name: &str, level: Level) -> Entry {
    Entry { kind: Kind::Mouse, name: Some(name.into()), level, parts: None }
}

fn mouse(level: Level) -> Vec<Entry> {
    vec![entry("G502", level)]
}

/// Whether something is low and who is warned about, after each of these levels.
fn after(limit: u8, levels: &[Level]) -> Vec<(bool, usize)> {
    let mut low = LowBattery::default();
    levels.iter().map(|level| low.check(&mouse(*level), limit)).map(|(low, new)| (low, new.len())).collect()
}

#[test]
fn warns_once_when_a_battery_gets_low() {
    assert_eq!(after(20, &[level(21), level(20), level(19), level(5)]), [(false, 0), (true, 1), (true, 0), (true, 0)]);
    let (_, warnings) = LowBattery::default().check(&mouse(level(18)), 20);
    assert_eq!(warnings, [("G502".to_string(), 18)]);
}

#[test]
fn a_charging_battery_is_not_low_and_gets_a_new_warning_the_next_time() {
    assert_eq!(after(20, &[level(15), charging(15), level(16)]), [(true, 1), (false, 0), (true, 1)]);
}

/// Levels can go up and down by a percent or two.
#[test]
fn a_level_that_wavers_does_not_warn_again() {
    assert_eq!(after(20, &[level(20), level(21), level(20), level(25), level(20)]).iter().map(|a| a.1).sum::<usize>(), 1);
    assert_eq!(after(20, &[level(20), level(26), level(20)])[2], (true, 1)); // it was charged a little
}

#[test]
fn a_low_mouse_that_falls_asleep_stays_low() {
    assert_eq!(after(20, &[level(15), Level::UNKNOWN, level(15)]), [(true, 1), (true, 0), (true, 0)]);
    assert_eq!(after(20, &[level(50), Level::UNKNOWN]), [(false, 0), (false, 0)]);
}

#[test]
fn zero_switches_the_warning_off() {
    assert_eq!(after(0, &[level(1), level(0)]), [(false, 0), (false, 0)]);
}

#[test]
fn every_device_gets_its_own_warning() {
    let entry = |name: &str, percent| entry(name, level(percent));
    let mut low = LowBattery::default();
    assert_eq!(low.check(&[entry("A", 10), entry("B", 60)], 20).1, [("A".to_string(), 10)]);
    assert_eq!(low.check(&[entry("B", 9)], 20).1, [("B".to_string(), 9)]);
    assert!(low.check(&[entry("A", 10), entry("B", 9)], 20).1.is_empty(), "A was only away");
}

/// Otherwise nobody would hear about a battery that was already low for the limit before.
#[test]
fn a_new_limit_starts_over() {
    let mut low = LowBattery::default();
    assert_eq!(low.check(&mouse(level(12)), 20).1.len(), 1);
    assert_eq!(low.check(&mouse(level(12)), 10), (false, vec![]));
    assert_eq!(low.check(&mouse(level(10)), 10).1.len(), 1);
}
