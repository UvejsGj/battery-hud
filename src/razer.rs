//! Reads the battery of Razer wireless mice and keyboards.
//!
//! The messages were worked out by the OpenRazer project (https://github.com/openrazer/openrazer). A device
//! keeps one message for everyone: a request is written to it, and later replaced by the answer.

use crate::hid;
use crate::model::{DeviceId, DeviceStatus, Found, Kind, Level};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

pub const MAKER: u16 = 0x1532;

/// Report number 0 and 90 bytes: status, transaction number, 3 unused, length, class, command, 80 bytes of
/// data, checksum and another unused one.
pub const REPORT: usize = 91;
const CLASS: u8 = 0x07;
const BATTERY: u8 = 0x80;
const CHARGING: u8 = 0x84;

/// How long to wait before looking for an answer, and how often to look and to ask again.
pub const WAIT: Duration = Duration::from_millis(15);
const LOOKS: usize = 8;
const ATTEMPTS: usize = 3;

pub trait Port: Send {
    fn product(&self) -> u16;
    fn name(&self) -> Option<String>;
    fn set(&self, report: &[u8]) -> bool;
    fn get(&self, report: &mut [u8]) -> bool;
}

type Open = Box<dyn FnMut() -> Vec<Box<dyn Port>> + Send>;

pub struct Reader {
    kind: Kind,
    wait: Duration,
    open: Open,
    /// The transaction number that each product answers to.
    transactions: HashMap<u16, u8>,
    /// Products without a battery, such as everything with only a cable.
    without_battery: HashSet<u16>,
}

enum Answer {
    Value(u8),
    Refused,
    Nothing,
}

impl Reader {
    /// For the real devices on this PC.
    pub fn connected(kind: Kind) -> Self {
        Self::new(kind, WAIT, || hid::open_features(MAKER, REPORT))
    }

    pub fn new(
        kind: Kind,
        wait: Duration,
        open: impl FnMut() -> Vec<Box<dyn Port>> + Send + 'static,
    ) -> Self {
        Self {
            kind,
            wait,
            open: Box::new(open),
            transactions: HashMap::new(),
            without_battery: HashSet::new(),
        }
    }

    /// The devices that are awake.
    pub fn find(&mut self) -> Vec<Found> {
        let mut found: Vec<Found> = Vec::new();
        for port in (self.open)() {
            let product = port.product();
            let id = DeviceId::Usb { maker: MAKER, product };
            let done = self.without_battery.contains(&product) || found.iter().any(|device| device.id == id);
            if done || kind(product) != Some(self.kind) {
                continue;
            }
            if let Some(level) = self.read(&*port) {
                let name = port.name().map(|name| name.trim_start_matches("Razer ").trim().to_string());
                let status = DeviceStatus { level, name: name.filter(|name| !name.is_empty()) };
                found.push(Found { id, kind: self.kind, status });
            }
        }
        found
    }

    fn read(&mut self, port: &dyn Port) -> Option<Level> {
        let product = port.product();
        let known = self.transactions.get(&product).copied();
        let possible: &[u8] =
            if self.kind == Kind::Mouse { &[0x1F, 0x3F, 0xFF] } else { &[0x9F, 0x1F, 0x3F] };
        let mut refused = true;
        for transaction in known.into_iter().chain(possible.iter().copied().filter(|t| Some(*t) != known)) {
            match self.ask(port, transaction, BATTERY) {
                Answer::Value(value) => {
                    self.transactions.insert(product, transaction);
                    if value == 0 {
                        return None; // a receiver says this while its device sleeps
                    }
                    let percent = Some((u32::from(value) * 100 / 255) as u8);
                    let charging = matches!(self.ask(port, transaction, CHARGING), Answer::Value(1));
                    return Some(Level { percent, charging });
                }
                Answer::Refused => {}
                Answer::Nothing => refused = false, // asleep, or the wrong number
            }
        }
        if refused {
            self.without_battery.insert(product);
        }
        None
    }

    fn ask(&self, port: &dyn Port, transaction: u8, command: u8) -> Answer {
        let mut request = [0; REPORT];
        request[2] = transaction;
        request[6..9].copy_from_slice(&[2, CLASS, command]);
        request[89] = checksum(&request);
        for _ in 0..ATTEMPTS {
            if !port.set(&request) {
                return Answer::Nothing;
            }
            for _ in 0..LOOKS {
                std::thread::sleep(self.wait);
                let mut report = [0; REPORT];
                // Razer Synapse uses the same message, so this can be the answer to another question.
                let mine = port.get(&mut report)
                    && report[2] == transaction
                    && report[7..9] == request[7..9]
                    && report[89] == checksum(&report);
                match report[1] {
                    2 if mine => return Answer::Value(report[10]),
                    3 | 5 if mine => return Answer::Refused,
                    4 if mine => return Answer::Nothing,
                    _ => {} // not there yet
                }
            }
        }
        Answer::Nothing
    }
}

/// Razer numbers its mice from 0000 and its keyboards from 0200. Headsets speak another language.
fn kind(product: u16) -> Option<Kind> {
    match product >> 8 {
        0 => Some(Kind::Mouse),
        2 => Some(Kind::Keyboard),
        _ => None,
    }
}

fn checksum(report: &[u8; REPORT]) -> u8 {
    report[3..89].iter().fold(0, |sum, byte| sum ^ byte)
}
