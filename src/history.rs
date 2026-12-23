//! Remembers how full a battery was over the last days, for the chart in the panel.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

/// There is one level for each of these, in seconds.
pub const STEP: u64 = 15 * 60;
/// The chart has so many days. Today is the last one.
pub const DAYS: u64 = 7;
const DAY: u64 = 24 * 60 * 60;
const KEPT: usize = (DAYS * DAY / STEP) as usize;
/// Two levels that are fewer steps apart belong to the same line. A device that sleeps for a while is not worth a gap.
const NEAR: i128 = 2 * 60 * 60 / STEP as i128;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct History {
    /// The step of the last level, counted from 1970 on.
    end: u64,
    /// None where nobody could look, for example because the PC was off.
    levels: VecDeque<Option<u8>>,
}

impl History {
    /// `time` is in seconds since 1970. Returns whether this is the first level of a step.
    pub fn add(&mut self, percent: u8, time: u64) -> bool {
        let step = time / STEP;
        if step < self.end {
            // The clock was set back. What comes after now cannot be right.
            let wrong = usize::try_from(self.end - step).unwrap_or(usize::MAX);
            self.levels.truncate(self.levels.len().saturating_sub(wrong));
        } else if step - self.end >= KEPT as u64 {
            self.levels.clear();
        }
        let is_new = self.levels.is_empty() || step > self.end;
        if is_new {
            if !self.levels.is_empty() {
                self.levels.extend((self.end + 1..step).map(|_| None));
            }
            self.levels.push_back(Some(percent));
            self.levels.drain(..self.levels.len().saturating_sub(KEPT));
        } else if let Some(last) = self.levels.back_mut() {
            *last = Some(percent);
        }
        self.end = step;
        is_new
    }

    /// The lines of the chart. Each point has its place in days from the start of the chart, and its percent. There is
    /// a new line after every longer gap.
    pub fn lines(&self, clock: Clock) -> Vec<Vec<(f32, u8)>> {
        let mut lines: Vec<Vec<(f32, u8)>> = Vec::new();
        let mut before = None; // the step of the level before this one
        let first = i128::from(self.end) - self.levels.len() as i128 + 1;
        for (step, level) in (first..).zip(&self.levels) {
            let start = step * i128::from(STEP);
            let (at, end) = (clock.place(start), clock.place(start + i128::from(STEP)));
            let Some(percent) = level.filter(|_| end > 0.0 && start <= i128::from(clock.now)) else { continue };
            let point = (at.max(0.0), percent.min(100));
            if before.is_none_or(|before| step - before > NEAR) {
                lines.push(Vec::new());
            }
            before = Some(step);
            let line = lines.last_mut().expect("the first level begins one");
            // It lasts until the end of its step, unless another one follows.
            line.pop();
            line.extend([point, (end, point.1)]);
        }
        lines.iter().map(|line| needed(line)).collect()
    }
}

/// Leaves out the points between two others with the same level.
fn needed(line: &[(f32, u8)]) -> Vec<(f32, u8)> {
    let is_needed = |at: usize| {
        let same = |other: usize| line.get(other).is_some_and(|point| point.1 == line[at].1);
        at == 0 || !same(at - 1) || !same(at + 1)
    };
    (0..line.len()).filter(|at| is_needed(*at)).map(|at| line[at]).collect()
}

/// What time it is where the PC is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    /// In seconds since 1970.
    pub now: u64,
    /// How many seconds the time here is ahead. Before the last change to or from summer time this was another number,
    /// so days before that begin an hour off in the chart.
    pub offset: i64,
}

impl Clock {
    pub fn now() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        const DAYLIGHT: u32 = 2;
        let mut zone = TIME_ZONE_INFORMATION::default();
        let season = unsafe { GetTimeZoneInformation(&mut zone) };
        let more = if season == DAYLIGHT { zone.DaylightBias } else { zone.StandardBias };
        Self { now, offset: -60 * i64::from(zone.Bias + more) }
    }

    /// Days since 1970, where the PC is.
    fn day(self, time: i128) -> i128 {
        (time + i128::from(self.offset)).div_euclid(DAY.into())
    }

    /// Where a time is in the chart, in days from its start.
    fn place(self, time: i128) -> f32 {
        let start = (self.day(self.now.into()) - i128::from(DAYS) + 1) * i128::from(DAY);
        ((time + i128::from(self.offset) - start) as f64 / DAY as f64) as f32
    }

    /// The names of the days in the chart.
    pub fn days(self) -> [&'static str; DAYS as usize] {
        const NAMES: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]; // 1970 began on a Thursday
        let today = self.day(self.now.into());
        let mut days = std::array::from_fn(|index| {
            let day = today - i128::from(DAYS) + 1 + index as i128;
            NAMES[day.rem_euclid(NAMES.len() as i128) as usize]
        });
        days[DAYS as usize - 1] = "Today";
        days
    }

    pub fn ago(self, time: u64) -> String {
        let hours = self.now.saturating_sub(time) / 3600;
        match self.day(self.now.into()) - self.day(time.into()) {
            _ if hours == 0 => "Less than 1 h ago".into(),
            days if days <= 0 || hours < 12 => format!("{hours} h ago"),
            1 => "Yesterday".into(),
            days => format!("{days} days ago"),
        }
    }
}
