use crate::display;
use crate::model::{MouseStatus, PodsStatus};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub trait Mouse {
    fn read(&mut self) -> MouseStatus;

    /// Someone uses the mouse with this product number. Returns true when it is now the one to show.
    fn moved(&mut self, product: u16) -> bool;
}

pub trait Display {
    /// Returns false when the screen could not be reached.
    fn show(&mut self, lines: &[String; 2]) -> bool;
}

pub enum Event {
    /// The mouse may have changed: its battery, its cable, or the user asked for a refresh.
    Mouse,
    /// The mouse with this product number is being used.
    Moved(u16),
    Pods(PodsStatus),
}

pub struct Options {
    /// How often the lines are sent even if nothing changed. GG forgets the app after a minute of silence.
    pub push_every: Duration,
    pub mouse_poll: Duration,
    pub pods_stale: Duration,
}

/// Shows changes as they come in, with a timer as a backup for changes that nothing reported.
pub struct Updater<M, D> {
    mouse: M,
    display: D,
    options: Options,
    mouse_status: Option<MouseStatus>,
    mouse_read_at: Option<Instant>,
    pods: Option<PodsStatus>,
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
            pods: None,
            shown: None,
            reached: false,
            due: Instant::now(),
        }
    }

    /// Runs until every sender of events is gone. `on_shown` gets the lines each time they are sent, and
    /// whether they reached the screen.
    pub fn run(mut self, events: Receiver<Event>, on_shown: impl Fn(&[String; 2], bool)) {
        loop {
            // The timer goes first, so that a steady stream of events cannot hold it back.
            let pushed = match self.due.checked_duration_since(Instant::now()).filter(|wait| !wait.is_zero()) {
                None => self.tick(Instant::now()),
                Some(wait) => match events.recv_timeout(wait) {
                    Ok(first) => self.handle(std::iter::once(first).chain(events.try_iter()), Instant::now()),
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            };
            if pushed && let Some(lines) = &self.shown {
                on_shown(lines, self.reached);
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
                Event::Pods(pods) => self.pods = Some(pods),
            }
        }

        if mouse_changed {
            self.read_mouse(now);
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

    fn lines(&self, now: Instant) -> [String; 2] {
        display::lines(self.mouse_status.as_ref(), self.pods.as_ref(), now, self.options.pods_stale)
    }

    fn push(&mut self, now: Instant) {
        let lines = self.lines(now);
        self.reached = self.display.show(&lines); // if GG is away, the next tick tries again
        self.shown = Some(lines);
        self.due = now + self.options.push_every;
    }
}
