//! Turns the battery levels into lines for the keyboard screen and the tray icon.

use crate::model::{DeviceStatus, Level, PodsStatus};
use std::time::{Duration, Instant};

/// Longer names are cut, so that the percentage always fits on the screen.
const NAME_LENGTH: usize = 11;

/// Stands for a mouse that has not said its name, or not yet.
pub const UNNAMED_MOUSE: &str = "MOUSE";

/// A device as the user sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// None stands for a mouse that was never found.
    pub name: Option<String>,
    /// The line on the screen.
    pub text: String,
    pub level: Level,
}

/// One entry for every device, starting with the mouse. AirPods are left out once their values are older than
/// `pods_stale`, and a mouse that was never found when there is anything else.
pub fn entries(
    mouse: Option<&DeviceStatus>,
    others: &[DeviceStatus],
    pods: Option<&PodsStatus>,
    now: Instant,
    pods_stale: Duration,
) -> Vec<Entry> {
    let mut entries: Vec<Entry> = others.iter().map(entry).collect();
    let fresh = pods.filter(|p| now.saturating_duration_since(p.at) <= pods_stale);
    entries.extend(fresh.map(pods_entry));

    let missing = DeviceStatus { level: Level::UNKNOWN, name: None };
    let mouse = mouse.unwrap_or(&missing);
    if *mouse != missing || entries.is_empty() {
        entries.insert(0, Entry { name: (*mouse != missing).then(|| full_name(mouse).into()), ..entry(mouse) });
    }
    entries
}

fn full_name(device: &DeviceStatus) -> &str {
    device.name.as_deref().unwrap_or(UNNAMED_MOUSE) // all others get a name before they come here
}

pub fn entry(device: &DeviceStatus) -> Entry {
    let name = full_name(device);
    let short: String = name.chars().take(NAME_LENGTH).collect();
    let text = format!("{} {}", short.trim_end(), text(device.level, "%"));
    Entry { name: Some(name.into()), text, level: device.level }
}

pub fn pods_entry(pods: &PodsStatus) -> Entry {
    let text = format!("L{} R{} C{}", text(pods.left, ""), text(pods.right, ""), text(pods.case, ""));
    // The one that is empty first. One that charges is in the case and only counts when both are.
    let known = [pods.left, pods.right].into_iter().filter(|level| level.percent.is_some());
    let level = known.min_by_key(|level| (level.charging, level.percent)).unwrap_or(Level::UNKNOWN);
    Entry { name: Some("AirPods".into()), text, level }
}

/// The screen has room for two devices at a time.
pub fn page_count(entries: &[String]) -> usize {
    entries.len().div_ceil(2).max(1)
}

/// The two lines of a page. After the last page comes the first one again.
pub fn page(entries: &[String], number: usize) -> [String; 2] {
    let first = number % page_count(entries) * 2;
    [first, first + 1].map(|index| entries.get(index).cloned().unwrap_or_default())
}

/// The text for the tray icon.
pub fn tooltip(entries: &[String], reached: bool) -> String {
    if entries.is_empty() {
        return "All devices are hidden".into();
    }
    let mut text = entries.join("\n");
    if !reached {
        text += "\nCannot reach the keyboard screen";
    }
    text
}

fn text(level: Level, unit: &str) -> String {
    match level.percent {
        Some(percent) => format!("{percent}{unit}{}", if level.charging { "+" } else { "" }),
        None => "--".into(),
    }
}

/// The text for the notification about low batteries, from their names and levels.
pub fn warning(low: &[(String, u8)]) -> String {
    low.iter().map(|(name, percent)| format!("{name} has {percent}% left.")).collect::<Vec<_>>().join("\n")
}
