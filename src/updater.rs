use crate::display::{self, Entry, UNNAMED_MOUSE};
use crate::low_battery::LowBattery;
use crate::model::{DeviceId, DeviceStatus, PodsStatus};
use crate::settings::Settings;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub trait Mouse {
    fn read(&mut self) -> DeviceStatus;

    /// Someone uses this mouse. Returns true when another one is shown because of that.
    fn moved(&mut self, mouse: DeviceId) -> bool;
}

pub trait Display {
    /// Returns false when the screen could not be reached.
    fn show(&mut self, lines: &[String; 2]) -> bool;

    /// Another display takes over the screen.
    fn release(&mut self) {}
}

pub enum Event {
    /// The mouse may have changed: its battery, its cable, or the user asked for a refresh.
    Mouse,
    /// This mouse is being used.
    Moved(DeviceId),
    /// All devices besides the mouse and the AirPods.
    Others(Vec<DeviceStatus>),
    Pods(PodsStatus),
    /// The user changed the settings.
    Options(Options),
    Quit,
}

/// What the tray shows.
#[derive(Debug)]
pub struct Report {
    /// The lines of all devices that are not hidden.
    pub entries: Vec<String>,
    /// Whether the keyboard screen was reached.
    pub reached: bool,
    /// The names of all devices since the start, also of hidden ones and those that went away.
    pub devices: Vec<String>,
    /// Whether a battery is low.
    pub low: bool,
    /// The names and levels of those that just became low.
    pub warnings: Vec<(String, u8)>,
}

pub struct Options {
    /// How often the lines are sent even if nothing changed. GG forgets the app after a minute of silence.
    pub push_every: Duration,
    pub mouse_poll: Duration,
    pub pods_stale: Duration,
    /// How long two devices stay on the screen before the next ones.
    pub page_time: Duration,
    /// The names of devices to leave out.
    pub hidden: Vec<String>,
    /// From here on a battery is low. 0 means never.
    pub low_battery: u8,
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
    others: Vec<DeviceStatus>,
    pods: Option<PodsStatus>,
    seen: Vec<String>,
    low_battery: LowBattery,
    page: usize,
    page_since: Instant,
    shown: Option<[String; 2]>,
    reached: bool,
    due: Instant,
}

impl<M: Mouse, D: Display> Updater<M, D> {
    pub fn new(mouse: M, display: D, options: Options) -> Self {
        Self {
            mouse,
            display,
            options,
            mouse_status: None,
            mouse_read_at: None,
            others: Vec::new(),
            pods: None,
            seen: Vec::new(),
            low_battery: LowBattery::default(),
            page: 0,
            page_since: Instant::now(),
            shown: None,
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

    /// Handles events that arrived together. Returns whether the lines were sent.
    pub fn handle(&mut self, events: impl IntoIterator<Item = Event>, now: Instant) -> bool {
        let mut mouse_changed = false;
        let mut options_changed = false;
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
                Event::Quit => {} // run() stops before it gets here
            }
        }

        if mouse_changed {
            let before = self.mouse_status.take();
            self.read_mouse(now);
            if self.mouse_status != before {
                self.turn_to(0, now); // the mouse is on the first page
            }
        } else if !options_changed && self.shown.as_ref() == Some(&self.lines(now)) {
            return false; // movements and AirPods signals keep coming, mostly without any news
        }
        if options_changed {
            self.turn_to(0, now);
        }
        self.push(now);
        true
    }

    /// Every warning is only reported once.
    pub fn report(&mut self, now: Instant) -> Report {
        self.seen.retain(|name| name != UNNAMED_MOUSE); // it may have said its name by now
        for (index, entry) in self.all_entries(now).into_iter().enumerate() {
            if let Some(name) = entry.name.filter(|name| !self.seen.contains(name)) {
                self.seen.insert(index.min(self.seen.len()), name);
            }
        }
        let (low, warnings) = self.low_battery.check(&self.entries(now), self.options.low_battery);
        Report { entries: self.texts(now), reached: self.reached, devices: self.seen.clone(), low, warnings }
    }

    fn read_mouse(&mut self, now: Instant) {
        self.mouse_read_at = Some(now);
        self.mouse_status = Some(self.mouse.read());
    }

    fn turn_to(&mut self, page: usize, now: Instant) {
        self.page = page % display::page_count(&self.texts(now));
        self.page_since = now;
    }

    fn entries(&self, now: Instant) -> Vec<Entry> {
        let is_hidden = |entry: &Entry| entry.name.as_ref().is_some_and(|name| self.options.hidden.contains(name));
        self.all_entries(now).into_iter().filter(|entry| !is_hidden(entry)).collect()
    }

    fn texts(&self, now: Instant) -> Vec<String> {
        self.entries(now).into_iter().map(|entry| entry.text).collect()
    }

    fn all_entries(&self, now: Instant) -> Vec<Entry> {
        let (mouse, pods) = (self.mouse_status.as_ref(), self.pods.as_ref());
        display::entries(mouse, &self.others, pods, now, self.options.pods_stale)
    }

    fn lines(&self, now: Instant) -> [String; 2] {
        display::page(&self.texts(now), self.page)
    }

    fn push(&mut self, now: Instant) {
        let lines = self.lines(now);
        self.reached = self.display.show(&lines); // if that failed, the next tick tries again
        self.shown = Some(lines);
        self.due = (now + self.options.push_every).min(self.page_since + self.options.page_time);
    }
}
