//! The file appsettings.json beside the program. The menu changes some of it, the rest is for editing by hand.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

/// Missing values keep their defaults.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub push_interval_seconds: u64,
    pub page_seconds: u64,
    pub mouse_poll_seconds: u64,
    pub pods_stale_seconds: u64,
    pub check_for_updates: bool,
    /// The names of devices that are neither shown nor warned about.
    pub hidden_devices: Vec<String>,
    /// 0 means no warning.
    pub low_battery_percent: u8,
    /// Whether to tell when a battery is done charging.
    pub notify_when_full: bool,
    /// How long the keyboard screen stays on when nobody is there. 0 means always.
    pub screen_off_minutes: u64,
    pub air_pods: AirPodsSettings,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AirPodsSettings {
    /// Weaker signals are treated as someone else's AirPods.
    pub min_rssi: i16,
    /// Only accept this model, or any model when None.
    pub model_id: Option<u16>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            push_interval_seconds: 5,
            page_seconds: 5,
            mouse_poll_seconds: 30,
            pods_stale_seconds: 120,
            check_for_updates: true,
            hidden_devices: Vec::new(),
            low_battery_percent: 20,
            notify_when_full: true,
            screen_off_minutes: 5,
            air_pods: AirPodsSettings::default(),
        }
    }
}

impl Default for AirPodsSettings {
    fn default() -> Self {
        Self { min_rssi: -65, model_id: None }
    }
}

/// Something that was chosen in the menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Shows a hidden device, or hides a shown one.
    ShowDevice(String),
    PageSeconds(u64),
    LowBattery(u8),
    /// On or off.
    NotifyWhenFull,
    /// In minutes.
    ScreenOff(u64),
    /// On or off.
    CheckForUpdates,
}

impl Settings {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json.trim_start_matches('\u{feff}')) // Notepad can add a byte order mark
    }

    /// A missing file gives the defaults.
    pub fn load(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(json) => Self::parse(&json).map_err(|error| format!("{} is not valid: {error}", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    /// How long nobody has to be there before the keyboard screen goes off.
    pub fn screen_off(&self) -> Option<Duration> {
        (self.screen_off_minutes > 0).then(|| Duration::from_secs(self.screen_off_minutes.saturating_mul(60)))
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::ShowDevice(name) => match self.hidden_devices.iter().position(|hidden| hidden == name) {
                Some(index) => _ = self.hidden_devices.remove(index),
                None => self.hidden_devices.push(name.clone()),
            },
            Change::PageSeconds(seconds) => self.page_seconds = *seconds,
            Change::LowBattery(percent) => self.low_battery_percent = *percent,
            Change::NotifyWhenFull => self.notify_when_full = !self.notify_when_full,
            Change::ScreenOff(minutes) => self.screen_off_minutes = *minutes,
            Change::CheckForUpdates => self.check_for_updates = !self.check_for_updates,
        }
    }
}

/// Saves a choice. The file is read again first, because it may have been edited while the app runs.
pub fn change(path: &Path, change: &Change) -> Result<Settings, String> {
    let mut settings = Settings::load(path)?;
    settings.apply(change);
    let json = serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())? + "\n";
    // In two steps, so that there is always a whole file.
    let new = path.with_extension("json.new");
    match fs::write(&new, json).and_then(|()| fs::rename(&new, path)) {
        Ok(()) => Ok(settings),
        Err(error) => {
            let _ = fs::remove_file(&new);
            Err(format!("{} could not be saved: {error}", path.display()))
        }
    }
}
