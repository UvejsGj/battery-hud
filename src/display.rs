//! Turns the battery levels into lines for the keyboard screen and the tray icon.

use crate::model::{DeviceStatus, Level, PodsStatus};
use std::time::{Duration, Instant};

/// Longer names are cut, so that the percentage always fits on the screen.
const NAME_LENGTH: usize = 11;

/// One line for every device, starting with the mouse. AirPods are left out once their values are older than
/// `pods_stale`, and a mouse that was never found when there is anything else.
pub fn entries(
    mouse: Option<&DeviceStatus>,
    others: &[DeviceStatus],
    pods: Option<&PodsStatus>,
    now: Instant,
    pods_stale: Duration,
) -> Vec<String> {
    let mut entries: Vec<String> = others.iter().map(entry).collect();
    let fresh = pods.filter(|p| now.saturating_duration_since(p.at) <= pods_stale);
    entries.extend(fresh.map(pods_entry));

    let missing = DeviceStatus { level: Level::UNKNOWN, name: None };
    let mouse = mouse.unwrap_or(&missing);
    if *mouse != missing || entries.is_empty() {
        entries.insert(0, entry(mouse));
    }
    entries
}

pub fn entry(device: &DeviceStatus) -> String {
    let name: String = device.name.as_deref().unwrap_or("MOUSE").chars().take(NAME_LENGTH).collect();
    format!("{} {}", name.trim_end(), text(device.level, "%"))
}

pub fn pods_entry(pods: &PodsStatus) -> String {
    format!("L{} R{} C{}", text(pods.left, ""), text(pods.right, ""), text(pods.case, ""))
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
pub fn tooltip(entries: &[String], gg_answers: bool) -> String {
    let mut text = entries.join("\n");
    if !gg_answers {
        text += "\nSteelSeries GG is not answering";
    }
    text
}

fn text(level: Level, unit: &str) -> String {
    match level.percent {
        Some(percent) => format!("{percent}{unit}{}", if level.charging { "+" } else { "" }),
        None => "--".into(),
    }
}
