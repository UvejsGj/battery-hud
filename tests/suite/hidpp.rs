use crate::{charging, hex, level};
use battery_hud::hidpp::*;
use battery_hud::model::Level;

fn report(text: &str, length: usize) -> Vec<u8> {
    let mut bytes = hex(text);
    bytes.resize(length, 0);
    bytes
}

const ASK: Call = Call { software: 0x0B, device: 1, feature: 5, function: 1 };

#[test]
fn request_is_a_zero_padded_long_report() {
    let lookup = Call { software: 0x0B, device: 1, feature: 0, function: 0 };
    assert_eq!(lookup.request(&[0x10, 0x04]).to_vec(), report("11 01 00 0B 10 04", 20));
    assert_eq!(ASK.request(&[]).to_vec(), report("11 01 05 1B", 20));
}

#[test]
fn older_battery_feature() {
    assert_eq!(battery_status(&[70, 50, 0]), level(70));
    assert_eq!(battery_status(&[70, 50, 1]), charging(70));
    assert_eq!(battery_status(&[100, 0, 3]), level(100)); // full, on the cable
    assert_eq!(battery_status(&[0, 0, 1]).percent, None); // many do not know it while charging
}

/// Both readers ask the same receiver, each about its own device.
#[test]
fn register_replies_about_another_device_are_ignored() {
    let name = Register { device: 0xFF, number: 0xB5, part: Some(0x41) };
    assert_eq!(name.request(), [0x10, 0xFF, 0x83, 0xB5, 0x41, 0, 0]);
    assert_eq!(name.reply(&report("11 FF 83 B5 40 04 4D 37 30 35", 20)), None);
    assert!(matches!(name.reply(&report("11 FF 83 B5 41 04 4B 38 30 30", 20)), Some(Reply::Ok(_))));
    assert_eq!(name.reply(&report("10 FF 8F 83 B5 08", 7)), Some(Reply::Error(8)));
}

#[test]
fn battery_registers() {
    assert_eq!(battery_register(0x0D, &[85, 0, 0x30]), level(85));
    assert_eq!(battery_register(0x0D, &[85, 0, 0x50]), charging(85));
    assert_eq!(battery_register(0x07, &[7, 0, 0]), level(100));
    assert_eq!(battery_register(0x07, &[3, 0x21, 0]), charging(20));
    assert_eq!(battery_register(0x07, &[0, 0x21, 0]).percent, None);
}

/// The mouse and the keyboard are read at the same time, and every reader sees all replies.
#[test]
fn readers_do_not_take_each_others_replies() {
    let keyboard = Call { software: 0x0C, ..ASK };
    assert_eq!(keyboard.request(&[])[3], 0x1C);
    assert!(keyboard.reply(&report("11 01 05 1C 52", 20)).is_some());
    assert_eq!(keyboard.reply(&report("11 01 05 1B 52", 20)), None);
}

#[test]
fn reply_gives_the_payload() {
    let Some(Reply::Ok(payload)) = ASK.reply(&report("11 01 05 1B 52 08", 20)) else { panic!() };
    assert_eq!(payload[..3], [0x52, 0x08, 0]);
}

#[test]
fn both_kinds_of_error_are_recognised() {
    assert_eq!(ASK.reply(&report("11 01 FF 05 1B 09", 20)), Some(Reply::Error(9)));
    assert_eq!(ASK.reply(&report("10 01 8F 05 1B 09", 7)), Some(Reply::Error(9)));
}

#[test]
fn unrelated_reports_are_not_replies() {
    for text in [
        "11 02 05 1B 52",    // another device
        "11 01 06 1B 52",    // another feature
        "11 01 05 0B 52",    // another function
        "11 01 05 10 52",    // an unsolicited event
        "11 01 FF 06 1B 09", // an error for another feature
        "10 01 8F 06 1B 09",
        "11 01 FF 05 1A 09", // an error for another program's request
        "10 01 8F 05 1A 09",
    ] {
        assert_eq!(ASK.reply(&report(text, 20)), None, "{text}");
    }
    assert_eq!(ASK.reply(&[0x11, 0x01]), None);
}

#[test]
fn battery_changes_are_told_apart_from_other_reports() {
    for (text, expected) in [
        ("11 01 05 00 52 08 01", true),  // the battery feature reports a change
        ("10 01 41 10 00 00 00", true),  // the receiver reports that the mouse came or went
        ("11 01 05 1B 52 08 01", false), // the reply to our own request
        ("11 01 05 1A 52 08 01", false), // the reply to another program's request
        ("11 01 06 00 52 08 01", false), // another feature
        ("11 02 05 00 52 08 01", false), // another device
        ("11 01", false),
    ] {
        assert_eq!(is_battery_change(&hex(text), 1, 5), expected, "{text}");
    }
}

#[test]
fn unified_battery_uses_percent_or_else_the_rough_level() {
    for (payload, expected) in [
        ([82, 4, 1, 0], charging(82)),
        ([0, 8, 3, 0], level(100)),
        ([0, 4, 0, 0], level(60)),
        ([0, 2, 2, 0], charging(20)),
        ([0, 1, 4, 0], charging(5)),
        ([0, 0, 0, 0], Level::UNKNOWN),
    ] {
        assert_eq!(unified_battery(&payload), expected, "{payload:?}");
    }
}

#[test]
fn battery_voltage_becomes_a_percentage() {
    assert_eq!(battery_voltage(&[0x0E, 0xE3, 0x00]), level(50));
    assert_eq!(battery_voltage(&[0x0E, 0xE3, 0x80]), charging(50));
    for (millivolts, percent) in [(3811, 50), (3835, 55), (4300, 100), (3400, 0)] {
        assert_eq!(voltage_to_percent(millivolts), percent, "{millivolts} mV");
    }
}

#[test]
fn device_name_drops_the_padding() {
    assert_eq!(device_name(b"G502 X PLUS\0\0\0\0\0"), "G502 X PLUS");
    assert_eq!(device_name(b"PRO X SUPERLIGHT"), "PRO X SUPERLIGHT");
}
