use crate::hidpp::{self, Call, Register, Reply};
use crate::mice::{Moved, Source};
use crate::model::{DeviceId, DeviceStatus, Kind, Level};
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

pub const MAKER: u16 = 0x046D;

pub type OnReport = Box<dyn Fn(&[u8]) + Send>;

/// One open receiver or wired device.
pub trait Transport: Send {
    /// The USB product number, which tells the receivers of different mice apart.
    fn product(&self) -> u16;

    /// Sends a report and returns the first matching answer, or None on timeout or when unplugged.
    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>>;

    /// Passes on every report that comes in, asked for or not.
    fn listen(&self, on_report: OnReport);
}

type Open = Box<dyn FnMut() -> Vec<Box<dyn Transport>> + Send>;

/// Everyone who asks a receiver sees all answers, also late ones. So each question gets another mark, which its
/// answer repeats. These are not used by G HUB (D), LGSTray (A) and the devices themselves (F).
const MARKS: [u8; 5] = [0x8, 0x9, 0xB, 0xC, 0xE];

/// Another running copy or the probe most likely started with another mark.
fn next_mark() -> u8 {
    static NEXT: LazyLock<AtomicUsize> =
        LazyLock::new(|| AtomicUsize::new(RandomState::new().hash_one(0) as u16 as usize));
    MARKS[NEXT.fetch_add(1, Ordering::Relaxed) % MARKS.len()]
}

const ROOT: u8 = 0x00;
const DEVICE_NAME: u16 = 0x0005;
const BATTERY_STATUS: u16 = 0x1000;
const BATTERY_VOLTAGE: u16 = 0x1001;
const UNIFIED_BATTERY: u16 = 0x1004;

/// The battery registers of devices from before HID++ 2.0.
const REGISTERS: [u8; 2] = [0x0D, 0x07];
/// Where a receiver keeps the kind and name of its first device. Those of the others follow.
const RECEIVER: u8 = 0xFF;
const PAIRED_DEVICES: u8 = 0xB5;
const PAIRED_KIND: u8 = 0x20;
const PAIRED_NAME: u8 = 0x40;

/// FF is a device on its cable, the others are behind a receiver.
const DEVICES: [u8; 7] = [1, 2, 3, 4, 5, 6, 0xFF];

/// A device that has dozed off can take most of a second to answer, so each request is sent twice.
const ATTEMPTS: usize = 2;
const TIMEOUT: Duration = Duration::from_secs(1);
/// How often to look a feature up before giving up on getting the same answer twice.
const LOOKUPS: usize = 4;

struct Battery {
    transport: Box<dyn Transport>,
    device: u8,
    place: Place,
}

/// Where a device keeps its battery level.
#[derive(Clone, Copy)]
enum Place {
    Feature { id: u16, index: u8 },
    Register(u8),
}

/// Reads the battery over HID++ from the mouse that was used last. Until one is used, or when that one is
/// switched off, from the first receiver that has a mouse awake.
pub struct LogitechReader {
    kind: Kind,
    open: Open,
    on_change: Arc<dyn Fn() + Send + Sync>,
    battery: Option<Battery>,
    last_used: Option<u16>,
    /// The product that `name` belongs to.
    named: Option<u16>,
    /// Kept while the mouse is asleep, so the label does not change.
    name: Option<String>,
    name_is_current: bool,
}

impl LogitechReader {
    /// `on_change` is called, from another thread, when the device reports that its battery changed.
    pub fn new(
        kind: Kind,
        open: impl FnMut() -> Vec<Box<dyn Transport>> + Send + 'static,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            kind,
            open: Box::new(open),
            on_change: Arc::new(on_change),
            battery: None,
            last_used: None,
            named: None,
            name: None,
            name_is_current: false,
        }
    }

    fn find(&mut self) -> Option<Battery> {
        let mut transports = (self.open)();
        transports.sort_by_key(|transport| Some(transport.product()) != self.last_used); // that one first
        transports.into_iter().find_map(|transport| find_battery(transport, self.kind))
    }

    fn show(&mut self, battery: Battery) {
        let product = Some(battery.transport.product());
        if self.named != product {
            self.named = product;
            self.name = None;
        }
        self.name_is_current = false; // a receiver can have another mouse by now

        let (device, on_change) = (battery.device, self.on_change.clone());
        let (Place::Feature { index: number, .. } | Place::Register(number)) = battery.place;
        battery.transport.listen(Box::new(move |report| {
            if hidpp::is_battery_change(report, device, number) {
                on_change();
            }
        }));
        self.battery = Some(battery);
    }

    fn read_level(&self) -> Option<Level> {
        let battery = self.battery.as_ref()?;
        let link = self.link(battery);
        let reply = match battery.place {
            Place::Feature { id, index } => link.ask(index, (id == UNIFIED_BATTERY).into(), &[])?,
            Place::Register(number) => link.read_register(number)?,
        };
        let Reply::Ok(payload) = reply else { return None };
        Some(match battery.place {
            Place::Feature { id: UNIFIED_BATTERY, .. } => hidpp::unified_battery(&payload),
            Place::Feature { id: BATTERY_VOLTAGE, .. } => hidpp::battery_voltage(&payload),
            Place::Feature { .. } => hidpp::battery_status(&payload),
            Place::Register(number) => hidpp::battery_register(number, &payload),
        })
    }

    fn link<'a>(&self, battery: &'a Battery) -> Link<'a> {
        Link { transport: &*battery.transport, device: battery.device }
    }

    /// Leaves the name as it is after a timeout, to be asked for again at the next read.
    fn read_name(&mut self) -> Option<()> {
        let battery = self.battery.as_ref()?;
        let link = self.link(battery);
        let mut name = String::new();
        if let Place::Register(_) = battery.place {
            // The part number, the length and the letters.
            if let Reply::Ok(payload) = link.ask_receiver(PAIRED_NAME)? {
                name = hidpp::device_name(&payload[2..][..usize::from(payload[1]).min(14)]);
            }
        } else if let Some(index) = link.look_up(DEVICE_NAME)?
            && let Reply::Ok(payload) = link.ask(index, 1, &[0])?
        {
            name = hidpp::device_name(&payload);
        }
        self.name = Some(name).filter(|name| !name.is_empty());
        self.name_is_current = true;
        Some(())
    }
}

impl Source for LogitechReader {
    fn moved(&mut self, mouse: DeviceId) -> Moved {
        let DeviceId::Usb { maker: MAKER, product } = mouse else { return Moved::Unknown };
        if self.battery.as_ref().is_some_and(|battery| battery.transport.product() == product) {
            self.last_used = Some(product);
            return Moved::Same;
        }
        let mut transports = (self.open)();
        transports.retain(|transport| transport.product() == product);
        match transports.into_iter().find_map(|transport| find_battery(transport, self.kind)) {
            Some(battery) => {
                self.last_used = Some(product);
                self.show(battery);
                Moved::Changed
            }
            None => Moved::Unknown,
        }
    }

    fn read(&mut self) -> DeviceStatus {
        let mut level = self.read_level();
        if level.is_none() {
            // Not found yet, asleep, or moved between cable and receiver: look again right away.
            self.battery = None;
            if let Some(battery) = self.find() {
                self.show(battery);
            }
            level = self.read_level();
        }
        if level.is_none() {
            self.battery = None;
        } else if !self.name_is_current {
            self.read_name();
        }
        DeviceStatus { level: level.unwrap_or(Level::UNKNOWN), name: self.name.clone() }
    }
}

fn find_battery(transport: Box<dyn Transport>, kind: Kind) -> Option<Battery> {
    for device in DEVICES {
        let link = Link { transport: &*transport, device };
        if let Some(place) = link.find_place()
            && link.kind(place) == Some(kind)
        {
            return Some(Battery { transport, device, place });
        }
    }
    None
}

/// One device behind a receiver.
struct Link<'a> {
    transport: &'a dyn Transport,
    device: u8,
}

impl Link<'_> {
    fn find_place(&self) -> Option<Place> {
        for id in [UNIFIED_BATTERY, BATTERY_VOLTAGE, BATTERY_STATUS] {
            match self.ask_root(id)? {
                Reply::Ok(payload) if payload[0] != 0 => return Some(Place::Feature { id, index: payload[0] }),
                Reply::Ok(_) => {}
                Reply::Error(hidpp::NO_FEATURES) if self.device != RECEIVER => {
                    let has = |number: &u8| matches!(self.read_register(*number), Some(Reply::Ok(_)));
                    return REGISTERS.into_iter().find(has).map(Place::Register);
                }
                Reply::Error(_) => return None, // nothing there, or asleep
            }
        }
        None
    }

    /// Looks a feature up. The answer does not say which feature it is about, so the answer to a question of
    /// another program can look the same. Only one that comes twice is trusted.
    fn ask_root(&self, feature: u16) -> Option<Reply> {
        let mut last = None;
        for _ in 0..LOOKUPS {
            let answer = Some(self.ask(ROOT, 0, &feature.to_be_bytes())?);
            if answer == last || matches!(answer, Some(Reply::Error(_))) {
                return answer;
            }
            last = answer;
        }
        None
    }

    /// The index of a feature, `Some(None)` when the device does not have it, or None when there is no answer.
    fn look_up(&self, feature: u16) -> Option<Option<u8>> {
        match self.ask_root(feature)? {
            Reply::Ok(payload) => Some(Some(payload[0]).filter(|index| *index != 0)),
            Reply::Error(_) => Some(None),
        }
    }

    /// None for kinds that are not shown. A device that does not say what it is counts as a mouse.
    fn kind(&self, place: Place) -> Option<Kind> {
        if let Place::Register(_) = place {
            let Some(Reply::Ok(payload)) = self.ask_receiver(PAIRED_KIND) else { return Some(Kind::Mouse) };
            return match payload[7] & 0x0F {
                1 | 3 => Some(Kind::Keyboard),      // 3 is a number pad
                0 | 2 | 8 | 9 => Some(Kind::Mouse), // or unknown, a trackball or a touchpad
                _ => None,
            };
        }
        let Some(Some(index)) = self.look_up(DEVICE_NAME) else { return Some(Kind::Mouse) };
        let Some(Reply::Ok(payload)) = self.ask(index, 2, &[]) else { return Some(Kind::Mouse) };
        match payload[0] {
            0 | 2 => Some(Kind::Keyboard), // 2 is a number pad
            3..=5 => Some(Kind::Mouse),    // or a touchpad or trackball
            _ => None,
        }
    }

    fn read_register(&self, number: u8) -> Option<Reply> {
        self.send(Register { device: self.device, number, part: None })
    }

    /// Asks the receiver what it knows about this device.
    fn ask_receiver(&self, first_part: u8) -> Option<Reply> {
        let part = Some(first_part + self.device - 1);
        self.send(Register { device: RECEIVER, number: PAIRED_DEVICES, part })
    }

    fn send(&self, register: Register) -> Option<Reply> {
        let request = register.request();
        (0..ATTEMPTS)
            .find_map(|_| self.transport.request(&request, &|report| register.reply(report).is_some(), TIMEOUT))
            .and_then(|report| register.reply(&report))
    }

    fn ask(&self, feature: u8, function: u8, parameters: &[u8]) -> Option<Reply> {
        let call = Call { software: next_mark(), device: self.device, feature, function };
        let request = call.request(parameters);
        (0..ATTEMPTS)
            .find_map(|_| self.transport.request(&request, &|report| call.reply(report).is_some(), TIMEOUT))
            .and_then(|report| call.reply(&report))
    }
}
