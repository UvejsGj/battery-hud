//! Finds batteries that got low.

use crate::display::Entry;

/// A battery has to rise this much above the limit before it can get low again, because levels waver a little.
const MARGIN: u8 = 5;

#[derive(Default)]
pub struct LowBattery {
    /// The names of devices that were reported and not charged since.
    reported: Vec<String>,
    limit: u8,
}

impl LowBattery {
    /// Returns whether any battery is at `limit` or below, and the names and levels of those that are so for the first
    /// time. A limit of 0 switches this off, and a new limit starts over.
    pub fn check<'a>(&mut self, entries: impl IntoIterator<Item = &'a Entry>, limit: u8) -> (bool, Vec<(String, u8)>) {
        if self.limit != limit {
            *self = Self { reported: Vec::new(), limit };
        }
        let (mut low, mut new) = (false, Vec::new());
        for entry in entries {
            let Some(name) = &entry.name else { continue };
            let reported = self.reported.contains(name);
            match entry.level.percent {
                None => low |= reported, // asleep
                Some(percent) if entry.level.is_low(limit) => {
                    low = true;
                    if !reported {
                        self.reported.push(name.clone());
                        new.push((name.clone(), percent));
                    }
                }
                Some(percent) if entry.level.charging || percent > limit.saturating_add(MARGIN) => {
                    self.reported.retain(|other| other != name);
                }
                Some(_) => {}
            }
        }
        (low, new)
    }
}
