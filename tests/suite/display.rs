use crate::{charging, level};
use battery_hud::display::{lines, tooltip};
use battery_hud::model::{Level, MouseStatus, PodsStatus};
use std::time::{Duration, Instant};

const STALE: Duration = Duration::from_secs(120);

fn mouse(level: Level, name: Option<&str>) -> MouseStatus {
    MouseStatus { level, name: name.map(String::from) }
}

#[test]
fn shows_values() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    assert_eq!(lines(Some(&mouse(level(82), None)), Some(&pods), at, STALE), ["MOUSE 82%", "L70 R80 C100"]);
}

#[test]
fn charging_gets_plus() {
    let at = Instant::now();
    let pods = PodsStatus { left: charging(70), right: level(80), case: charging(100), at };
    assert_eq!(lines(Some(&mouse(charging(82), None)), Some(&pods), at, STALE), ["MOUSE 82%+", "L70+ R80 C100+"]);
}

#[test]
fn missing_mouse_shows_dashes() {
    assert_eq!(lines(None, None, Instant::now(), STALE)[0], "MOUSE --");
}

/// Many people have no AirPods, so nothing is said about them until some are found.
#[test]
fn second_line_stays_empty_until_airpods_are_found() {
    assert_eq!(lines(None, None, Instant::now(), STALE)[1], "");
}

/// The screen has room for "G502 X PLUS 86%"; a longer name must not push the percentage off it.
#[test]
fn long_mouse_name_is_shortened() {
    for (name, expected) in [
        ("G502 X PLUS", "G502 X PLUS 86%"),
        ("PRO X SUPERLIGHT", "PRO X SUPER 86%"),
        ("G900 CHAOS SPECTRUM", "G900 CHAOS 86%"), // no double space where the name was cut
    ] {
        assert_eq!(lines(Some(&mouse(level(86), Some(name))), None, Instant::now(), STALE)[0], expected);
    }
}

#[test]
fn tooltip_shows_the_lines_and_whether_gg_answers() {
    let both = ["G502 X PLUS 86%".to_string(), "L70 R80 C100".to_string()];
    assert_eq!(tooltip(&both, true), "G502 X PLUS 86%\nL70 R80 C100");
    let one = ["G502 X PLUS 86%".to_string(), String::new()];
    assert_eq!(tooltip(&one, true), "G502 X PLUS 86%");
    assert_eq!(tooltip(&one, false), "G502 X PLUS 86%\nSteelSeries GG is not answering");
}

#[test]
fn known_mouse_name_replaces_the_label() {
    let name = Some("G502 X PLUS");
    assert_eq!(lines(Some(&mouse(level(86), name)), None, Instant::now(), STALE)[0], "G502 X PLUS 86%");
    assert_eq!(lines(Some(&mouse(Level::UNKNOWN, name)), None, Instant::now(), STALE)[0], "G502 X PLUS --");
}

#[test]
fn unknown_pod_shows_dashes() {
    let at = Instant::now();
    let pods = PodsStatus { left: Level::UNKNOWN, right: level(80), case: level(100), at };
    assert_eq!(lines(None, Some(&pods), at, STALE)[1], "L-- R80 C100");
}

#[test]
fn old_pods_values_are_not_shown() {
    let at = Instant::now();
    let pods = PodsStatus { left: level(70), right: level(80), case: level(100), at };
    assert_eq!(lines(None, Some(&pods), at + Duration::from_secs(120), STALE)[1], "L70 R80 C100");
    assert_eq!(lines(None, Some(&pods), at + Duration::from_secs(121), STALE)[1], "PODS --");
}
