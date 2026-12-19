use battery_hud::bluetooth::{headset_address, screen_name};

#[test]
fn headsets_are_recognised_by_their_hands_free_service() {
    let id = |service: &str, maker: &str| {
        format!(r"BTHENUM\{{{service}-0000-1000-8000-00805F9B34FB}}_VID&{maker}_PID&0DF0\7&2D6E8B1&0&AC800A123456_C00000000")
    };
    assert_eq!(headset_address(&id("0000111E", "0001054C")), Some("AC800A123456"));
    assert_eq!(headset_address(&id("0000110B", "0001054C")), None); // its music service, for the same headset
    assert_eq!(headset_address(&id("0000111E", "0001004C")), None); // AirPods have their own line
    assert_eq!(headset_address(r"BTHENUM\DEV_AC800A123456\7&2D6E8B1&0&BLUETOOTHDEVICE_AC800A123456"), None);
    assert_eq!(headset_address(r"BTHENUM\{0000111E-0000-1000-8000-00805F9B34FB}"), None);
}

#[test]
fn names_only_keep_what_the_screen_can_show() {
    assert_eq!(screen_name("WH-1000XM5"), Some("WH-1000XM5".into()));
    assert_eq!(screen_name("Alex\u{2019}s Buds"), Some("Alexs Buds".into()));
    assert_eq!(screen_name("\u{8033}\u{6a5f}"), None);
}
