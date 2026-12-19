//! Prints the battery of every device except AirPods. Usage: battery-probe [number of reads]

use battery_hud::logitech::{Kind, LogitechReader};
use battery_hud::model::DeviceStatus;
use battery_hud::updater::Mouse;
use battery_hud::{bluetooth, display, hid};
use std::time::{Duration, Instant};

fn main() {
    let reads = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let count = hid::open_all().len();
    println!("Logitech receivers and wired devices found: {count}");

    let started = Instant::now();
    let seconds = move || started.elapsed().as_secs_f32();
    let mut readers: Vec<_> = (0..count)
        .flat_map(|index| [(index, Kind::Mouse), (index, Kind::Keyboard)])
        .map(|(index, kind)| {
            let open = move || hid::open_all().into_iter().nth(index).into_iter().collect();
            let tell = move || println!("{:>6.1} s  #{} {kind:?}: reports a change", seconds(), index + 1);
            (index, kind, LogitechReader::new(kind, open, tell))
        })
        .collect();

    for read in 0..reads {
        if read > 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        for (index, kind, reader) in &mut readers {
            let start = Instant::now();
            let status = reader.read();
            let took = start.elapsed().as_millis();
            println!("{:>6.1} s  #{} {kind:?}: {}  ({took} ms)", seconds(), *index + 1, describe(&status));
        }
        let headsets = bluetooth::headsets();
        if headsets.is_empty() {
            println!("{:>6.1} s  Bluetooth headsets: none that tell Windows their battery", seconds());
        }
        for headset in headsets {
            println!("{:>6.1} s  Bluetooth headset: {}", seconds(), describe(&headset));
        }
    }
}

fn describe(device: &DeviceStatus) -> String {
    match device.level.percent {
        None => "none, or switched off".into(),
        Some(_) => {
            format!("{}  shown as \"{}\"", device.name.as_deref().unwrap_or("(no name)"), display::entry(device))
        }
    }
}
