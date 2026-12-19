use crate::display;
use crate::model::{DeviceStatus, PodsStatus};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub trait Mouse {
    fn read(&mut self) -> DeviceStatus;

    /// Someone uses the mouse with this product number. Returns true when it is now the one to show.
    fn moved(&mut self, product: u16) -> bool;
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
    /// The mouse with this product number is being used.
    Moved(u16),
    /// All devices besides the mouse and the AirPods.
    Others(Vec<DeviceStatus>),
    Pods(PodsStatus),
    Quit,
}

pub struct Options {
    /// How often the lines are sent even if nothing changed. GG forgets the app after a minute of silence.
    pub push_every: Duration,
    pub mouse_poll: Duration,
    pub pods_stale: Duration,
    /// How long two devices stay on the screen before the next ones.
    pub page_time: Duration,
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
            page: 0,
            page_since: Instant::now(),
            shown: None,
            reached: false,
            due: Instant::now(),
        }
    }

    /// Runs until `Quit`, or until every sender of events is gone. Each time something is sent, `on_shown` gets the lines of
    /// all devices, and whether the screen was reached.
    pub fn run(mut self, events: Receiver<Event>, on_shown: impl Fn(&[String], bool)) {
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
                on_shown(&self.entries(Instant::now()), self.reached);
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
        for event in events {
            match event {
                Event::Mouse => mouse_changed = true,
                Event::Moved(product) => mouse_changed |= self.mouse.moved(product),
                Event::Others(devices) => self.others = devices,
                Event::Pods(pods) => self.pods = Some(pods),
                Event::Quit => {} // run() stops before it gets here
            }
        }

        if mouse_changed {
            let before = self.mouse_status.take();
            self.read_mouse(now);
            if self.mouse_status != before {
                self.turn_to(0, now); // the mouse is on the first page
            }
        } else if self.shown.as_ref() == Some(&self.lines(now)) {
            return false; // movements and AirPods signals keep coming, mostly without any news
        }
        self.push(now);
        true
    }

    fn read_mouse(&mut self, now: Instant) {
        self.mouse_read_at = Some(now);
        self.mouse_status = Some(self.mouse.read());
    }

    fn turn_to(&mut self, page: usize, now: Instant) {
        self.page = page % display::page_count(&self.entries(now));
        self.page_since = now;
    }

    fn entries(&self, now: Instant) -> Vec<String> {
        let (mouse, pods) = (self.mouse_status.as_ref(), self.pods.as_ref());
        display::entries(mouse, &self.others, pods, now, self.options.pods_stale)
    }

    fn lines(&self, now: Instant) -> [String; 2] {
        display::page(&self.entries(now), self.page)
    }

    fn push(&mut self, now: Instant) {
        let lines = self.lines(now);
        self.reached = self.display.show(&lines); // if that failed, the next tick tries again
        self.shown = Some(lines);
        self.due = (now + self.options.push_every).min(self.page_since + self.options.page_time);
    }
}
