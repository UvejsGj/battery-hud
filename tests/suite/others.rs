use crate::level;
use battery_hud::model::{DeviceStatus, Level};
use battery_hud::others::{known, watch};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn keyboard(percent: u8) -> DeviceStatus {
    DeviceStatus { level: level(percent), name: Some("G915".into()) }
}

#[test]
fn only_changes_are_passed_on_and_waking_reads_at_once() {
    let devices = Arc::new(Mutex::new(vec![keyboard(60)]));
    let (reads, read) = channel();
    let (wake, inbox) = channel();
    let (changes, changed) = channel();
    let source = devices.clone();
    watch(
        move || {
            reads.send(()).unwrap();
            source.lock().unwrap().clone()
        },
        Duration::from_secs(3600),
        inbox,
        move |devices| changes.send(devices).unwrap(),
    );

    let wait = Duration::from_secs(5);
    assert_eq!(changed.recv_timeout(wait).unwrap(), [keyboard(60)]);
    read.recv_timeout(wait).unwrap();

    wake.send(()).unwrap();
    read.recv_timeout(wait).unwrap(); // read again, nothing new
    *devices.lock().unwrap() = vec![keyboard(59)];
    wake.send(()).unwrap();
    assert_eq!(changed.recv_timeout(wait).unwrap(), [keyboard(59)]);
}

#[test]
fn device_without_a_level_is_left_out_and_one_without_a_name_gets_a_label() {
    assert_eq!(known(DeviceStatus { level: Level::UNKNOWN, name: Some("G915".into()) }, "KEYBOARD"), None);
    let nameless = DeviceStatus { level: level(60), name: None };
    assert_eq!(known(nameless, "KEYBOARD").unwrap().name.as_deref(), Some("KEYBOARD"));
    assert_eq!(known(keyboard(60), "KEYBOARD"), Some(keyboard(60)));
}
