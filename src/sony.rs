//! The battery of PS4 controllers. They send it along with their sticks and buttons, so listening is enough.
//!
//! Over Bluetooth they leave it out until a program asks for the long reports, as Steam does. This app only asks if the
//! user wants that, because some games cannot read the long ones, and only switching the controller off ends them.

use crate::hid;
use crate::model::{DeviceId, DeviceStatus, Found, Kind, Level};
use std::time::Duration;

pub const MAKER: u16 = 0x054C;
/// Sony's USB adapter for both models. It is also there when its controller is off.
const ADAPTER: u16 = 0x0BA0;
/// The adapter and both models.
const PRODUCTS: [u16; 3] = [ADAPTER, 0x05C4, 0x09CC];
const NAME: &str = "DUALSHOCK 4";

/// One that is awake sends hundreds of reports in a second.
const TIMEOUT: Duration = Duration::from_millis(250);
/// The time to switch to the long reports.
const SWITCH: Duration = Duration::from_secs(1);
/// For almost half a second after it is plugged in, it says that there is no cable, and often a lower level.
const SETTLED: Duration = Duration::from_secs(1);

/// The report with the battery and where it is in there, on a cable and over Bluetooth.
const CABLE: (u8, usize) = (0x01, 30);
const BLUETOOTH: (u8, usize) = (0x11, 32);

/// A connected controller.
pub trait Controller {
    fn product(&self) -> u16;
    fn bluetooth(&self) -> bool;
    /// Waits for a report without asking for anything.
    fn hear(&self, is_wanted: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>>;
    /// Its Bluetooth address, which it also knows on a cable.
    fn address(&self) -> Option<u64>;
    /// How long ago it was plugged in or connected, as far as Windows knows it.
    fn connected_for(&self) -> Option<Duration>;
    /// Over Bluetooth it then sends the reports with the battery, until it is switched off.
    fn ask_for_long_reports(&self);
}

/// For the real ones on this PC.
pub fn open() -> Vec<Box<dyn Controller>> {
    hid::controllers(MAKER, &PRODUCTS)
}

/// `ask` is whether to ask for the long reports over Bluetooth.
pub fn find(open: &dyn Fn() -> Vec<Box<dyn Controller>>, ask: bool) -> Vec<Found> {
    let mut controllers = open();
    controllers.sort_by_key(|controller| controller.bluetooth());
    // One that was paired before can be on its cable and on Bluetooth at the same time.
    let mixed = controllers.iter().any(|c| c.bluetooth()) && controllers.iter().any(|c| !c.bluetooth());
    let mut on_cable = Vec::new();
    let mut found = Vec::new();
    for controller in controllers {
        if mixed && let Some(address) = controller.address() {
            if !controller.bluetooth() {
                on_cable.push(address);
            } else if on_cable.contains(&address) {
                continue;
            }
        }
        if let Some(level) = level(&*controller, ask) {
            let id = DeviceId::Usb { maker: MAKER, product: controller.product() };
            let status = DeviceStatus { level, name: Some(NAME.into()) };
            found.push(Found { id, kind: Kind::Controller, status });
        }
    }
    found
}

fn level(controller: &dyn Controller, ask: bool) -> Option<Level> {
    if let Some(wait) = controller.connected_for().and_then(|time| SETTLED.checked_sub(time)) {
        std::thread::sleep(wait);
    }
    let (id, at) = if controller.bluetooth() { BLUETOOTH } else { CABLE };
    let is_wanted = |report: &[u8]| report.first() == Some(&id) && report.len() > at + 1;
    let report = controller.hear(&is_wanted, TIMEOUT).or_else(|| {
        let can_switch = ask && controller.bluetooth();
        can_switch.then(|| controller.ask_for_long_reports())?;
        controller.hear(&is_wanted, SWITCH)
    })?;
    let (battery, state) = (report[at], report[at + 1]);
    if controller.product() == ADAPTER && state & 0x04 != 0 {
        return None; // the controller is off
    }

    let on_cable = battery & 0x10 != 0;
    let percent = match battery & 0x0F {
        // 6 is anything from 60 to 69 %. The PS4 also counts it as the middle.
        tens @ 0..=9 => tens * 10 + 5,
        12.. if on_cable => return None, // it cannot charge, and does not say how full it is
        _ => 100,
    };
    let full = battery & 0x0F == 11;
    Some(Level { percent: Some(percent), charging: on_cable && !full })
}
