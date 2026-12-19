use crate::level;
use battery_hud::bluetooth::{Node, find, screen_name};
use battery_hud::model::{DeviceId, Kind};

const MX: u64 = 0xF1A2B3C4D5E6;

fn node(id: &str) -> Node {
    Node { id: id.into(), battery: None, connected: None, name: None }
}

fn device(id: &str, name: &str, battery: Option<u8>) -> Node {
    Node { battery, connected: Some(true), name: Some(name.into()), ..node(id) }
}

/// A headset, as Windows lists it. The battery belongs to its hands-free service.
fn headset(maker: &str) -> Vec<Node> {
    let service = |number: &str, battery| Node {
        battery,
        ..node(&format!(r"BTHENUM\{{{number}-0000-1000-8000-00805F9B34FB}}_VID&{maker}_PID&0DF0\7&2D6E8B1&0&AC800A123456_C00000000"))
    };
    vec![
        device(r"BTHENUM\DEV_AC800A123456\7&2D6E8B1&0&BLUETOOTHDEVICE_AC800A123456", "WH-1000XM5", None),
        service("0000110B", None),
        service("0000111E", Some(45)),
    ]
}

/// A mouse or keyboard. Here the battery belongs to the device.
fn input_device() -> Vec<Node> {
    vec![
        device(r"BTHLE\DEV_F1A2B3C4D5E6\7&3A1B2C3&0&F1A2B3C4D5E6", "MX Master 3S", Some(80)),
        node(r"BTHLEDEVICE\{0000180F-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B034_REV&0007_F1A2B3C4D5E6\8&1&0&0020"),
        node(r"BTHLEDEVICE\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B034_REV&0007_F1A2B3C4D5E6\8&1&0&0030"),
    ]
}

#[test]
fn headset_is_found_with_its_level() {
    let found = find(&headset("0001054C"), &[]);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].id), (Kind::Headset, DeviceId::Bluetooth(0xAC800A123456)));
    assert_eq!((found[0].status.level, found[0].status.name.as_deref()), (level(45), Some("WH-1000XM5")));
}

/// AirPods have a line of their own.
#[test]
fn apple_headsets_are_left_out() {
    assert!(find(&headset("0001004C"), &[]).is_empty());
    assert!(find(&headset("000205AC"), &[]).is_empty());
}

#[test]
fn mouse_is_one_that_moves_the_pointer() {
    let found = find(&input_device(), &[DeviceId::Bluetooth(MX)]);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].id, found[0].status.level), (Kind::Mouse, DeviceId::Bluetooth(MX), level(80)));
    assert_eq!(find(&input_device(), &[])[0].kind, Kind::Keyboard);
}

/// Phones and watches also tell Windows their battery.
#[test]
fn other_bluetooth_devices_are_left_out() {
    assert!(find(&input_device()[..2], &[]).is_empty());
}

#[test]
fn device_that_is_away_or_has_no_level_is_left_out() {
    let mut nodes = input_device();
    nodes[0].connected = Some(false); // Windows keeps the last level
    assert!(find(&nodes, &[]).is_empty());
    nodes[0].connected = None;
    assert_eq!(find(&nodes, &[]).len(), 1);
    nodes[0].battery = Some(255);
    assert!(find(&nodes, &[]).is_empty());
}

#[test]
fn names_only_keep_what_the_screen_can_show() {
    assert_eq!(screen_name("WH-1000XM5"), Some("WH-1000XM5".into()));
    assert_eq!(screen_name("Alex\u{2019}s Buds"), Some("Alexs Buds".into()));
    assert_eq!(screen_name("\u{8033}\u{6a5f}"), None);
}
