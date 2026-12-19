//! Decodes Apple's "proximity pairing" Bluetooth signal. The layout comes from the OpenPods and
//! AirPodsDesktop projects. The app only listens and never connects to the AirPods.

use crate::ble;
use crate::model::{Level, PodsStatus};
use crate::settings::AirPodsSettings;
use std::sync::Arc;
use std::time::Instant;

const PROXIMITY: u8 = 0x07;

/// Calls `on_pods`, from other threads, for every signal of the user's AirPods.
pub fn watch(settings: AirPodsSettings, on_pods: impl Fn(PodsStatus) + Send + Sync + 'static) {
    std::thread::spawn(move || {
        ble::keep_listening(Arc::new(move |rssi, data| {
            if accepts(rssi, model_id(data), &settings)
                && let Some(pods) = parse(data, Instant::now())
            {
                on_pods(pods);
            }
        }))
    });
}

/// `data` is what follows Apple's company number.
pub fn parse(data: &[u8], at: Instant) -> Option<PodsStatus> {
    let &[PROXIMITY, _, _, _, _, status, pods, case, _, ..] = data else { return None };

    // The pod that is sending comes first; this bit says which one that is.
    let flip = (status >> 4) & 0x02 == 0;
    let (left, right) = if flip { (pods >> 4, pods & 0x0F) } else { (pods & 0x0F, pods >> 4) };
    let (left_bit, right_bit) = if flip { (0x02, 0x01) } else { (0x01, 0x02) };
    let level = |tenths: u8, bit: u8| Level {
        percent: (tenths <= 10).then_some(tenths * 10),
        charging: (case >> 4) & bit != 0,
    };

    Some(PodsStatus {
        left: level(left, left_bit),
        right: level(right, right_bit),
        case: level(case & 0x0F, 0x04),
        at,
    })
}

pub fn model_id(data: &[u8]) -> Option<u16> {
    match *data {
        [PROXIMITY, _, _, high, low, ..] => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}

pub fn accepts(rssi: i16, model: Option<u16>, settings: &AirPodsSettings) -> bool {
    rssi >= settings.min_rssi && (settings.model_id.is_none() || settings.model_id == model)
}
