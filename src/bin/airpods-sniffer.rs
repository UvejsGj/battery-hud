//! Prints every AirPods signal. Usage: airpods-sniffer [seconds]; without seconds, until Ctrl+C

use battery_hud::{airpods, ble::Listener, display};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let listener = Listener::start(Arc::new(|rssi, data| {
        let Some(model) = airpods::model_id(data) else { return };
        let now = Instant::now();
        let bytes: String = data.iter().map(|b| format!("{b:02X}")).collect();
        let levels = airpods::parse(data, now).as_ref().map_or("no levels".into(), |p| display::pods_entry(p).to_string());
        println!("{rssi} dBm | model 0x{model:04X} ({model}) | {bytes} | {levels}");
    }));
    let Ok(_listener) = listener else {
        println!("Cannot listen. Is Bluetooth switched on?");
        return;
    };

    println!("Listening. Open the AirPods case near this PC.");
    match std::env::args().nth(1).and_then(|seconds| seconds.parse().ok()) {
        Some(seconds) => std::thread::sleep(Duration::from_secs(seconds)),
        None => loop {
            std::thread::park();
        },
    }
}
