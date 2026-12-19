//! Watches the devices besides the mouse. They have a thread of their own, because a device that is dozing
//! can take seconds to answer and must not hold up the mouse.

use crate::model::DeviceStatus;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Reads the devices regularly and whenever `wake` gets a message. `on_change` only hears about changes.
pub fn watch(
    mut read: impl FnMut() -> Vec<DeviceStatus> + Send + 'static,
    every: Duration,
    wake: Receiver<()>,
    on_change: impl Fn(Vec<DeviceStatus>) + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut last = Vec::new();
        loop {
            let devices = read();
            if devices != last {
                on_change(devices.clone());
                last = devices;
            }
            if wake.recv_timeout(every) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while wake.try_recv().is_ok() {} // Windows reports one new device many times
        }
    });
}

/// None when the device is missing or asleep. A device that does not say its name gets `label`.
pub fn known(device: DeviceStatus, label: &str) -> Option<DeviceStatus> {
    device.level.percent?;
    Some(DeviceStatus { name: device.name.or_else(|| Some(label.into())), ..device })
}
