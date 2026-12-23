//! Lets what changes in the panel move smoothly to where it belongs.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The name of a device, and which one it is of those with the same name.
pub type Device = (String, usize);

/// What can move.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// The whole panel, when it opens.
    Panel,
    /// From one page of the panel to the next.
    Page,
    /// The icon of the button turns around.
    Refresh,
    /// The height of the row of a device.
    Row(Device),
    /// Whether a device is shown (1) or hidden (0).
    Shown(Device),
    /// How full a battery is. AirPods have three.
    Bar(Device, usize),
    /// Whether the switch with this title is on (1) or off (0).
    Switch(&'static str),
    /// Which one of the choices below this title is chosen.
    Choice(&'static str),
}

/// Remembers where everything is on its way.
pub struct Glide {
    /// Whether anything moves at all.
    moves: bool,
    now: Instant,
    ways: HashMap<Thing, Way>,
}

struct Way {
    from: f32,
    to: f32,
    start: Instant,
    time: Duration,
}

impl Way {
    fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.time
    }

    fn at(&self, now: Instant) -> f32 {
        if self.is_over(now) {
            return self.to;
        }
        let left = 1.0 - now.saturating_duration_since(self.start).as_secs_f32() / self.time.as_secs_f32();
        self.to + (self.from - self.to) * left.powi(3) // fast at first, then slower and slower
    }
}

impl Glide {
    /// If nothing `moves`, everything is where it belongs at once.
    pub fn new(moves: bool, now: Instant) -> Self {
        Self { moves, now, ways: HashMap::new() }
    }

    /// Has to be called before each picture.
    pub fn set_time(&mut self, now: Instant) {
        self.now = now;
    }

    /// Where the thing is right now on its way to `to`. A thing that is new comes from `first`.
    pub fn to(&mut self, thing: Thing, first: f32, to: f32, time: Duration) -> f32 {
        if !self.moves {
            return to;
        }
        let now = self.now;
        let way = self.ways.entry(thing).or_insert(Way { from: first, to: first, start: now, time: Duration::ZERO });
        if way.to != to {
            *way = Way { from: way.at(now), to, start: now, time };
        }
        way.at(now)
    }

    /// Something happens again, from 0 to 1.
    pub fn again(&mut self, thing: Thing, now: Instant, time: Duration) {
        if self.moves {
            self.now = now;
            self.ways.insert(thing, Way { from: 0.0, to: 1.0, start: now, time });
        }
    }

    /// What moves goes back to where it came from, and begins `now`.
    pub fn start_over(&mut self, now: Instant) {
        self.now = now;
        self.ways.values_mut().for_each(|way| way.start = now);
    }

    /// How far it is. 1 also stands for something that never began.
    pub fn part(&self, thing: &Thing) -> f32 {
        self.ways.get(thing).map_or(1.0, |way| way.at(self.now))
    }

    pub fn is_moving(&self) -> bool {
        self.ways.values().any(|way| !way.is_over(self.now))
    }
}

/// Where the light on the bar of a charging battery is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// From the start of the bar (0) to its end (1).
    At(f32),
    /// It comes back after this time.
    In(Duration),
}

/// `open_for` tells how long the panel has been open.
pub fn light(open_for: Duration) -> Light {
    const FIRST: Duration = Duration::from_millis(800);
    const PASS: Duration = Duration::from_millis(1200);
    const EVERY: Duration = Duration::from_millis(2400);
    let Some(since) = open_for.checked_sub(FIRST) else { return Light::In(FIRST - open_for) };
    let since = Duration::from_nanos((since.as_nanos() % EVERY.as_nanos()) as u64);
    if since < PASS { Light::At(since.as_secs_f32() / PASS.as_secs_f32()) } else { Light::In(EVERY - since) }
}
