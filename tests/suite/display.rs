use crate::{charging, level};
use battery_hud::display::{self, Entry, page, page_count, tooltip, warning};
use battery_hud::model::{DeviceStatus, Kind, Level, Other, PodsStatus};
use std::time::{Duration, Instant};

const STALE: Duration = Duration::from_secs(120);

fn device(level: Level, name: Option<&str>) -> DeviceStatus {
    DeviceStatus { level, name: name.map(String::from) }
}

fn other(kind: Kind, percent: u8, name: Option<&str>) -> Other {
    Other { kind, status: device(level(percent), name) }
}

fn entries(
    mouse: Option<&DeviceStatus>,
    others: &[Other],
    pods: Option<&PodsStatus>,
    now: Instant,
    pods_stale: Duration,
) -> Vec<String> {
    display::entries(mouse, others, pods, now, pods_stale).into_iter().map(|entry| entry.to_string()).collect()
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
    let others = [other(Kind::Keyboard, 60, Some("G915 TKL")), other(Kind::Headset, 45, Some("WH-1000XM5"))];
    assert_eq!(
        entries(Some(&device(level(82), Some("G502 X PLUS"))), &others, Some(&pods), at, STALE),
        ["G502 X PLUS 82%", "G915 TKL 60%", "WH-1000XM5 45%", "AirPods left 70%, right 80%, case 100%"]
    );
}

#[test]
fn charging_is_mentioned() {
    assert_eq!(only_mouse(Some(&device(charging(82), None))), ["MOUSE 82%, charging"]);
}

#[test]
fn unknown_values_show_dashes() {
    assert_eq!(only_mouse(None), ["MOUSE --"]);
    assert_eq!(only_mouse(Some(&device(Level::UNKNOWN, Some("G502 X PLUS")))), ["G502 X PLUS --"]);
    assert_eq!(only_pods(Level::UNKNOWN, level(80), level(100)), ["AirPods left --, right 80%, case 100%"]);
}

/// Someone without a Logitech mouse should not see "MOUSE --" forever.
#[test]
fn mouse_that_was_never_found_is_left_out_when_there_is_something_else() {
    let keyboard = [other(Kind::Keyboard, 60, Some("G915 TKL"))];
    let missing = device(Level::UNKNOWN, None);
    assert_eq!(entries(Some(&missing), &keyboard, None, Instant::now(), STALE), ["G915 TKL 60%"]);
}

#[test]
fn old_pods_values_are_left_out() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    let shown = |seconds| entries(None, &[], Some(&pods), at + Duration::from_secs(seconds), STALE);
    assert_eq!(shown(120), ["AirPods left 70%, right 80%, case 100%"]);
    assert_eq!(shown(121), ["MOUSE --"]);
}

fn named(names: &[&str]) -> Vec<Entry> {
    names.iter().map(|name| display::entry(Kind::Mouse, &device(level(86), Some(name)))).collect()
}

#[test]
fn pages_show_two_devices_and_start_over() {
    let three = named(&["A", "B", "C"]);
    assert_eq!(page_count(&three), 2);
    assert_eq!([0, 1, 2].map(|number| page(&three, number)), [&three[..2], &three[2..], &three[..2]]);
    assert_eq!([0, 1, 2, 4, 5].map(|n| page_count(&named(&["A"; 5][..n]))), [1, 1, 1, 2, 3]);
    assert_eq!(page(&[], 0), []);
}

#[test]
fn tooltip_shows_all_devices_and_whether_the_screen_is_reached() {
    let devices = named(&["G502 X PLUS", "PRO X SUPERLIGHT 2"]);
    assert_eq!(tooltip(&devices, true), "G502 X PLUS 86%\nPRO X SUPERLIGHT 2 86%");
    assert_eq!(tooltip(&devices[..1], false), "G502 X PLUS 86%\nCannot reach the keyboard screen");
}

/// The panel has an icon for every kind.
#[test]
fn entries_know_what_they_are() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    let others = [other(Kind::Keyboard, 60, None), other(Kind::Headset, 45, None), other(Kind::Controller, 65, None)];
    let entries = display::entries(Some(&device(level(82), None)), &others, Some(&pods), at, STALE);
    let kinds: Vec<_> = entries.iter().map(|entry| (entry.kind, entry.name())).collect();
    let expected = [
        (Kind::Mouse, "MOUSE"),
        (Kind::Keyboard, "KEYBOARD"),
        (Kind::Headset, "HEADSET"),
        (Kind::Controller, "CONTROLLER"),
        (Kind::Earbuds, "AirPods"),
    ];
    assert_eq!(kinds, expected);
    assert!(kinds.is_sorted_by_key(|(kind, _)| *kind), "this is also the order of the kinds");
    assert_eq!(entries[4].parts, Some([level(70), level(80), level(100)]));
}

/// The names are what the menu lists.
#[test]
fn entries_know_their_full_name_but_a_missing_mouse_has_none() {
    let names = |mouse: DeviceStatus| display::entries(Some(&mouse), &[], None, Instant::now(), STALE)[0].name.clone();
    assert_eq!(names(device(level(86), Some("G900 CHAOS SPECTRUM"))).as_deref(), Some("G900 CHAOS SPECTRUM"));
    assert_eq!(names(device(level(86), None)).as_deref(), Some("MOUSE"));
    assert_eq!(names(device(Level::UNKNOWN, None)), None);
}

/// In its case an AirPod charges, so only the ones in use can be low.
#[test]
fn airpods_are_as_full_as_the_emptier_one_in_use() {
    let at = Instant::now();
    let pods = |left, right| {
        let pods = PodsStatus { left, right, case: level(5), at };
        let entry = display::entries(None, &[], Some(&pods), at, STALE).remove(0);
        assert_eq!(entry.name.as_deref(), Some("AirPods"));
        entry.level
    };
    assert_eq!(pods(level(70), level(20)), level(20));
    assert_eq!(pods(charging(10), level(60)), level(60));
    assert_eq!(pods(charging(10), charging(30)), charging(10));
    assert_eq!(pods(Level::UNKNOWN, level(40)), level(40));
    assert_eq!(pods(Level::UNKNOWN, Level::UNKNOWN), Level::UNKNOWN);
}

#[test]
fn tooltip_says_when_everything_is_hidden() {
    assert_eq!(tooltip(&[], true), "All devices are hidden");
}

#[test]
fn warning_names_every_low_device() {
    let low = [("G502 X PLUS".to_string(), 18), ("AirPods".to_string(), 9)];
    assert_eq!(warning(&low), "G502 X PLUS has 18% left.\nAirPods has 9% left.");
}
