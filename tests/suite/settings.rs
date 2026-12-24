use battery_hud::settings::{Change, Settings, TrayIcon, change};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

#[test]
fn shipped_file_matches_the_defaults() {
    assert_eq!(Settings::parse(include_str!("../../appsettings.json")).unwrap(), Settings::default());
}

#[test]
fn missing_values_keep_their_defaults() {
    let settings = Settings::parse(r#"{ "MousePollSeconds": 60, "AirPods": { "ModelId": 8228 } }"#).unwrap();
    assert_eq!(settings.mouse_poll_seconds, 60);
    assert_eq!(settings.push_interval_seconds, 5);
    assert_eq!(settings.page_seconds, 5);
    assert_eq!(settings.air_pods.model_id, Some(0x2024));
    assert_eq!(settings.air_pods.min_rssi, -65);
    assert!(settings.check_for_updates);
    assert_eq!(settings.low_battery_percent, 20);
    assert_eq!(settings.screen_off_minutes, 5);
    assert!(settings.notify_when_full);
    assert!(!settings.controller_battery_over_bluetooth, "it can get in the way of a game");
    assert!(settings.hidden_devices.is_empty());
}

#[test]
fn looking_for_updates_can_be_switched_off() {
    assert!(!Settings::parse(r#"{ "CheckForUpdates": false }"#).unwrap().check_for_updates);
}

#[test]
fn zero_minutes_keep_the_screen_on() {
    let limit = |minutes| Settings { screen_off_minutes: minutes, ..Settings::default() }.screen_off();
    assert_eq!(limit(15), Some(Duration::from_secs(15 * 60)));
    assert_eq!(limit(0), None);
}

#[test]
fn accepts_a_file_saved_by_notepad_with_a_byte_order_mark() {
    assert_eq!(Settings::parse("\u{feff}{}").unwrap(), Settings::default());
}

#[test]
fn broken_file_is_an_error() {
    assert!(Settings::parse("{ oops").is_err());
}

/// Others may read the file, but not replace it.
const FILE_SHARE_READ: u32 = 1;

/// A settings file of its own for every test.
struct File(PathBuf);

impl File {
    fn new(test: &str, text: &str) -> Self {
        let path = std::env::temp_dir().join(format!("battery-hud settings {test} {}.json", std::process::id()));
        fs::write(&path, text).unwrap();
        Self(path)
    }

    fn read(&self) -> Settings {
        Settings::parse(&fs::read_to_string(&self.0).unwrap()).unwrap()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn choices_are_saved_and_leave_the_rest_alone() {
    let file = File::new("saved", r#"{ "PageSeconds": 7, "AirPods": { "MinRssi": -50, "ModelId": 8228 } }"#);
    let mut expected = file.read();

    assert_eq!(change(&file.0, &Change::LowBattery(10)).unwrap().low_battery_percent, 10);
    expected.low_battery_percent = 10;
    assert_eq!(file.read(), expected);

    change(&file.0, &Change::PageSeconds(10)).unwrap();
    expected.page_seconds = 10;
    assert_eq!(file.read(), expected);

    change(&file.0, &Change::ScreenOff(15)).unwrap();
    expected.screen_off_minutes = 15;
    assert_eq!(file.read(), expected);

    change(&file.0, &Change::TrayIcon(TrayIcon::Number)).unwrap();
    expected.tray_icon = TrayIcon::Number;
    assert_eq!(file.read(), expected);
}

#[test]
fn switches_can_be_turned_off_and_on_again() {
    let file = File::new("switches", "{}");
    let hide = |name: &str| change(&file.0, &Change::ShowDevice(name.into())).unwrap().hidden_devices;
    assert_eq!(hide("G502 X PLUS"), ["G502 X PLUS"]);
    assert_eq!(hide("AirPods"), ["G502 X PLUS", "AirPods"]);
    assert_eq!(hide("G502 X PLUS"), ["AirPods"]);
    assert_eq!(file.read().hidden_devices, ["AirPods"]);

    let tray = |name: &str| change(&file.0, &Change::TrayDevice(name.into())).unwrap().tray_device;
    assert_eq!(tray("AirPods").as_deref(), Some("AirPods"));
    assert_eq!(tray("G502 X PLUS").as_deref(), Some("G502 X PLUS"), "only one at a time");
    assert_eq!(tray("G502 X PLUS"), None);

    let updates = || change(&file.0, &Change::CheckForUpdates).unwrap().check_for_updates;
    assert_eq!([updates(), updates()], [false, true]);
    let full = || change(&file.0, &Change::NotifyWhenFull).unwrap().notify_when_full;
    assert_eq!([full(), full()], [false, true]);
    let controllers = || change(&file.0, &Change::ControllerBattery).unwrap().controller_battery_over_bluetooth;
    assert_eq!([controllers(), controllers()], [true, false]);
}

/// The file can be missing when someone only copied the program.
#[test]
fn a_missing_file_is_created() {
    let file = File::new("missing", "");
    fs::remove_file(&file.0).unwrap();
    change(&file.0, &Change::PageSeconds(3)).unwrap();
    assert_eq!(file.read(), Settings { page_seconds: 3, ..Default::default() });
}

/// Someone may be editing it right now.
#[test]
fn a_broken_file_is_not_overwritten() {
    let file = File::new("broken", "{ oops");
    assert!(change(&file.0, &Change::PageSeconds(3)).is_err());
    assert_eq!(fs::read_to_string(&file.0).unwrap(), "{ oops");
}

/// It is also meant to be read and edited by people.
#[test]
fn saved_file_looks_like_the_shipped_one() {
    let file = File::new("layout", "{}");
    change(&file.0, &Change::PageSeconds(5)).unwrap();
    let shipped = include_str!("../../appsettings.json").replace("\r\n", "\n");
    assert_eq!(fs::read_to_string(&file.0).unwrap(), shipped);
}

#[test]
fn a_file_that_cannot_be_written_is_an_error_and_leaves_nothing_behind() {
    let file = File::new("locked", "{}");
    let new = file.0.with_extension("json.new");
    let _in_use = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&file.0).unwrap();
    let error = change(&file.0, &Change::PageSeconds(3)).unwrap_err();
    assert!(error.contains("could not be saved"), "{error}");
    assert_eq!((fs::read_to_string(&file.0).unwrap().as_str(), new.exists()), ("{}", false));
}
