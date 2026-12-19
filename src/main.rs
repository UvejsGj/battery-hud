#![windows_subsystem = "windows"] // no console window

use battery_hud::gamesense::{self, GameSense};
use battery_hud::mouse::MouseReader;
use battery_hud::settings::Settings;
use battery_hud::startup::Autostart;
use battery_hud::tray::{self, Tray};
use battery_hud::updater::{Event, Options, Updater};
use battery_hud::{airpods, display, hid, startup};
use std::error::Error;
use std::io::ErrorKind;
use std::sync::mpsc::channel;
use std::time::Duration;

fn main() {
    if let Err(error) = run() {
        tray::show_error(&format!("Battery HUD cannot start.\n\n{error}"));
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let Some(_only_copy) = startup::only_copy("BatteryHud") else {
        return Err("It is already running. Look for its icon near the clock.".into());
    };

    let settings = load_settings()?;
    let options = Options {
        push_every: Duration::from_secs(settings.push_interval_seconds.max(1)),
        mouse_poll: Duration::from_secs(settings.mouse_poll_seconds),
        pods_stale: Duration::from_secs(settings.pods_stale_seconds),
    };

    let (events, inbox) = channel();
    let mouse_may_have_changed = {
        let events = events.clone();
        move || _ = events.send(Event::Mouse)
    };

    let mouse_used = {
        let events = events.clone();
        move |product| _ = events.send(Event::Moved(product))
    };

    let tray = Tray::new(mouse_may_have_changed.clone(), mouse_used, Autostart::for_this_program()?)?;
    airpods::watch(settings.air_pods, move |pods| _ = events.send(Event::Pods(pods)));

    let mouse = MouseReader::new(hid::open_all, mouse_may_have_changed);
    let screen = GameSense::new(|| gamesense::parse_address(&std::fs::read_to_string(gamesense::core_props_path())?));
    std::thread::spawn(move || {
        Updater::new(mouse, screen, options).run(inbox, |lines, gg_answers| tray.set_tooltip(display::tooltip(lines, gg_answers)))
    });

    tray.run();
    Ok(())
}

fn load_settings() -> Result<Settings, Box<dyn Error>> {
    let path = std::env::current_exe()?.with_file_name("appsettings.json");
    match std::fs::read_to_string(&path) {
        Ok(json) => Settings::parse(&json).map_err(|e| format!("{} is not valid: {e}", path.display()).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(error) => Err(format!("{}: {error}", path.display()).into()),
    }
}
