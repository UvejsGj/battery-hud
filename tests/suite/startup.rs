use battery_hud::startup::{Autostart, only_copy};
use std::path::Path;

#[test]
fn autostart_can_be_switched_on_and_off() {
    // A key of its own, so that the test leaves the programs that start with Windows alone.
    let key = format!(r"Software\BatteryHudTest{}", std::process::id());
    let autostart = Autostart::new(&key, Path::new(r"C:\My Apps\battery-hud.exe"));
    assert!(!autostart.is_on());

    autostart.set(true).unwrap();
    assert!(autostart.is_on());
    let moved = Autostart::new(&key, Path::new(r"D:\battery-hud.exe"));
    assert!(!moved.is_on(), "the old place is not this program");

    autostart.set(false).unwrap();
    assert!(!autostart.is_on());
    autostart.set(false).unwrap(); // already off

    let removed = std::process::Command::new("reg").args(["delete", &format!(r"HKCU\{key}"), "/f"]).output();
    assert!(removed.unwrap().status.success());
}

#[test]
fn only_one_copy_can_run() {
    let name = format!("BatteryHudTest{}", std::process::id());
    let first = only_copy(&name);
    assert!(first.is_some());
    assert!(only_copy(&name).is_none());
    drop(first);
    assert!(only_copy(&name).is_some());
}
