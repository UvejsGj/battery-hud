//! Prints the battery of every mouse. Usage: mouse-probe [number of reads]

use battery_hud::model::Level;
use battery_hud::updater::Mouse;
use battery_hud::{display, hid, mouse::MouseReader};
use std::time::{Duration, Instant};

fn main() {
    let reads = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let count = hid::open_all().len();
    println!("Logitech receivers and wired mice found: {count}");

    let started = Instant::now();
    let seconds = move || started.elapsed().as_secs_f32();
    let mut mice: Vec<_> = (0..count)
        .map(|index| {
            let open = move || hid::open_all().into_iter().nth(index).into_iter().collect();
            MouseReader::new(open, move || println!("{:>6.1} s  #{}  reports a change", seconds(), index + 1))
        })
        .collect();

    for read in 0..reads {
        if read > 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        for (index, mouse) in mice.iter_mut().enumerate() {
            let start = Instant::now();
            let status = mouse.read();
            let line = match status.level {
                Level::UNKNOWN => "no mouse answers; it may be switched off".into(),
                _ => {
                    let [line, _] = display::lines(Some(&status), None, start, Duration::ZERO);
                    format!("{}  shown as \"{line}\"", status.name.as_deref().unwrap_or("(no name)"))
                }
            };
            println!("{:>6.1} s  #{}  {line}  ({} ms)", seconds(), index + 1, start.elapsed().as_millis());
        }
    }
}
