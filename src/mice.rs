//! Follows the mouse in use, whoever made it.

use crate::model::{DeviceId, DeviceStatus, Found, Level};
use crate::updater::Mouse;

/// What a source says about a mouse that is being used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved {
    /// It is not one of this source, or its battery cannot be read.
    Unknown,
    /// `read` already gives this one.
    Same,
    /// `read` gives this one from now on.
    Changed,
}

/// The mice of one maker or one kind of connection.
pub trait Source: Send {
    /// The mouse that was used last, or another one when that one is switched off.
    fn read(&mut self) -> DeviceStatus;

    /// Called about once a second while a mouse is used.
    fn moved(&mut self, mouse: DeviceId) -> Moved;
}

/// All sources together.
pub struct Mice {
    sources: Vec<Box<dyn Source>>,
    shown: usize,
    /// Mice that move but have no battery to ask for, remembered until the next read.
    without_battery: Vec<DeviceId>,
}

impl Mice {
    pub fn new(sources: Vec<Box<dyn Source>>) -> Self {
        Self { sources, shown: 0, without_battery: Vec::new() }
    }
}

impl Mouse for Mice {
    fn moved(&mut self, mouse: DeviceId) -> bool {
        if self.without_battery.contains(&mouse) {
            return false;
        }
        for (index, source) in self.sources.iter_mut().enumerate() {
            let moved = source.moved(mouse);
            if moved != Moved::Unknown {
                let other_source = std::mem::replace(&mut self.shown, index) != index;
                return other_source || moved == Moved::Changed;
            }
        }
        self.without_battery.push(mouse);
        false
    }

    fn read(&mut self) -> DeviceStatus {
        self.without_battery.clear();
        let status = self.sources[self.shown].read();
        if status.level.percent.is_some() {
            return status;
        }
        for index in (0..self.sources.len()).filter(|index| *index != self.shown) {
            let other = self.sources[index].read();
            if other.level.percent.is_some() {
                self.shown = index;
                return other;
            }
        }
        status
    }
}

type Find = Box<dyn FnMut() -> Vec<Found> + Send>;

/// A source for mice that can simply be listed with their levels.
pub struct Listed {
    mine: Box<dyn Fn(DeviceId) -> bool + Send>,
    find: Find,
    shown: Option<DeviceId>,
    awake: bool,
    /// Kept while the mouse is asleep, so the label does not change.
    name: Option<String>,
}

impl Listed {
    /// `mine` says whether a mouse can be among those that `find` lists.
    pub fn new(
        mine: impl Fn(DeviceId) -> bool + Send + 'static,
        find: impl FnMut() -> Vec<Found> + Send + 'static,
    ) -> Self {
        Self { mine: Box::new(mine), find: Box::new(find), shown: None, awake: false, name: None }
    }
}

impl Source for Listed {
    fn read(&mut self) -> DeviceStatus {
        let mut found = (self.find)();
        let shown = found.iter().position(|mouse| Some(mouse.id) == self.shown).unwrap_or(0);
        self.awake = shown < found.len();
        if !self.awake {
            return DeviceStatus { level: Level::UNKNOWN, name: self.name.clone() };
        }
        let mouse = found.swap_remove(shown);
        self.shown = Some(mouse.id);
        self.name = mouse.status.name.clone();
        mouse.status
    }

    fn moved(&mut self, mouse: DeviceId) -> Moved {
        if self.awake && self.shown == Some(mouse) {
            return Moved::Same;
        }
        if !(self.mine)(mouse) || !(self.find)().iter().any(|found| found.id == mouse) {
            return Moved::Unknown;
        }
        self.shown = Some(mouse);
        self.awake = true;
        Moved::Changed
    }
}
