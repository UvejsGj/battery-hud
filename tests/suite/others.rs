use crate::level;
use battery_hud::model::{DeviceStatus, Kind, Level, Other};
use battery_hud::others::{known, watch};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn keyboard(percent: u8) -> Other {
    Other { kind: Kind::Keyboard, status: DeviceStatus { level: level(percent), name: Some("G915".into()) } }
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
fn device_without_a_level_is_left_out() {
    assert_eq!(known(Kind::Keyboard, DeviceStatus { level: Level::UNKNOWN, name: Some("G915".into()) }), None);
    assert_eq!(known(Kind::Keyboard, keyboard(60).status), Some(keyboard(60)));
}
