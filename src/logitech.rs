use crate::hidpp::{self, Call, Reply};
use crate::model::{Level, DeviceStatus};
use crate::updater::Mouse;
use std::sync::Arc;
use std::time::Duration;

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

/// The kind of device a reader looks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Mouse,
    Keyboard,
}

impl Kind {
    /// Two readers can ask at the same time and both see all replies, so each marks its own requests.
    fn software_id(self) -> u8 {
        match self {
            Kind::Mouse => 0x0B,
            Kind::Keyboard => 0x0C,
        }
    }
}

const ROOT: u8 = 0x00;
const DEVICE_NAME: u16 = 0x0005;
const BATTERY_VOLTAGE: u16 = 0x1001;
const UNIFIED_BATTERY: u16 = 0x1004;

/// FF is a device on its cable, the others are behind a receiver.
const DEVICES: [u8; 7] = [1, 2, 3, 4, 5, 6, 0xFF];

/// A device that has dozed off can take most of a second to answer, so each request is sent twice.
const ATTEMPTS: usize = 2;
const TIMEOUT: Duration = Duration::from_secs(1);

struct Battery {
    transport: Box<dyn Transport>,
    device: u8,
    feature: u16,
    index: u8,
}

/// Reads the battery over HID++ 2.0 from the mouse that was used last. Until one is used, or when that one is
/// switched off, from the first receiver that has a mouse awake.
pub struct LogitechReader {
    kind: Kind,
    open: Open,
    on_change: Arc<dyn Fn() + Send + Sync>,
    battery: Option<Battery>,
    last_used: Option<u16>,
    /// A mouse that moves but has no battery to ask for, remembered until the next read.
    no_battery: Option<u16>,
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
            no_battery: None,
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

        let (device, index, on_change) = (battery.device, battery.index, self.on_change.clone());
        battery.transport.listen(Box::new(move |report| {
            if hidpp::is_battery_change(report, device, index) {
                on_change();
            }
        }));
        self.battery = Some(battery);
    }

    fn read_level(&self) -> Option<Level> {
        let battery = self.battery.as_ref()?;
        let unified = battery.feature == UNIFIED_BATTERY;
        match self.link(battery).ask(battery.index, unified.into(), &[])? {
            Reply::Ok(payload) if unified => Some(hidpp::unified_battery(&payload)),
            Reply::Ok(payload) => Some(hidpp::battery_voltage(&payload)),
            Reply::Error(_) => None,
        }
    }

    fn link<'a>(&self, battery: &'a Battery) -> Link<'a> {
        Link { transport: &*battery.transport, software: self.kind.software_id(), device: battery.device }
    }

    /// Leaves the name as it is after a timeout, to be asked for again at the next read.
    fn read_name(&mut self) -> Option<()> {
        let link = self.link(self.battery.as_ref()?);
        let mut name = None;
        if let Some(index) = link.look_up(DEVICE_NAME)?
            && let Reply::Ok(payload) = link.ask(index, 1, &[0])?
        {
            name = Some(hidpp::device_name(&payload)).filter(|n| !n.is_empty());
        }
        self.name = name;
        self.name_is_current = true;
        Some(())
    }
}

impl Mouse for LogitechReader {
    fn moved(&mut self, product: u16) -> bool {
        let shown = self.battery.as_ref().is_some_and(|battery| battery.transport.product() == product);
        if shown {
            self.last_used = Some(product);
        }
        if shown || self.no_battery == Some(product) {
            return false;
        }
        let mut transports = (self.open)();
        transports.retain(|transport| transport.product() == product);
        match transports.into_iter().find_map(|transport| find_battery(transport, self.kind)) {
            Some(battery) => {
                self.last_used = Some(product);
                self.show(battery);
                true
            }
            None => {
                self.no_battery = Some(product);
                false
            }
        }
    }

    fn read(&mut self) -> DeviceStatus {
        self.no_battery = None;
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
        let link = Link { transport: &*transport, software: kind.software_id(), device };
        for feature in [UNIFIED_BATTERY, BATTERY_VOLTAGE] {
            // Only a real "not supported" leads to the next feature. After a timeout, the late answer to
            // this lookup would be indistinguishable from the answer to the next one.
            match link.look_up(feature) {
                Some(Some(index)) if link.kind() == Some(kind) => {
                    return Some(Battery { transport, device, feature, index });
                }
                Some(None) => continue,
                _ => break,
            }
        }
    }
    None
}

/// One device behind a receiver, as asked by one reader.
struct Link<'a> {
    transport: &'a dyn Transport,
    software: u8,
    device: u8,
}

impl Link<'_> {
    /// The index of a feature, `Some(None)` when the device does not have it, or None when there is no answer.
    fn look_up(&self, feature: u16) -> Option<Option<u8>> {
        match self.ask(ROOT, 0, &feature.to_be_bytes())? {
            Reply::Ok(payload) => Some(Some(payload[0]).filter(|index| *index != 0)),
            Reply::Error(_) => Some(None),
        }
    }

    /// None for kinds that are not shown. A device that does not say what it is counts as a mouse.
    fn kind(&self) -> Option<Kind> {
        let Some(Some(index)) = self.look_up(DEVICE_NAME) else { return Some(Kind::Mouse) };
        let Some(Reply::Ok(payload)) = self.ask(index, 2, &[]) else { return Some(Kind::Mouse) };
        match payload[0] {
            0 | 2 => Some(Kind::Keyboard), // 2 is a number pad
            3..=5 => Some(Kind::Mouse),    // or a touchpad or trackball
            _ => None,
        }
    }

    fn ask(&self, feature: u8, function: u8, parameters: &[u8]) -> Option<Reply> {
        let call = Call { software: self.software, device: self.device, feature, function };
        let request = call.request(parameters);
        (0..ATTEMPTS)
            .find_map(|_| self.transport.request(&request, &|report| call.reply(report).is_some(), TIMEOUT))
            .and_then(|report| call.reply(&report))
    }
}
