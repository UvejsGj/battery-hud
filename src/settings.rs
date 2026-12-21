use serde::Deserialize;

/// Read from appsettings.json beside the program. Missing values keep their defaults.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub push_interval_seconds: u64,
    pub page_seconds: u64,
    pub mouse_poll_seconds: u64,
    pub pods_stale_seconds: u64,
    pub check_for_updates: bool,
    pub air_pods: AirPodsSettings,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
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
            air_pods: AirPodsSettings::default(),
        }
    }
}

impl Default for AirPodsSettings {
    fn default() -> Self {
        Self { min_rssi: -65, model_id: None }
    }
}

impl Settings {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json.trim_start_matches('\u{feff}')) // Notepad can add a byte order mark
    }
}
