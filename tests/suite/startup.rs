use battery_hud::startup::{Autostart, only_copy, tell_version};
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

/// Runs `reg` on a key below HKCU and returns what it says.
fn reg(action: &str, key: &str, rest: &[&str]) -> String {
    let output = std::process::Command::new("reg").args([action, &format!(r"HKCU\{key}")]).args(rest).output().unwrap();
    String::from_utf8_lossy(&output.stdout).into()
}

/// The installer writes the version that it installed. The app can update itself after that.
#[test]
fn windows_hears_about_the_version_after_an_update() {
    let key = format!(r"Software\BatteryHudTestInstalled{}", std::process::id());
    let version = || reg("query", &key, &["/v", "DisplayVersion"]);
    let program = Path::new(r"C:\My Apps\battery-hud.exe");

    tell_version(&key, program, "0.2.0");
    assert_eq!(version(), "", "it was not installed");

    reg("add", &key, &["/v", "DisplayVersion", "/d", "0.1.0", "/f"]);
    tell_version(&key, program, "0.2.0");
    assert!(version().contains("0.1.0"), "nobody knows which copy was installed");

    reg("add", &key, &["/v", "InstallLocation", "/d", r"D:\Other\", "/f"]);
    tell_version(&key, program, "0.2.0");
    assert!(version().contains("0.1.0"), "another copy was installed");

    reg("add", &key, &["/v", "InstallLocation", "/d", r"c:\my apps\", "/f"]);
    tell_version(&key, program, "0.2.0");
    assert!(version().contains("0.2.0"), "{}", version());

    reg("delete", &key, &["/f"]);
}
