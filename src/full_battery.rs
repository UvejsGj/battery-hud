//! Finds batteries that are done charging.

use crate::display::Entry;
use std::collections::HashMap;

/// A battery that was full has to get this low before it can be full again, because levels waver a little.
const USED: u8 = 90;

/// The devices that charge or were full, with their names.
#[derive(Default)]
pub struct FullBattery(HashMap<String, State>);

#[derive(Clone, Copy, PartialEq)]
enum State {
    Charging,
    Full,
}

impl FullBattery {
    /// Returns the names of those that charged and are full now. Every one is only returned once.
    pub fn check<'a>(&mut self, entries: impl IntoIterator<Item = &'a Entry>) -> Vec<String> {
        let mut new = Vec::new();
        for entry in entries {
            let Some(name) = &entry.name else { continue };
            let before = self.0.get(name).copied();
            let state = match (before, entry.level.percent) {
                (_, Some(100)) => Some(State::Full),
                (Some(State::Full), None) => before,
                (Some(State::Full), Some(percent)) if percent > USED => before,
                (_, _) if entry.level.charging => Some(State::Charging),
                (_, None) => before, // asleep
                (_, Some(_)) => None,
            };
            if (before, state) == (Some(State::Charging), Some(State::Full)) {
                new.push(name.clone());
            }
            match state {
                Some(state) => _ = self.0.insert(name.clone(), state),
                None => _ = self.0.remove(name),
            }
        }
        new
    }
}
