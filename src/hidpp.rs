//! Builds and parses Logitech HID++ messages, mostly of version 2.0.

use crate::model::Level;

pub const LONG_REPORT: usize = 20;
pub const SHORT_REPORT: usize = 7;

/// A function of a feature on one device behind a receiver.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    /// Marks our requests (1 to 15), so that replies to other programs such as G HUB can be told apart.
    pub software: u8,
    pub device: u8,
    pub feature: u8,
    pub function: u8,
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Ok([u8; 16]),
    Error(u8),
}

impl Call {
    fn function_byte(self) -> u8 {
        self.function << 4 | self.software
    }

    pub fn request(self, parameters: &[u8]) -> [u8; LONG_REPORT] {
        let mut report = [0; LONG_REPORT];
        report[..4].copy_from_slice(&[0x11, self.device, self.feature, self.function_byte()]);
        report[4..4 + parameters.len()].copy_from_slice(parameters);
        report
    }

    /// Returns None when the report does not answer this call.
    pub fn reply(self, report: &[u8]) -> Option<Reply> {
        let &[_, device, kind, a, b, code, ..] = report else { return None };
        if device != self.device {
            return None;
        }

        // Errors from the mouse (FF) and from the receiver (8F) echo the feature and function they are about.
        if kind == 0xFF || kind == 0x8F {
            return (a == self.feature && b == self.function_byte()).then_some(Reply::Error(code));
        }

        (kind == self.feature && a == self.function_byte()).then(|| Reply::Ok(payload(report)))
    }
}

/// The error of a device from before HID++ 2.0 when it is asked about a feature.
pub const NO_FEATURES: u8 = 1;

/// A numbered value of HID++ 1.0, in older devices and in receivers.
#[derive(Clone, Copy, Debug)]
pub struct Register {
    pub device: u8,
    pub number: u8,
    /// Receivers keep what they know about each device in one long register. This selects the part to read.
    pub part: Option<u8>,
}

impl Register {
    fn command(self) -> u8 {
        if self.part.is_some() { 0x83 } else { 0x81 }
    }

    pub fn request(self) -> [u8; SHORT_REPORT] {
        [0x10, self.device, self.command(), self.number, self.part.unwrap_or(0), 0, 0]
    }

    /// Returns None when the report does not answer this request.
    pub fn reply(self, report: &[u8]) -> Option<Reply> {
        let &[_, device, kind, a, b, code, ..] = report else { return None };
        if device != self.device {
            return None;
        }
        if kind == 0x8F {
            return (a == self.command() && b == self.number).then_some(Reply::Error(code));
        }
        let mine = kind == self.command() && a == self.number && self.part.is_none_or(|part| part == b);
        mine.then(|| Reply::Ok(payload(report)))
    }
}

/// What follows after the first four bytes.
fn payload(report: &[u8]) -> [u8; 16] {
    let mut payload = [0; 16];
    for (to, from) in payload.iter_mut().zip(&report[4..]) {
        *to = *from;
    }
    payload
}

/// True for a report nobody asked for that says the battery changed, or that the mouse came or went.
pub fn is_battery_change(report: &[u8], device: u8, battery_feature: u8) -> bool {
    match *report {
        [0x10, from, 0x41, ..] => from == device,
        [_, from, feature, function, ..] => {
            from == device && feature == battery_feature && function & 0x0F == 0
        }
        _ => false,
    }
}

/// Feature 0x1004, function 1. Some mice only give a rough level instead of a percentage.
pub fn unified_battery(payload: &[u8]) -> Level {
    let percent = match (payload[0], payload[1]) {
        (0, 8) => Some(100),
        (0, 4) => Some(60),
        (0, 2) => Some(20),
        (0, 1) => Some(5),
        (0, _) => None,
        (percent, _) => Some(percent),
    };
    Level { percent, charging: matches!(payload[2], 1 | 2 | 4) }
}

/// Feature 0x1000, function 0. Many devices do not know their level while they charge.
pub fn battery_status(payload: &[u8]) -> Level {
    Level { percent: Some(payload[0]).filter(|p| *p != 0), charging: matches!(payload[2], 1 | 2 | 4) }
}

/// Register 0D has a percentage, 07 only a rough level.
pub fn battery_register(number: u8, value: &[u8]) -> Level {
    if number == 0x0D {
        return Level { percent: Some(value[0]), charging: value[2] & 0xF0 == 0x50 };
    }
    let percent = match value[0] {
        7 => Some(100),
        5 => Some(60),
        3 => Some(20),
        1 => Some(5),
        _ => None,
    };
    Level { percent, charging: value[1] & 0x21 == 0x21 }
}

/// Feature 0x1001, function 0.
pub fn battery_voltage(payload: &[u8]) -> Level {
    let millivolts = u16::from_be_bytes([payload[0], payload[1]]);
    Level { percent: Some(voltage_to_percent(millivolts)), charging: payload[2] & 0x80 != 0 }
}

pub fn voltage_to_percent(millivolts: u16) -> u8 {
    // Typical discharge curve of the single Li-Po cell.
    const CURVE: [(u16, u8); 11] = [
        (3500, 0), (3671, 10), (3717, 20), (3751, 30), (3778, 40), (3811, 50),
        (3859, 60), (3922, 70), (3989, 80), (4067, 90), (4186, 100),
    ];
    if millivolts <= CURVE[0].0 {
        return 0;
    }
    for [(low, percent), (high, _)] in CURVE.array_windows() {
        if millivolts < *high {
            let part = f32::from(millivolts - low) / f32::from(high - low);
            return percent + (part * 10.0).round() as u8;
        }
    }
    100
}

/// Feature 0x0005, function 1. One reply holds up to 16 characters, padded with zeros.
pub fn device_name(payload: &[u8]) -> String {
    let text: String = payload.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect::<String>().trim().into()
}
