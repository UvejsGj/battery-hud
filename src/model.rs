use std::time::Instant;

/// A battery reading. `percent` is None when the level is unknown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub percent: Option<u8>,
    pub charging: bool,
}

impl Level {
    pub const UNKNOWN: Level = Level { percent: None, charging: false };

    /// Whether the battery is at `limit` or below and nobody charges it. A limit of 0 means never.
    pub fn is_low(self, limit: u8) -> bool {
        limit > 0 && !self.charging && self.percent.is_some_and(|percent| percent <= limit)
    }
}

/// In the order in which they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headset,
    Controller,
    Earbuds,
}

impl Kind {
    /// Stands for a device that does not say its name.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Mouse => "MOUSE",
            Kind::Keyboard => "KEYBOARD",
            Kind::Headset => "HEADSET",
            Kind::Controller => "CONTROLLER",
            Kind::Earbuds => "EARBUDS",
        }
    }
}

/// Tells connected devices apart. Two USB devices of the same model have the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceId {
    /// On a cable or behind a receiver. The product is the receiver's.
    Usb { maker: u16, product: u16 },
    /// The address of the device.
    Bluetooth(u64),
}

/// A connected device with a battery.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: DeviceId,
    pub kind: Kind,
    pub status: DeviceStatus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceStatus {
    pub level: Level,
    /// What the device calls itself, or None when it does not say.
    pub name: Option<String>,
}

/// A device besides the mouse, which is read apart from the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Other {
    pub kind: Kind,
    pub status: DeviceStatus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PodsStatus {
    pub left: Level,
    pub right: Level,
    pub case: Level,
    pub at: Instant,
}
