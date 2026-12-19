use crate::model::{Level, MouseStatus, PodsStatus};
use std::time::{Duration, Instant};

/// Longer mouse names are cut, so that the percentage always fits on the screen.
const NAME_LENGTH: usize = 11;

/// The two lines for the keyboard screen. The second one stays empty until AirPods are found, and their
/// values are not shown once they are older than `pods_stale`.
pub fn lines(
    mouse: Option<&MouseStatus>,
    pods: Option<&PodsStatus>,
    now: Instant,
    pods_stale: Duration,
) -> [String; 2] {
    let name: String =
        mouse.and_then(|m| m.name.as_deref()).unwrap_or("MOUSE").chars().take(NAME_LENGTH).collect();
    let level = mouse.map_or(Level::UNKNOWN, |m| m.level);
    let pods = match pods {
        None => String::new(),
        Some(p) if now.saturating_duration_since(p.at) > pods_stale => "PODS --".into(),
        Some(p) => format!("L{} R{} C{}", text(p.left, ""), text(p.right, ""), text(p.case, "")),
    };
    [format!("{} {}", name.trim_end(), text(level, "%")), pods]
}

/// The text for the tray icon.
pub fn tooltip(lines: &[String; 2], gg_answers: bool) -> String {
    let problem = if gg_answers { "" } else { "SteelSeries GG is not answering" };
    let parts = [&lines[0], &lines[1], problem];
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n")
}

fn text(level: Level, unit: &str) -> String {
    match level.percent {
        Some(percent) => format!("{percent}{unit}{}", if level.charging { "+" } else { "" }),
        None => "--".into(),
    }
}
