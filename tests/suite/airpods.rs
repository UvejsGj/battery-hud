use crate::{charging, hex, level};
use battery_hud::airpods::{accepts, model_id, parse};
use battery_hud::model::PodsStatus;
use battery_hud::settings::AirPodsSettings;
use std::time::Instant;

#[test]
fn parses_both_pod_orders() {
    let at = Instant::now();
    assert_eq!(
        parse(&hex("07 19 01 20 24 55 78 2A 00"), at),
        Some(PodsStatus { left: charging(70), right: level(80), case: level(100), at })
    );
    assert_eq!(
        parse(&hex("07 19 01 20 24 75 78 0A 00"), at),
        Some(PodsStatus { left: level(80), right: level(70), case: level(100), at })
    );
}

#[test]
fn reads_charging_flags() {
    for (packet, expected) in [
        ("07 19 01 20 24 55 78 1A 00", (false, true, false)), // flipped: bit 0 is right
        ("07 19 01 20 24 75 78 1A 00", (true, false, false)), // unflipped: bit 0 is left
        ("07 19 01 20 24 75 78 2A 00", (false, true, false)), // unflipped: bit 1 is right
        ("07 19 01 20 24 55 78 4A 00", (false, false, true)), // bit 2 is the case
    ] {
        let pods = parse(&hex(packet), Instant::now()).unwrap();
        assert_eq!((pods.left.charging, pods.right.charging, pods.case.charging), expected, "{packet}");
    }
}

#[test]
fn value_above_ten_is_unknown() {
    let pods = parse(&hex("07 19 01 20 24 55 F8 0A 00"), Instant::now()).unwrap();
    assert_eq!((pods.left.percent, pods.right.percent), (None, Some(80)));
}

#[test]
fn other_data_is_ignored() {
    for packet in ["10 05 01 20 24 55 78 2A 00", "07 19 01 20 24 55 78 2A", ""] {
        assert_eq!(parse(&hex(packet), Instant::now()), None, "{packet}");
    }
}

#[test]
fn reads_the_model() {
    assert_eq!(model_id(&hex("07 19 01 20 24")), Some(0x2024));
    assert_eq!(model_id(&hex("07 19 01 20")), None);
    assert_eq!(model_id(&hex("10 05 01 20 24")), None);
}

#[test]
fn accepts_only_near_pods_of_the_configured_model() {
    for (rssi, model, wanted, expected) in [
        (-50, Some(0x2024), None, true),
        (-65, Some(0x2024), None, true),          // exactly at the limit
        (-80, Some(0x2024), None, false),         // someone else's, further away
        (-50, Some(0x1420), Some(0x2024), false), // another model
        (-50, Some(0x2024), Some(0x2024), true),
        (-50, None, Some(0x2024), false),
    ] {
        let settings = AirPodsSettings { min_rssi: -65, model_id: wanted };
        assert_eq!(accepts(rssi, model, &settings), expected, "{rssi} {model:?} {wanted:?}");
    }
}
