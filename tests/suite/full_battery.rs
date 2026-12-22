use crate::{charging, level};
use battery_hud::display::Entry;
use battery_hud::full_battery::FullBattery;
use battery_hud::model::{Kind, Level};

/// It charges, but does not know its level meanwhile.
const CHARGING: Level = Level { percent: None, charging: true };

fn entry(name: &str, level: Level) -> Entry {
    Entry { kind: Kind::Mouse, name: Some(name.into()), level, parts: None }
}

/// How many batteries are reported as full after each of these levels.
fn after(levels: &[Level]) -> Vec<usize> {
    let mut full = FullBattery::default();
    levels.iter().map(|level| full.check(&[entry("G502", *level)]).len()).collect()
}

#[test]
fn tells_once_when_a_battery_is_full() {
    assert_eq!(after(&[charging(98), charging(99), charging(100), charging(100), level(100)]), [0, 0, 1, 0, 0]);
}

/// Logitech mice say then that they do not charge any more.
#[test]
fn the_device_may_have_stopped_charging_by_itself() {
    assert_eq!(after(&[charging(99), level(100)]), [0, 1]);
    assert_eq!(after(&[CHARGING, level(100)]), [0, 1]);
}

/// Otherwise there would be a notification every time the PC starts.
#[test]
fn a_battery_that_was_full_before_is_no_news() {
    assert_eq!(after(&[level(100), level(100)]), [0, 0]);
    assert_eq!(after(&[charging(100), charging(100), level(100)]), [0, 0, 0]);
    assert_eq!(after(&[charging(100), charging(99), charging(100)]), [0, 0, 0]);
}

/// Someone may have put in new batteries.
#[test]
fn a_battery_that_was_unplugged_too_early_is_not_full_later() {
    assert_eq!(after(&[charging(80), level(80), level(100)]), [0, 0, 0]);
}

/// Levels waver, and a mouse on a charging mat goes up and down a little all day.
#[test]
fn a_full_battery_has_to_be_used_before_it_can_be_full_again() {
    assert_eq!(after(&[charging(99), charging(100), charging(99), charging(100), level(100)]), [0, 1, 0, 0, 0]);
    assert_eq!(after(&[charging(99), charging(100), level(91), charging(91), charging(100)]), [0, 1, 0, 0, 0]);
    assert_eq!(after(&[charging(99), charging(100), level(90), charging(91), charging(100)]), [0, 1, 0, 0, 1]);
}

#[test]
fn a_device_may_sleep_while_it_charges() {
    assert_eq!(after(&[charging(90), Level::UNKNOWN, charging(100)]), [0, 0, 1]);
}

#[test]
fn a_full_battery_stays_full_while_the_device_sleeps() {
    assert_eq!(after(&[charging(99), charging(100), Level::UNKNOWN, charging(99), charging(100)]), [0, 1, 0, 0, 0]);
    assert_eq!(after(&[charging(99), charging(100), CHARGING, charging(99), charging(100)]), [0, 1, 0, 0, 0]);
}

#[test]
fn every_device_is_on_its_own() {
    let mut full = FullBattery::default();
    assert!(full.check(&[entry("A", charging(99)), entry("B", charging(50))]).is_empty());
    assert_eq!(full.check(&[entry("B", charging(60)), entry("A", charging(100))]), ["A"]);
    assert_eq!(full.check(&[entry("B", charging(100))]), ["B"]);
    assert!(full.check(&[entry("A", charging(100)), entry("B", charging(100))]).is_empty(), "A was only away");
}
