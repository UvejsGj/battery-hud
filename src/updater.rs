use crate::battery_life::{BatteryLife, Life};
use crate::display::{self, Entry, Page};
use crate::full_battery::FullBattery;
use crate::history::Clock;
use crate::low_battery::LowBattery;
use crate::model::{DeviceId, DeviceStatus, Kind, Other, PodsStatus};
use crate::settings::Settings;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How long the picture stays in one place.
const STEP_TIME: Duration = Duration::from_secs(60);

pub trait Mouse {
    fn read(&mut self) -> DeviceStatus;

    /// Someone uses this mouse. Returns true when another one is shown because of that.
    fn moved(&mut self, mouse: DeviceId) -> bool;
}

pub trait Display {
    /// Returns false when the screen could not be reached.
    fn show(&mut self, page: &Page) -> bool;

    /// Another display takes over the screen.
    fn release(&mut self) {}
}

pub enum Event {
    /// The mouse may have changed: its battery, its cable, or the user asked for a refresh.
    Mouse,
    /// This mouse is being used.
    Moved(DeviceId),
    /// All devices besides the mouse and the AirPods.
    Others(Vec<Other>),
    Pods(PodsStatus),
    /// The user changed the settings.
    Options(Options),
    /// Nobody is at the PC, or someone came back. `done` is dropped as soon as the screen is off or on.
    Away { away: bool, done: Sender<()> },
    Quit,
}

/// What the tray shows.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// All devices at the moment, also hidden ones.
    pub all: Vec<Entry>,
    /// Those that are not hidden.
    pub shown: Vec<Entry>,
    /// What is on the keyboard screen.
    pub page: Page,
    /// Whether the keyboard screen was reached.
    pub reached: bool,
    /// The names of all devices since the start, also of hidden ones and those that went away.
    pub names: Vec<String>,
    /// What is known about the batteries, by the names of the devices.
    pub life: HashMap<String, Life>,
    pub clock: Clock,
    /// Whether a battery is low.
    pub low: bool,
    /// The names and levels of those that just became low.
    pub warnings: Vec<(String, u8)>,
    /// The names of those that just finished charging.
    pub full: Vec<String>,
}

pub struct Options {
    /// How often the page is sent even if nothing changed. GG forgets the app after a minute of silence.
    pub push_every: Duration,
    pub mouse_poll: Duration,
    pub pods_stale: Duration,
    /// How long two devices stay on the screen before the next ones.
    pub page_time: Duration,
    /// The names of devices to leave out.
    pub hidden: Vec<String>,
    /// From here on a battery is low. 0 means never.
    pub low_battery: u8,
    pub notify_when_full: bool,
}

impl From<&Settings> for Options {
    fn from(settings: &Settings) -> Self {
        let at_least_one = |seconds: u64| Duration::from_secs(seconds.max(1));
        Self {
            push_every: at_least_one(settings.push_interval_seconds),
            mouse_poll: at_least_one(settings.mouse_poll_seconds),
            pods_stale: Duration::from_secs(settings.pods_stale_seconds),
            page_time: at_least_one(settings.page_seconds),
            hidden: settings.hidden_devices.clone(),
            low_battery: settings.low_battery_percent,
            notify_when_full: settings.notify_when_full,
        }
    }
}

/// Shows changes as they come in, with a timer as a backup for changes that nothing reported.
pub struct Updater<M, D> {
    mouse: M,
    display: D,
    options: Options,
    mouse_status: Option<DeviceStatus>,
    mouse_read_at: Option<Instant>,
    others: Vec<Other>,
    pods: Option<PodsStatus>,
    seen: Vec<String>,
    battery_life: BatteryLife,
    low_battery: LowBattery,
    full_battery: FullBattery,
    page: usize,
    page_since: Instant,
    shown: Option<Page>,
    /// Whether nobody is there.
    away: bool,
    started: Instant,
    reached: bool,
    due: Instant,
}

impl<M: Mouse, D: Display> Updater<M, D> {
    pub fn new(mouse: M, display: D, options: Options, battery_life: BatteryLife) -> Self {
        Self {
            mouse,
            display,
            options,
            mouse_status: None,
            mouse_read_at: None,
            others: Vec::new(),
            pods: None,
            seen: Vec::new(),
            battery_life,
            low_battery: LowBattery::default(),
            full_battery: FullBattery::default(),
            page: 0,
            page_since: Instant::now(),
            shown: None,
            away: false,
            started: Instant::now(),
            reached: false,
            due: Instant::now(),
        }
    }

    /// Runs until `Quit`, or until every sender of events is gone. `on_shown` is called each time something is sent.
    pub fn run(mut self, events: Receiver<Event>, on_shown: impl Fn(Report)) {
        loop {
            // The timer goes first, so that a steady stream of events cannot hold it back.
            let pushed = match self.due.checked_duration_since(Instant::now()).filter(|wait| !wait.is_zero()) {
                None => self.tick(Instant::now()),
                Some(wait) => match events.recv_timeout(wait) {
                    Ok(first) => {
                        let events: Vec<Event> = std::iter::once(first).chain(events.try_iter()).collect();
                        if events.iter().any(|event| matches!(event, Event::Quit)) {
                            self.battery_life.save();
                            return;
                        }
                        self.handle(events, Instant::now())
                    }
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            };
            if pushed {
                on_shown(self.report(Instant::now()));
            }
        }
    }

    /// The timer went off.
    pub fn tick(&mut self, now: Instant) -> bool {
        let found = self.mouse_status.as_ref().is_some_and(|m| m.level.percent.is_some());
        let recent = self.mouse_read_at.is_some_and(|at| now.saturating_duration_since(at) < self.options.mouse_poll);
        if !(found && recent) {
            self.read_mouse(now);
        }
        if now.saturating_duration_since(self.page_since) >= self.options.page_time {
            self.turn_to(self.page + 1, now);
        }
        self.push(now);
        true
    }

    /// Handles events that arrived together. Returns whether the page was sent.
    pub fn handle(&mut self, events: impl IntoIterator<Item = Event>, now: Instant) -> bool {
        let mut mouse_changed = false;
        let mut options_changed = false;
        let mut came_back = false;
        let mut waiting = Vec::new(); // until this function is done
        for event in events {
            match event {
                Event::Mouse => mouse_changed = true,
                Event::Moved(mouse) => mouse_changed |= self.mouse.moved(mouse),
                Event::Others(devices) => self.others = devices,
                Event::Pods(pods) => self.pods = Some(pods),
                Event::Options(options) => {
                    self.options = options;
                    options_changed = true;
                }
                Event::Away { away, done } => {
                    came_back |= self.away && !away;
                    self.away = away;
                    waiting.push(done);
                }
                Event::Quit => {} // run() stops before it gets here
            }
        }

        if mouse_changed {
            let before = self.mouse_status.take();
            self.read_mouse(now);
            if self.mouse_status != before {
                self.turn_to(0, now); // the mouse is on the first page
            }
        } else if !options_changed && self.shown.as_ref() == Some(&self.page(now)) {
            return false; // movements and AirPods signals keep coming, mostly without any news
        }
        if options_changed || came_back {
            self.turn_to(0, now);
        }
        self.push(now);
        true
    }

    /// Every warning and every full battery is only reported once.
    pub fn report(&mut self, now: Instant) -> Report {
        self.seen.retain(|name| name != Kind::Mouse.label()); // it may have said its name by now
        let all = self.all_entries(now);
        for (index, entry) in all.iter().enumerate() {
            if let Some(name) = entry.name.as_ref().filter(|name| !self.seen.contains(name)) {
                self.seen.insert(index.min(self.seen.len()), name.clone());
            }
        }
        let clock = Clock::now();
        let life = self.battery_life.watch(&all, now, clock.now);
        let shown = self.entries(now);
        let (low, warnings) = self.low_battery.check(&shown, self.options.low_battery);
        let mut full = self.full_battery.check(&shown);
        if !self.options.notify_when_full {
            full.clear();
        }
        let page = self.shown.clone().unwrap_or_default();
        Report { all, shown, page, reached: self.reached, names: self.seen.clone(), life, clock, low, warnings, full }
    }

    fn read_mouse(&mut self, now: Instant) {
        self.mouse_read_at = Some(now);
        self.mouse_status = Some(self.mouse.read());
    }

    fn turn_to(&mut self, page: usize, now: Instant) {
        self.page = page % display::page_count(&self.entries(now));
        self.page_since = now;
    }

    fn entries(&self, now: Instant) -> Vec<Entry> {
        let is_hidden = |entry: &Entry| entry.name.as_ref().is_some_and(|name| self.options.hidden.contains(name));
        self.all_entries(now).into_iter().filter(|entry| !is_hidden(entry)).collect()
    }

    fn all_entries(&self, now: Instant) -> Vec<Entry> {
        let (mouse, pods) = (self.mouse_status.as_ref(), self.pods.as_ref());
        display::entries(mouse, &self.others, pods, now, self.options.pods_stale)
    }

    fn page(&self, now: Instant) -> Page {
        if self.away {
            return Page::default();
        }
        let entries = self.entries(now);
        let count = display::page_count(&entries);
        let number = self.page % count;
        let entries = display::page(&entries, number).to_vec();
        let step = (now.saturating_duration_since(self.started).as_secs() / STEP_TIME.as_secs()) as usize;
        Page { entries, number, count, low_battery: self.options.low_battery, step }
    }

    fn push(&mut self, now: Instant) {
        let page = self.page(now);
        self.reached = self.display.show(&page); // if that failed, the next tick tries again
        self.shown = Some(page);
        self.due = (now + self.options.push_every).min(self.page_since + self.options.page_time);
    }
}
