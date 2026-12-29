//! What is in the menu of the tray icon. `tray` shows it.

use crate::settings::{Change, Settings, TrayIcon};

/// The usual choices.
pub const PAGE_SECONDS: [u64; 3] = [3, 5, 10];
pub const LOW_BATTERY: [u8; 3] = [0, 10, 20];
pub const SCREEN_OFF: [u64; 3] = [0, 5, 15];
pub const TRAY_ICONS: [TrayIcon; 3] = [TrayIcon::Logo, TrayIcon::Battery, TrayIcon::Number];

pub struct Menu {
    pub settings: Settings,
    /// The names of all devices that were found so far.
    pub devices: Vec<String>,
    pub update: Update,
    /// What can be sent to GitHub, or None until it was collected.
    pub facts: Option<Vec<String>>,
}

/// What is known about a newer version of the app.
pub enum Update {
    None,
    /// The user wants to know, and GitHub was asked.
    Checking,
    /// The answer to that: there is nothing newer.
    Newest,
    /// GitHub did not answer.
    Unreachable,
    Available {
        /// The name of the version.
        version: String,
        /// What is new in it, one text for each point.
        news: Vec<String>,
    },
    Installing,
}

impl Update {
    /// Whether it makes sense to ask GitHub now.
    pub fn can_check(&self) -> bool {
        matches!(self, Update::None | Update::Newest | Update::Unreachable)
    }
}

pub enum Item {
    Line,
    /// Cannot be chosen.
    Text(String),
    Choice { text: String, ticked: bool, action: Action },
    Group { text: String, items: Vec<Item> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Refresh,
    Update,
    /// Look for an update right now.
    Check,
    /// Show the page of the update on GitHub.
    ReadMore,
    Change(Change),
    Autostart,
    /// Tell GitHub what is missing.
    OpenIssue,
    /// Show the file that `log` writes.
    OpenLog,
    Exit,
}

impl Menu {
    pub fn items(&self, autostart: bool) -> Vec<Item> {
        let settings = &self.settings;
        let mut items = vec![Item::Text(concat!("Battery HUD ", env!("CARGO_PKG_VERSION")).into()), Item::Line];
        match &self.update {
            Update::None | Update::Checking | Update::Newest | Update::Unreachable => {} // see further below
            Update::Available { version, .. } => items.push(choice(format!("Update to {version}"), false, Action::Update)),
            Update::Installing => items.push(Item::Text("Updating...".into())),
        }
        items.extend([
            choice("Refresh", false, Action::Refresh),
            Item::Group { text: "Show".into(), items: self.shown_devices() },
            Item::Group {
                text: "Switch devices every".into(),
                items: choices(PAGE_SECONDS, settings.page_seconds, |n| format!("{n} seconds"), Change::PageSeconds),
            },
            Item::Group {
                text: "Low battery warning".into(),
                items: choices(LOW_BATTERY, settings.low_battery_percent, percent, Change::LowBattery),
            },
            choice(
                "Tell when a battery is full",
                settings.notify_when_full,
                Action::Change(Change::NotifyWhenFull),
            ),
            choice(
                "PS4 battery over Bluetooth",
                settings.controller_battery_over_bluetooth,
                Action::Change(Change::ControllerBattery),
            ),
            Item::Group {
                text: "Turn the keyboard screen off".into(),
                items: choices(SCREEN_OFF, settings.screen_off_minutes, after, Change::ScreenOff),
            },
            Item::Group {
                text: "Tray icon".into(),
                items: TRAY_ICONS.map(|icon| self.tray_icon(icon)).into(),
            },
            choice("Look for updates every day", settings.check_for_updates, Action::Change(Change::CheckForUpdates)),
        ]);
        match &self.update {
            Update::Checking => items.push(Item::Text("Checking for updates...".into())),
            update if update.can_check() => items.push(choice("Check for updates now", false, Action::Check)),
            _ => {}
        }
        items.extend([
            choice("Start with Windows", autostart, Action::Autostart),
            choice("Open the problem log", false, Action::OpenLog),
            choice("Exit", false, Action::Exit),
        ]);
        items
    }

    fn tray_icon(&self, icon: TrayIcon) -> Item {
        choice(format!("{icon:?}"), icon == self.settings.tray_icon, Action::Change(Change::TrayIcon(icon)))
    }

    /// Hidden devices are listed even if they are away, so that they can be shown again.
    fn shown_devices(&self) -> Vec<Item> {
        let hidden = &self.settings.hidden_devices;
        let away = hidden.iter().filter(|name| !self.devices.contains(name));
        let item = |name: &String| choice(name, !hidden.contains(name), Action::Change(Change::ShowDevice(name.clone())));
        let items: Vec<Item> = self.devices.iter().chain(away).map(item).collect();
        if items.is_empty() { vec![Item::Text("No devices found yet".into())] } else { items }
    }
}

fn choice(text: impl Into<String>, ticked: bool, action: Action) -> Item {
    Item::Choice { text: text.into(), ticked, action }
}

fn choices<N: Copy + Ord>(usual: [N; 3], current: N, text: fn(N) -> String, change: fn(N) -> Change) -> Vec<Item> {
    let item = |n| choice(text(n), n == current, Action::Change(change(n)));
    numbers(usual, current).into_iter().map(item).collect()
}

fn after(minutes: u64) -> String {
    match minutes {
        0 => "Never".into(),
        1 => "After 1 minute away".into(),
        _ => format!("After {minutes} minutes away"),
    }
}

/// The usual numbers, and the current one if the settings file has another.
pub fn numbers<N: Copy + Ord>(usual: [N; 3], current: N) -> Vec<N> {
    let mut numbers = usual.to_vec();
    numbers.push(current);
    numbers.sort();
    numbers.dedup();
    numbers
}

pub fn percent(limit: u8) -> String {
    if limit == 0 { "Off".into() } else { format!("{limit}%") }
}
