//! Reads the battery of SteelSeries wireless mice and headsets.
//!
//! The messages were worked out by the rivalcfg (mice) and HeadsetControl (headsets) projects, with additions
//! from BatteryHub by krisgfx9.

use crate::hid;
use crate::logitech::Transport;
use crate::model::{DeviceId, DeviceStatus, Found, Kind, Level};
use std::time::Duration;

pub const MAKER: u16 = 0x1038;

/// GG asks the same devices, and then a request can get lost. So it is repeated for up to a second.
const ATTEMPTS: usize = 5;
const TIMEOUT: Duration = Duration::from_millis(200);

/// Opens the connected ones of these products. The second number is the USB interface to talk to.
type Open<'a> = &'a dyn Fn(&[(u16, u8)]) -> Vec<Box<dyn Transport>>;

/// Understands a report, without the report number if that is 0. None when it is not the answer, and an
/// unknown level when the device is switched off.
type Parse = fn(&[u8]) -> Option<Level>;

struct Model {
    products: &'static [u16],
    name: &'static str,
    interface: u8,
    request: &'static [u8],
    parse: Parse,
}

const fn model(
    products: &'static [u16],
    name: &'static str,
    interface: u8,
    request: &'static [u8],
    parse: Parse,
) -> Model {
    Model { products, name, interface, request, parse }
}

/// Through the receiver, most mice expect 40 (hexadecimal) more than on their cable.
const CABLE: &[u8] = &[0, 0x92];
const RECEIVER: &[u8] = &[0, 0xD2];
const RIVAL: &[u8] = &[0, 0xAA, 0x01];
const STATUS: &[u8] = &[0, 0xB0];

const MICE: [Model; 15] = [
    model(&[0x1838, 0x1878], "AEROX 3", 3, RECEIVER, steps_of_five),
    model(&[0x183A, 0x187A], "AEROX 3", 3, CABLE, steps_of_five),
    model(&[0x1890], "AEROX 3", 3, RECEIVER, percentage),
    model(&[0x1892], "AEROX 3", 3, CABLE, percentage),
    model(&[0x1852, 0x185C, 0x1860], "AEROX 5", 3, RECEIVER, steps_of_five),
    model(&[0x1854, 0x185E, 0x1862], "AEROX 5", 3, CABLE, steps_of_five),
    model(&[0x1858, 0x1874], "AEROX 9", 3, RECEIVER, steps_of_five),
    model(&[0x185A, 0x1876], "AEROX 9", 3, CABLE, steps_of_five),
    model(&[0x1840], "PRIME", 3, RECEIVER, steps_of_five),
    model(&[0x1842], "PRIME", 3, CABLE, steps_of_five),
    model(&[0x1848], "PRIME MINI", 3, RECEIVER, steps_of_five),
    model(&[0x184A], "PRIME MINI", 3, CABLE, steps_of_five),
    model(&[0x1830, 0x1872], "RIVAL 3", 3, RIVAL, rival),
    model(&[0x1726, 0x172B], "RIVAL 650", 0, RIVAL, rival),
    model(&[0x1880], "RIVAL PRO", 2, CABLE, rival_pro),
];

const HEADSETS: [Model; 15] = [
    model(&[0x12B3, 0x12B6], "ARCTIS 1", 3, &[0x06, 0x12], arctis_1),
    model(&[0x12D7], "ARCTIS 7X", 3, &[0x06, 0x12], arctis_1),
    model(&[0x12D5], "ARCTIS 7P", 3, &[0x06, 0x12], arctis_1),
    model(&[0x1260, 0x12AD], "ARCTIS 7", 5, &[0x06, 0x18], arctis_7),
    model(&[0x1252, 0x1280], "ARCTIS PRO", 5, &[0x06, 0x18], arctis_7),
    model(&[0x12C2, 0x12C4], "ARCTIS 9", 0, &[0, 0x20], arctis_9),
    model(&[0x220E, 0x2212, 0x2216, 0x2236], "ARCTIS 7+", 3, STATUS, arctis_7_plus),
    model(&[0x2269], "NOVA 3P", 3, STATUS, nova_5),
    model(&[0x226D], "NOVA 3X", 3, STATUS, nova_5),
    model(&[0x2232, 0x2253], "NOVA 5", 3, STATUS, nova_5),
    model(&[0x2202, 0x2206, 0x220A, 0x223A, 0x227A, 0x22A4], "NOVA 7", 3, STATUS, nova_7),
    model(
        &[0x227E, 0x2258, 0x229E, 0x22AD, 0x22A9, 0x22A5, 0x22A1, 0x22A7, 0x2298],
        "NOVA 7",
        3,
        STATUS,
        nova_7_gen_2,
    ),
    model(&[0x12E0, 0x12E5, 0x225D], "NOVA PRO", 4, &[0x06, 0xB0], nova_pro),
    model(&[0x2290], "NOVA PRO", 3, &[0x01, 0xB0], nova_pro_omni),
    model(&[0x230A, 0x2317], "GAMEBUDS", 3, STATUS, gamebuds),
];

pub fn mice(open: Open) -> Vec<Found> {
    find(&MICE, Kind::Mouse, open)
}

pub fn headsets(open: Open) -> Vec<Found> {
    find(&HEADSETS, Kind::Headset, open)
}

/// For the real devices on this PC.
pub fn open(wanted: &[(u16, u8)]) -> Vec<Box<dyn Transport>> {
    hid::open_interfaces(MAKER, wanted)
}

fn find(models: &[Model], kind: Kind, open: Open) -> Vec<Found> {
    let wanted: Vec<_> = models.iter().flat_map(|m| m.products.iter().map(|p| (*p, m.interface))).collect();
    let mut found: Vec<Found> = Vec::new();
    for device in open(&wanted) {
        let product = device.product();
        let id = DeviceId::Usb { maker: MAKER, product };
        if found.iter().any(|device| device.id == id) {
            continue; // Windows can split one device into several files
        }
        if let Some(model) = models.iter().find(|model| model.products.contains(&product))
            && let Some(level) = ask(&*device, model).filter(|level| level.percent.is_some())
        {
            let status = DeviceStatus { level, name: Some(model.name.into()) };
            found.push(Found { id, kind, status });
        }
    }
    found
}

fn ask(device: &dyn Transport, model: &Model) -> Option<Level> {
    let parse = |report: &[u8]| (model.parse)(report.strip_prefix(&[0]).unwrap_or(report));
    let report =
        (0..ATTEMPTS).find_map(|_| device.request(model.request, &|r| parse(r).is_some(), TIMEOUT))?;
    parse(&report)
}

fn level(percent: u8, charging: bool) -> Option<Level> {
    Some(Level { percent: Some(percent.min(100)), charging })
}

const OFF: Option<Level> = Some(Level::UNKNOWN);

/// Where `value` is between `empty` and `full`.
fn part(value: u8, empty: u8, full: u8) -> u8 {
    let range = u32::from(full - empty);
    (u32::from(value.clamp(empty, full) - empty) * 100 / range) as u8
}

/// Most mice: 1 is empty and 21 is full, plus 80 (hexadecimal) while charging.
fn steps_of_five(report: &[u8]) -> Option<Level> {
    match *report {
        [0x92 | 0xD2, value, ..] if (1..=21).contains(&(value & 0x7F)) => {
            level(((value & 0x7F) - 1) * 5, value & 0x80 != 0)
        }
        _ => no_mouse(report),
    }
}

/// Aerox 3 Wireless Gen 2.
fn percentage(report: &[u8]) -> Option<Level> {
    match *report {
        [0x92 | 0xD2, state, percent, ..] => level(percent, state == 1),
        _ => no_mouse(report),
    }
}

/// What a receiver says when its mouse is switched off.
fn no_mouse(report: &[u8]) -> Option<Level> {
    if report.starts_with(&[0x40, 0xFF]) { OFF } else { None }
}

fn rival(report: &[u8]) -> Option<Level> {
    match *report {
        [percent @ 0..=100, _, charging @ 0..=1, ..] => level(percent, charging == 1),
        _ => None,
    }
}

fn rival_pro(report: &[u8]) -> Option<Level> {
    match *report {
        [0x92, 0, percent, ..] => level(percent, false),
        _ => None,
    }
}

fn arctis_1(report: &[u8]) -> Option<Level> {
    match *report {
        [0x06, 0x12, 1, ..] => OFF,
        [0x06, 0x12, _, percent, ..] => level(percent, false),
        _ => None,
    }
}

fn arctis_7(report: &[u8]) -> Option<Level> {
    match *report {
        [0x06, 0x18, 0, ..] => OFF,
        [0x06, 0x18, percent, ..] => level(percent, false),
        _ => None,
    }
}

fn arctis_9(report: &[u8]) -> Option<Level> {
    match *report {
        [_, _, _, value @ 0x60..=0xA0, state, ..] => level(part(value, 0x64, 0x9A), state == 1),
        _ => None,
    }
}

fn arctis_7_plus(report: &[u8]) -> Option<Level> {
    match *report {
        [0xB0, 1, ..] => OFF,
        [0xB0, _, value, state, ..] => level(part(value, 0, 4), state == 1),
        _ => None,
    }
}

fn nova_5(report: &[u8]) -> Option<Level> {
    match *report {
        [0xB0, 2, ..] => OFF,
        [0xB0, _, _, percent, state, ..] => level(percent, state == 1),
        _ => None,
    }
}

fn nova_7(report: &[u8]) -> Option<Level> {
    match *report {
        [0xB0, _, _, 0, ..] => OFF,
        [0xB0, _, value, state, ..] => level(part(value, 0, 4), state < 3),
        _ => None,
    }
}

fn nova_7_gen_2(report: &[u8]) -> Option<Level> {
    match *report {
        [0xB0, _, _, 0, ..] => OFF,
        [0xB0, _, percent, state, ..] => level(percent, state < 3),
        _ => None,
    }
}

fn nova_pro(report: &[u8]) -> Option<Level> {
    let report = report.strip_prefix(&[0x06, 0xB0])?;
    base_station(report, part(*report.get(4)?, 0, 8))
}

fn nova_pro_omni(report: &[u8]) -> Option<Level> {
    let report = report.strip_prefix(&[0x01, 0xB0])?;
    base_station(report, *report.get(4)?)
}

fn base_station(report: &[u8], percent: u8) -> Option<Level> {
    match *report.get(13)? {
        1 => OFF,
        state => level(percent, state == 2),
    }
}

/// The lower level of the two, without those in the case.
fn gamebuds(report: &[u8]) -> Option<Level> {
    let &[0xB0, _, _, left_state, right_state, left, right, ..] = report else { return None };
    let in_use = [(left_state, left), (right_state, right)].into_iter().filter(|(state, _)| *state == 3);
    match in_use.map(|(_, percent)| percent).min() {
        Some(percent) => level(percent, false),
        None => OFF,
    }
}
