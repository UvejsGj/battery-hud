//! Turns the battery levels into pages for the keyboard screen and text for the tray icon.

use crate::model::{DeviceStatus, Kind, Level, Other, PodsStatus};
use std::fmt;
use std::time::{Duration, Instant};

/// The screen has room for two devices at a time.
const PER_PAGE: usize = 2;

/// A device as the user sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    /// None stands for a mouse that was never found.
    pub name: Option<String>,
    pub level: Level,
    /// The left one, the right one and the case of AirPods.
    pub parts: Option<[Level; 3]>,
}

impl Entry {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(self.kind.label())
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let percent = |level: Level| level.percent.map_or("--".into(), |percent| format!("{percent}%"));
        match self.parts {
            Some([left, right, case]) => {
                write!(to, "{} left {}, right {}, case {}", self.name(), percent(left), percent(right), percent(case))
            }
            None if self.level.charging => write!(to, "{} {}, charging", self.name(), percent(self.level)),
            None => write!(to, "{} {}", self.name(), percent(self.level)),
        }
    }
}

/// What is on the keyboard screen at one moment. The default is a dark screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// Two at most.
    pub entries: Vec<Entry>,
    pub number: usize,
    /// How many pages there are.
    pub count: usize,
    /// From here on a level stands out. 0 means never.
    pub low_battery: u8,
    /// How often the picture has moved, so that it does not burn in.
    pub step: usize,
}

/// One entry for every device, starting with the mouse. AirPods are left out once their values are older than
/// `pods_stale`, and a mouse that was never found when there is anything else.
pub fn entries(
    mouse: Option<&DeviceStatus>,
    others: &[Other],
    pods: Option<&PodsStatus>,
    now: Instant,
    pods_stale: Duration,
) -> Vec<Entry> {
    let mut entries: Vec<Entry> = others.iter().map(|other| entry(other.kind, &other.status)).collect();
    let fresh = pods.filter(|p| now.saturating_duration_since(p.at) <= pods_stale);
    entries.extend(fresh.map(pods_entry));

    let missing = DeviceStatus { level: Level::UNKNOWN, name: None };
    let mouse = mouse.unwrap_or(&missing);
    if *mouse != missing {
        entries.insert(0, entry(Kind::Mouse, mouse));
    } else if entries.is_empty() {
        entries.push(Entry { name: None, ..entry(Kind::Mouse, mouse) });
    }
    entries
}

pub fn entry(kind: Kind, device: &DeviceStatus) -> Entry {
    let name = device.name.as_deref().unwrap_or(kind.label());
    Entry { kind, name: Some(name.into()), level: device.level, parts: None }
}

pub fn pods_entry(pods: &PodsStatus) -> Entry {
    // The one that is empty first. One that charges is in the case and only counts when both are.
    let known = [pods.left, pods.right].into_iter().filter(|level| level.percent.is_some());
    let level = known.min_by_key(|level| (level.charging, level.percent)).unwrap_or(Level::UNKNOWN);
    let parts = Some([pods.left, pods.right, pods.case]);
    Entry { kind: Kind::Earbuds, name: Some("AirPods".into()), level, parts }
}

pub fn page_count(entries: &[Entry]) -> usize {
    entries.len().div_ceil(PER_PAGE).max(1)
}

/// The devices on a page. After the last page comes the first one again.
pub fn page(entries: &[Entry], number: usize) -> &[Entry] {
    entries.chunks(PER_PAGE).nth(number % page_count(entries)).unwrap_or_default()
}

/// The text for the tray icon.
pub fn tooltip(entries: &[Entry], reached: bool) -> String {
    if entries.is_empty() {
        return "All devices are hidden".into();
    }
    let mut text = entries.iter().map(Entry::to_string).collect::<Vec<_>>().join("\n");
    if !reached {
        text += "\nCannot reach the keyboard screen";
    }
    text
}

/// The text for the notification about low batteries, from their names and levels.
pub fn warning(low: &[(String, u8)]) -> String {
    low.iter().map(|(name, percent)| format!("{name} has {percent}% left.")).collect::<Vec<_>>().join("\n")
}
