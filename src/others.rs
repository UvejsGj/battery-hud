//! Watches the devices besides the mouse. They have a thread of their own, because a device that is dozing
//! can take seconds to answer and must not hold up the mouse.

use crate::model::{DeviceStatus, Kind, Other};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Reads the devices regularly and whenever `wake` gets a message. `on_change` only hears about changes.
pub fn watch(
    mut read: impl FnMut() -> Vec<Other> + Send + 'static,
    every: Duration,
    wake: Receiver<()>,
    on_change: impl Fn(Vec<Other>) + Send + 'static,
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

/// None when the device is missing or asleep.
pub fn known(kind: Kind, status: DeviceStatus) -> Option<Other> {
    status.level.percent.map(|_| Other { kind, status })
}
