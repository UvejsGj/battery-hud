#![windows_subsystem = "windows"] // no console window

use battery_hud::gamesense::{self, GameSense};
use battery_hud::keyboard::{Keyboard, Screen};
use battery_hud::logitech::{Kind, LogitechReader};
use battery_hud::settings::Settings;
use battery_hud::startup::Autostart;
use battery_hud::tray::{self, Tray};
use battery_hud::updater::{Event, Mouse, Options, Updater};
use battery_hud::{airpods, bluetooth, display, hid, others, startup};
use std::error::Error;
use std::io::ErrorKind;
use std::sync::mpsc::channel;
use std::time::Duration;

/// How often the app looks whether GG is running again.
const GG_RETRY: Duration = Duration::from_secs(10);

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
    let mouse_poll = Duration::from_secs(settings.mouse_poll_seconds.max(1));
    let options = Options {
        push_every: Duration::from_secs(settings.push_interval_seconds.max(1)),
        mouse_poll,
        pods_stale: Duration::from_secs(settings.pods_stale_seconds),
        page_time: Duration::from_secs(settings.page_seconds.max(1)),
    };

    let (events, inbox) = channel();
    let mouse_may_have_changed = {
        let events = events.clone();
        move || _ = events.send(Event::Mouse)
    };

    let (wake_others, others_inbox) = channel();
    let others_may_have_changed = move || _ = wake_others.send(());
    let refresh = {
        let (mouse, others) = (mouse_may_have_changed.clone(), others_may_have_changed.clone());
        move || {
            mouse();
            others();
        }
    };
    let mouse_used = {
        let events = events.clone();
        move |product| _ = events.send(Event::Moved(product))
    };

    let tray = Tray::new(refresh, mouse_used, Autostart::for_this_program()?)?;

    let mut keyboard = LogitechReader::new(Kind::Keyboard, hid::open_all, others_may_have_changed);
    let read_others = move || {
        let keyboard = others::known(keyboard.read(), "KEYBOARD");
        keyboard.into_iter().chain(bluetooth::headsets()).collect()
    };
    let tell = events.clone();
    others::watch(read_others, mouse_poll, others_inbox, move |devices| _ = tell.send(Event::Others(devices)));
    let tell = events.clone();
    airpods::watch(settings.air_pods, move |pods| _ = tell.send(Event::Pods(pods)));

    let mouse = LogitechReader::new(Kind::Mouse, hid::open_all, mouse_may_have_changed);
    let gg = GameSense::new(|| gamesense::parse_address(&std::fs::read_to_string(gamesense::core_props_path())?));
    let screen = Screen::new(gg, Keyboard::default(), GG_RETRY);
    let (done, finished) = channel();
    std::thread::spawn(move || {
        Updater::new(mouse, screen, options)
            .run(inbox, |devices, reached| tray.set_tooltip(display::tooltip(devices, reached)));
        _ = done.send(());
    });

    tray.run();
    _ = events.send(Event::Quit);
    _ = finished.recv_timeout(Duration::from_secs(3)); // the time it needs to clear the screen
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
