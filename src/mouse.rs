use crate::hidpp::{self, Call, Reply};
use crate::model::{Level, MouseStatus};
use crate::updater::Mouse;
use std::sync::Arc;
use std::time::Duration;

pub type OnReport = Box<dyn Fn(&[u8]) + Send>;

/// One open receiver or wired device.
pub trait Transport: Send {
    /// Sends a report and returns the first matching answer, or None on timeout or when unplugged.
    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>>;

    /// Passes on every report that comes in, asked for or not.
    fn listen(&self, on_report: OnReport);
}

type Open = Box<dyn FnMut() -> Vec<Box<dyn Transport>> + Send>;

const ROOT: u8 = 0x00;
const DEVICE_NAME: u16 = 0x0005;
const BATTERY_VOLTAGE: u16 = 0x1001;
const UNIFIED_BATTERY: u16 = 0x1004;

/// FF is a mouse on its cable, the others are behind a receiver.
const DEVICES: [u8; 7] = [1, 2, 3, 4, 5, 6, 0xFF];

/// A mouse that has dozed off can take most of a second to answer, so each request is sent twice.
const ATTEMPTS: usize = 2;
const TIMEOUT: Duration = Duration::from_secs(1);

struct Battery {
    transport: Box<dyn Transport>,
    device: u8,
    feature: u16,
    index: u8,
}

/// Reads the battery over HID++ 2.0 from the first receiver that has a mouse awake.
pub struct MouseReader {
    open: Open,
    on_change: Arc<dyn Fn() + Send + Sync>,
    battery: Option<Battery>,
    /// Kept while the mouse is asleep, so the label does not change.
    name: Option<String>,
    name_is_current: bool,
}

impl MouseReader {
    /// `on_change` is called, from another thread, when the mouse reports that its battery changed.
    pub fn new(
        open: impl FnMut() -> Vec<Box<dyn Transport>> + Send + 'static,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self { open: Box::new(open), on_change: Arc::new(on_change), battery: None, name: None, name_is_current: false }
    }

    fn find(&mut self) {
        self.name_is_current = false; // it may be another mouse
        self.battery = (self.open)().into_iter().find_map(find_battery);
        if let Some(Battery { transport, device, index, .. }) = &self.battery {
            let (device, index, on_change) = (*device, *index, self.on_change.clone());
            transport.listen(Box::new(move |report| {
                if hidpp::is_battery_change(report, device, index) {
                    on_change();
                }
            }));
        }
    }

    fn read_level(&self) -> Option<Level> {
        let battery = self.battery.as_ref()?;
        let unified = battery.feature == UNIFIED_BATTERY;
        let call = Call { device: battery.device, feature: battery.index, function: unified.into() };
        match ask(&*battery.transport, call, &[])? {
            Reply::Ok(payload) if unified => Some(hidpp::unified_battery(&payload)),
            Reply::Ok(payload) => Some(hidpp::battery_voltage(&payload)),
            Reply::Error(_) => None,
        }
    }

    /// Leaves the name as it is after a timeout, to be asked for again at the next read.
    fn read_name(&mut self) -> Option<()> {
        let Battery { transport, device, .. } = self.battery.as_ref()?;
        let mut name = None;
        if let Some(index) = look_up(&**transport, *device, DEVICE_NAME)? {
            let call = Call { device: *device, feature: index, function: 1 };
            if let Reply::Ok(payload) = ask(&**transport, call, &[0])? {
                name = Some(hidpp::device_name(&payload)).filter(|n| !n.is_empty());
            }
        }
        self.name = name;
        self.name_is_current = true;
        Some(())
    }
}

impl Mouse for MouseReader {
    fn read(&mut self) -> MouseStatus {
        let mut level = self.read_level();
        if level.is_none() {
            // Not found yet, asleep, or moved between cable and receiver: look again right away.
            self.battery = None;
            self.find();
            level = self.read_level();
        }
        if level.is_none() {
            self.battery = None;
        } else if !self.name_is_current {
            self.read_name();
        }
        MouseStatus { level: level.unwrap_or(Level::UNKNOWN), name: self.name.clone() }
    }
}

fn find_battery(transport: Box<dyn Transport>) -> Option<Battery> {
    for device in DEVICES {
        for feature in [UNIFIED_BATTERY, BATTERY_VOLTAGE] {
            // Only a real "not supported" leads to the next feature. After a timeout, the late answer to
            // this lookup would be indistinguishable from the answer to the next one.
            match look_up(&*transport, device, feature) {
                Some(Some(index)) => return Some(Battery { transport, device, feature, index }),
                Some(None) => continue,
                None => break,
            }
        }
    }
    None
}

/// The index of a feature, `Some(None)` when the device does not have it, or None when there is no answer.
fn look_up(transport: &dyn Transport, device: u8, feature: u16) -> Option<Option<u8>> {
    let call = Call { device, feature: ROOT, function: 0 };
    match ask(transport, call, &feature.to_be_bytes())? {
        Reply::Ok(payload) => Some(Some(payload[0]).filter(|index| *index != 0)),
        Reply::Error(_) => Some(None),
    }
}

fn ask(transport: &dyn Transport, call: Call, parameters: &[u8]) -> Option<Reply> {
    let request = call.request(parameters);
    (0..ATTEMPTS)
        .find_map(|_| transport.request(&request, &|report| call.reply(report).is_some(), TIMEOUT))
        .and_then(|report| call.reply(&report))
}
