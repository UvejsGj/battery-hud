//! Everything on this PC whose battery can be read.

use crate::logitech::LogitechReader;
use crate::mice::{Listed, Mice, Source};
use crate::model::{DeviceId, Kind, Other};
use crate::{bluetooth, hid, others, razer, sony, steelseries};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The mice. `on_change` is called, from another thread, when one reports that its battery changed.
pub fn mice(on_change: impl Fn() + Send + Sync + 'static) -> Mice {
    let made_by = |maker| move |id| matches!(id, DeviceId::Usb { maker: m, .. } if m == maker);
    let mut razer = razer::Reader::connected(Kind::Mouse);
    let over_bluetooth = || bluetooth::connected().into_iter().filter(|d| d.kind == Kind::Mouse).collect();
    Mice::new(vec![
        Box::new(LogitechReader::new(Kind::Mouse, hid::open_all, on_change)),
        Box::new(Listed::new(made_by(steelseries::MAKER), || steelseries::mice(&steelseries::open))),
        Box::new(Listed::new(made_by(razer::MAKER), move || razer.find())),
        Box::new(Listed::new(|id| matches!(id, DeviceId::Bluetooth(_)), over_bluetooth)),
    ])
}

/// Reads the keyboards, headsets and controllers that are awake, in this order.
/// `ask_controllers` is whether to ask PS4 controllers for their battery over Bluetooth. It can change at any time.
pub fn others(
    on_change: impl Fn() + Send + Sync + 'static,
    ask_controllers: Arc<AtomicBool>,
) -> impl FnMut() -> Vec<Other> + Send {
    let mut logitech = LogitechReader::new(Kind::Keyboard, hid::open_all, on_change);
    let mut razer = razer::Reader::connected(Kind::Keyboard);
    move || {
        let mut found = razer.find();
        found.extend(steelseries::headsets(&steelseries::open));
        found.extend(sony::find(&sony::open, ask_controllers.load(Relaxed)));
        found.extend(bluetooth::connected().into_iter().filter(|device| device.kind != Kind::Mouse));
        found.sort_by_key(|device| device.kind);

        let logitech = others::known(Kind::Keyboard, logitech.read());
        logitech.into_iter().chain(found.into_iter().filter_map(|d| others::known(d.kind, d.status))).collect()
    }
}
