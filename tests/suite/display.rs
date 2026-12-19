use crate::{charging, level};
use battery_hud::display::{entries, page, page_count, tooltip};
use battery_hud::model::{DeviceStatus, Level, PodsStatus};
use std::time::{Duration, Instant};

const STALE: Duration = Duration::from_secs(120);

fn device(level: Level, name: Option<&str>) -> DeviceStatus {
    DeviceStatus { level, name: name.map(String::from) }
}

fn only_mouse(mouse: Option<&DeviceStatus>) -> Vec<String> {
    entries(mouse, &[], None, Instant::now(), STALE)
}

fn only_pods(left: Level, right: Level, case: Level) -> Vec<String> {
    let at = Instant::now();
    entries(None, &[], Some(&PodsStatus { left, right, case, at }), at, STALE)
}

#[test]
fn every_device_gets_a_line_with_the_mouse_first() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    let others = [device(level(60), Some("G915 TKL")), device(level(45), Some("WH-1000XM5"))];
    assert_eq!(
        entries(Some(&device(level(82), Some("G502 X PLUS"))), &others, Some(&pods), at, STALE),
        ["G502 X PLUS 82%", "G915 TKL 60%", "WH-1000XM5 45%", "L70 R80 C100"]
    );
}

#[test]
fn charging_gets_plus() {
    assert_eq!(only_mouse(Some(&device(charging(82), None))), ["MOUSE 82%+"]);
    assert_eq!(only_pods(charging(70), level(80), charging(100)), ["L70+ R80 C100+"]);
}

#[test]
fn unknown_values_show_dashes() {
    assert_eq!(only_mouse(None), ["MOUSE --"]);
    assert_eq!(only_mouse(Some(&device(Level::UNKNOWN, Some("G502 X PLUS")))), ["G502 X PLUS --"]);
    assert_eq!(only_pods(Level::UNKNOWN, level(80), level(100)), ["L-- R80 C100"]);
}

/// Someone without a Logitech mouse should not see "MOUSE --" forever.
#[test]
fn mouse_that_was_never_found_is_left_out_when_there_is_something_else() {
    let keyboard = [device(level(60), Some("G915 TKL"))];
    let missing = device(Level::UNKNOWN, None);
    assert_eq!(entries(Some(&missing), &keyboard, None, Instant::now(), STALE), ["G915 TKL 60%"]);
}

#[test]
fn old_pods_values_are_left_out() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    let shown = |seconds| entries(None, &[], Some(&pods), at + Duration::from_secs(seconds), STALE);
    assert_eq!(shown(120), ["L70 R80 C100"]);
    assert_eq!(shown(121), ["MOUSE --"]);
}

/// The screen has room for "G502 X PLUS 86%"; a longer name must not push the percentage off it.
#[test]
fn long_name_is_shortened() {
    for (name, expected) in [
        ("G502 X PLUS", "G502 X PLUS 86%"),
        ("PRO X SUPERLIGHT", "PRO X SUPER 86%"),
        ("G900 CHAOS SPECTRUM", "G900 CHAOS 86%"), // no double space where the name was cut
    ] {
        assert_eq!(only_mouse(Some(&device(level(86), Some(name)))), [expected]);
    }
}

#[test]
fn pages_show_two_devices_and_start_over() {
    let three = ["A", "B", "C"].map(String::from);
    assert_eq!(page_count(&three), 2);
    assert_eq!([page(&three, 0), page(&three, 1), page(&three, 2)], [["A", "B"], ["C", ""], ["A", "B"]]);
    assert_eq!([1, 2, 4, 5].map(|n| page_count(&vec![String::new(); n])), [1, 1, 2, 3]);
}

#[test]
fn tooltip_shows_all_devices_and_whether_the_screen_is_reached() {
    let devices = ["G502 X PLUS 86%", "G915 TKL 60%", "L70 R80 C100"].map(String::from);
    assert_eq!(tooltip(&devices, true), "G502 X PLUS 86%\nG915 TKL 60%\nL70 R80 C100");
    assert_eq!(tooltip(&devices[..1], false), "G502 X PLUS 86%\nCannot reach the keyboard screen");
}
