use battery_hud::menu::{Action, Item, Menu, Update};
use battery_hud::settings::{Change, Settings, TrayIcon};

fn menu(devices: &[&str], change: impl Fn(&mut Settings)) -> Menu {
    let mut settings = Settings::default();
    change(&mut settings);
    Menu { settings, devices: devices.iter().map(|name| name.to_string()).collect(), update: Update::None, facts: None }
}

/// The menu as text: `*` for a tick, `(...)` for grey, and what is in a group indented.
fn text(items: &[Item]) -> Vec<String> {
    let mut lines = Vec::new();
    for item in items {
        match item {
            Item::Line => lines.push("---".into()),
            Item::Text(text) => lines.push(format!("({text})")),
            Item::Choice { text, ticked, .. } => lines.push(format!("{}{text}", if *ticked { "*" } else { "" })),
            Item::Group { text: name, items } => {
                lines.push(format!("{name} >"));
                lines.extend(text(items).iter().map(|line| format!("  {line}")));
            }
        }
    }
    lines
}

/// The action behind a text, also in groups.
fn action(items: &[Item], wanted: &str) -> Option<Action> {
    items.iter().find_map(|item| match item {
        Item::Choice { text, action, .. } if text == wanted => Some(action.clone()),
        Item::Group { items, .. } => action(items, wanted),
        _ => None,
    })
}

/// The lines of one group.
fn group(menu: &Menu, name: &str) -> Vec<String> {
    let lines = text(&menu.items(false)).into_iter().skip_while(|line| *line != format!("{name} >")).skip(1);
    lines.map_while(|line| line.strip_prefix("  ").map(String::from)).collect()
}

#[test]
fn everything_is_in_the_menu() {
    let title = concat!("(Battery HUD ", env!("CARGO_PKG_VERSION"), ")");
    assert_eq!(text(&menu(&["G502 X PLUS", "AirPods"], |s| s.hidden_devices = vec!["AirPods".into()]).items(true)), [
        title,
        "---",
        "Refresh",
        "Show >",
        "  *G502 X PLUS",
        "  AirPods",
        "Switch devices every >",
        "  3 seconds",
        "  *5 seconds",
        "  10 seconds",
        "Low battery warning >",
        "  Off",
        "  10%",
        "  *20%",
        "*Tell when a battery is full",
        "PS4 battery over Bluetooth",
        "Turn the keyboard screen off >",
        "  Never",
        "  *After 5 minutes away",
        "  After 15 minutes away",
        "Tray icon >",
        "  Logo",
        "  *Battery",
        "  Number",
        "*Look for updates every day",
        "Check for updates now",
        "*Start with Windows",
        "Open the problem log",
        "Exit",
    ]);
}

#[test]
fn every_choice_does_what_it_says() {
    let items = menu(&["G502 X PLUS"], |_| {}).items(false);
    let of = |text: &str| action(&items, text).unwrap_or_else(|| panic!("{text} is missing"));
    assert_eq!(of("Refresh"), Action::Refresh);
    assert_eq!(of("Open the problem log"), Action::OpenLog);
    assert_eq!(of("G502 X PLUS"), Action::Change(Change::ShowDevice("G502 X PLUS".into())));
    assert_eq!(of("3 seconds"), Action::Change(Change::PageSeconds(3)));
    assert_eq!(of("Off"), Action::Change(Change::LowBattery(0)));
    assert_eq!(of("10%"), Action::Change(Change::LowBattery(10)));
    assert_eq!(of("Tell when a battery is full"), Action::Change(Change::NotifyWhenFull));
    assert_eq!(of("PS4 battery over Bluetooth"), Action::Change(Change::ControllerBattery));
    assert_eq!(of("Never"), Action::Change(Change::ScreenOff(0)));
    assert_eq!(of("After 15 minutes away"), Action::Change(Change::ScreenOff(15)));
    assert_eq!(of("Number"), Action::Change(Change::TrayIcon(TrayIcon::Number)));
    assert_eq!(of("Look for updates every day"), Action::Change(Change::CheckForUpdates));
    assert_eq!(of("Check for updates now"), Action::Check);
    assert_eq!(of("Start with Windows"), Action::Autostart);
    assert_eq!(of("Exit"), Action::Exit);
}

/// Otherwise nobody could show it again without editing the file.
#[test]
fn a_hidden_device_that_is_away_is_still_listed() {
    let hidden = |s: &mut Settings| s.hidden_devices = vec!["G915".into()];
    assert_eq!(group(&menu(&["G502 X PLUS"], hidden), "Show"), ["*G502 X PLUS", "G915"]);
    assert_eq!(group(&menu(&[], |_| {}), "Show"), ["(No devices found yet)"]);
}

/// They can be set in the file.
#[test]
fn other_values_from_the_file_are_offered_too() {
    let menu = menu(&[], |s| (s.page_seconds, s.low_battery_percent, s.screen_off_minutes) = (7, 35, 1));
    assert_eq!(group(&menu, "Switch devices every"), ["3 seconds", "5 seconds", "*7 seconds", "10 seconds"]);
    assert_eq!(group(&menu, "Low battery warning"), ["Off", "10%", "20%", "*35%"]);
    let off = ["Never", "*After 1 minute away", "After 5 minutes away", "After 15 minutes away"];
    assert_eq!(group(&menu, "Turn the keyboard screen off"), off);
}

#[test]
fn an_update_comes_first() {
    let mut menu = menu(&[], |_| {});
    menu.update = Update::Available { version: "0.2.0".into(), news: Vec::new() };
    let items = menu.items(false);
    assert_eq!(text(&items)[2..4], ["Update to 0.2.0", "Refresh"]);
    assert_eq!(action(&items, "Update to 0.2.0"), Some(Action::Update));
    menu.update = Update::Installing;
    assert_eq!(text(&menu.items(false))[2..4], ["(Updating...)", "Refresh"]);
}

#[test]
fn a_check_is_only_there_when_it_makes_sense() {
    let mut menu = menu(&[], |_| {});
    let mut with = |update| {
        menu.update = update;
        text(&menu.items(false)).into_iter().filter(|line| line.contains("heck")).collect::<Vec<_>>()
    };
    for update in [Update::None, Update::Newest, Update::Unreachable] {
        assert_eq!(with(update), ["Check for updates now"]);
    }
    assert_eq!(with(Update::Checking), ["(Checking for updates...)"]);
    assert_eq!(with(Update::Available { version: "0.2.0".into(), news: Vec::new() }), [""; 0]);
    assert_eq!(with(Update::Installing), [""; 0]);
}
