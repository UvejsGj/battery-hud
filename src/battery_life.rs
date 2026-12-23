//! Learns how long batteries last, from how fast they get empty while the devices are used. Also remembers when they
//! were charged, and how full they were over the last days.
//!
//! No device tells how many hours are left. It depends on how it is used, for example on the lights of a mouse.

use crate::display::Entry;
use crate::history::History;
use crate::model::Level;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Beside the program.
pub const FILE: &str = "battery-life.json";

/// So many percent have to be used, in at least this time, before the hours are more than a guess.
const ENOUGH_PERCENT: f64 = 3.0;
const ENOUGH_SECONDS: f64 = 10.0 * 60.0;
/// Only about the last percents that were used count, so that new habits show soon.
const MEMORY: f64 = 10.0;

/// A device that did not answer for longer was asleep, or the PC was.
const AWAKE: Duration = Duration::from_secs(2 * 60);
/// After a longer time nobody knows why the level is another one.
const WATCHED: Duration = Duration::from_secs(60 * 60);
/// When a level rises more than this at once, the battery was charged or replaced.
const JUMP: u8 = 5;
/// So far a level can waver above the lowest one. Those that come from the voltage waver most.
const WAVER: u8 = 10;
/// Bigger steps come from devices that only know rough levels, such as good and low, or four bars.
const BIGGEST_STEP: u8 = 10;

const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);

/// What is known about one device.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct Use {
    /// It was used this long ...
    seconds: f64,
    /// ... for so many percent.
    percent: f64,
    /// The lowest level since it was charged, and the last one.
    lowest: Option<u8>,
    last: Option<u8>,
    /// For how many seconds it was used at `lowest`, or None when nobody saw it get there.
    since: Option<f64>,
    /// When it was charged the last time, in seconds since 1970.
    charged: Option<u64>,
    history: History,
    #[serde(skip)]
    seen: Option<Instant>,
}

/// What the panel tells about the battery of a device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Life {
    /// How many hours of use are left, and how many a full battery has.
    pub left: Option<f64>,
    pub full: Option<f64>,
    /// When it was charged the last time, in seconds since 1970. Without the cable in this PC that is when the app saw
    /// that the battery is fuller.
    pub charged: Option<u64>,
    pub history: History,
}

impl Use {
    /// `time` is in seconds since 1970. Returns whether something was learned.
    fn watch(&mut self, level: Level, now: Instant, time: u64) -> bool {
        if let Some(percent) = level.percent {
            self.history.add(percent, time);
        }
        if level.charging {
            (self.lowest, self.last, self.since) = (None, None, None);
            self.charged = Some(time);
        }
        let (Some(percent), false) = (level.percent, level.charging) else { return false };

        let away = self.seen.replace(now).map(|seen| now.saturating_duration_since(seen));
        if let (Some(since), Some(time)) = (&mut self.since, away.filter(|time| *time <= AWAKE)) {
            *since += time.as_secs_f64();
        }
        let last = self.last.replace(percent).unwrap_or(percent);
        let lowest = self.lowest.unwrap_or(percent);
        self.lowest = Some(percent.min(lowest));
        let watched = away.is_some_and(|time| time <= WATCHED);

        let rose = percent.saturating_sub(last) > JUMP || percent.saturating_sub(lowest) > WAVER;
        if rose || lowest.saturating_sub(percent) > BIGGEST_STEP {
            (self.lowest, self.since) = (Some(percent), None); // starts over
            if rose {
                self.charged = Some(time);
            }
        } else if percent < lowest
            && watched
            && let Some(time) = self.since.replace(0.0)
        {
            self.learn(time, (lowest - percent).into());
            return true;
        }
        // A drop that nobody watched does not count. The time at the levels before and after it goes together.
        false
    }

    fn learn(&mut self, seconds: f64, percent: f64) {
        self.seconds += seconds;
        self.percent += percent;
        if self.percent > MEMORY {
            self.seconds *= MEMORY / self.percent;
            self.percent = MEMORY;
        }
    }

    fn life(&self, level: Level) -> Life {
        let is_known = self.percent >= ENOUGH_PERCENT && self.seconds >= ENOUGH_SECONDS;
        let full = is_known.then(|| 100.0 * self.seconds / self.percent / 3600.0);
        let percent = level.percent.filter(|_| !level.charging);
        let left = full.zip(percent).map(|(full, percent)| full * f64::from(percent) / 100.0);
        Life { left, full, charged: self.charged, history: self.history.clone() }
    }
}

/// Everything that was learned, by the names of the devices.
#[derive(Default)]
pub struct BatteryLife {
    /// None forgets everything at the end.
    file: Option<PathBuf>,
    devices: BTreeMap<String, Use>,
    saved: String,
    saved_at: Option<Instant>,
}

impl BatteryLife {
    /// Goes on with what is in the file, or starts over when that is missing or broken.
    pub fn open(file: PathBuf) -> Self {
        let saved = fs::read_to_string(&file).unwrap_or_default();
        let devices = serde_json::from_str(&saved).unwrap_or_default();
        Self { file: Some(file), devices, saved, saved_at: None }
    }

    /// Has to be called at least every minute. `time` is the same as `now`, but in seconds since 1970, so that it goes on
    /// while the app does not run.
    pub fn watch(&mut self, entries: &[Entry], now: Instant, time: u64) -> HashMap<String, Life> {
        let mut life = HashMap::new();
        let mut learned = false;
        for entry in entries {
            let Some(name) = &entry.name else { continue };
            if entries.iter().filter(|other| other.name == entry.name).count() > 1 {
                continue; // nobody can tell them apart
            }
            let device = self.devices.entry(name.clone()).or_default();
            learned |= device.watch(entry.level, now, time);
            life.insert(name.clone(), device.life(entry.level));
        }
        let saved_at = *self.saved_at.get_or_insert(now);
        if learned || now.saturating_duration_since(saved_at) >= SAVE_EVERY {
            self.saved_at = Some(now);
            self.save();
        }
        life
    }

    /// The app works without the file, so nobody hears about it when this fails.
    pub fn save(&mut self) {
        let (Some(file), Ok(json)) = (&self.file, serde_json::to_string(&self.devices)) else { return };
        if json == self.saved {
            return;
        }
        // In two steps, so that there is always a whole file.
        let new = file.with_extension("json.new");
        if fs::write(&new, &json).and_then(|()| fs::rename(&new, file)).is_ok() {
            self.saved = json;
        } else {
            let _ = fs::remove_file(&new);
        }
    }
}

pub fn text(hours: f64) -> String {
    rounded(hours) + " left"
}

/// Nobody knows it better than that.
pub fn rounded(hours: f64) -> String {
    let step = match hours {
        ..1.0 => return "Less than 1 h".into(),
        ..20.0 => 1.0,
        ..100.0 => 5.0,
        ..1000.0 => 10.0,
        _ => 100.0,
    };
    format!("About {} h", (hours / step).round() * step)
}
