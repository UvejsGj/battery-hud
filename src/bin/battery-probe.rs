//! Prints the battery of every device except AirPods. Usage: battery-probe [number of reads]

use battery_hud::logitech::LogitechReader;
use battery_hud::mice::Source;
use battery_hud::model::{DeviceStatus, Kind};
use battery_hud::{bluetooth, display, hid, razer, sony, steelseries};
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
    let mut razer = [Kind::Mouse, Kind::Keyboard].map(razer::Reader::connected);

    for read in 0..reads {
        if read > 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        for (index, kind, reader) in &mut readers {
            let start = Instant::now();
            let status = reader.read();
            let took = start.elapsed().as_millis();
            println!("{:>6.1} s  #{} {kind:?}: {}  ({took} ms)", seconds(), *index + 1, describe(*kind, &status));
        }
        let mut steelseries = steelseries::mice(&steelseries::open);
        steelseries.extend(steelseries::headsets(&steelseries::open));
        let razer = razer.iter_mut().flat_map(razer::Reader::find).collect();
        let sony = sony::find(&sony::open, false);
        let bluetooth = bluetooth::connected();
        let sources = [("SteelSeries", steelseries), ("Razer", razer), ("Sony", sony), ("Bluetooth", bluetooth)];
        for (source, found) in sources {
            if found.is_empty() {
                println!("{:>6.1} s  {source}: nothing with a battery is awake", seconds());
            }
            for device in found {
                println!("{:>6.1} s  {source} {:?}: {}", seconds(), device.kind, describe(device.kind, &device.status));
            }
        }
    }
}

fn describe(kind: Kind, device: &DeviceStatus) -> String {
    match device.level.percent {
        None => "none, or switched off".into(),
        Some(_) => display::entry(kind, device).to_string(),
    }
}
