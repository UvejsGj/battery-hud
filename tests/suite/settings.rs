use battery_hud::settings::Settings;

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
}

#[test]
fn looking_for_updates_can_be_switched_off() {
    assert!(!Settings::parse(r#"{ "CheckForUpdates": false }"#).unwrap().check_for_updates);
}

#[test]
fn accepts_a_file_saved_by_notepad_with_a_byte_order_mark() {
    assert_eq!(Settings::parse("\u{feff}{}").unwrap(), Settings::default());
}

#[test]
fn broken_file_is_an_error() {
    assert!(Settings::parse("{ oops").is_err());
}
