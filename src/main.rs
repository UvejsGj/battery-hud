#![windows_subsystem = "windows"] // no console window

use battery_hud::gamesense::{self, GameSense};
use battery_hud::keyboard::{Keyboard, Screen};
use battery_hud::self_update::{self, Installed, News, SelfUpdate, Version};
use battery_hud::settings::Settings;
use battery_hud::startup::Autostart;
use battery_hud::tray::{self, Tray, Update};
use battery_hud::updater::{Event, Options, Updater};
use battery_hud::{airpods, devices, display, others, startup, web};
use std::error::Error;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// How often the app looks whether GG is running again.
const GG_RETRY: Duration = Duration::from_secs(10);

/// A computer that just started is busy, and may not be online yet.
const FIRST_UPDATE_CHECK: Duration = Duration::from_secs(10);
const UPDATE_CHECK: Duration = Duration::from_secs(24 * 60 * 60);
/// How long to wait when GitHub could not be reached.
const UPDATE_RETRY: Duration = Duration::from_secs(10 * 60);

fn main() {
    match run() {
        Ok(None) => {}
        // Only now, because the new version would not start while this one counts as running.
        Ok(Some(update)) => {
            if let Err(error) = update.start() {
                update_failed(&error);
            }
        }
        Err(error) => tray::show_error(&format!("Battery HUD cannot start.\n\n{error}")),
    }
}

/// Returns an update if that is why the app ends.
fn run() -> Result<Option<Installed>, Box<dyn Error>> {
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
        move |mouse| _ = events.send(Event::Moved(mouse))
    };

    let (update_clicked, update_clicks) = channel();
    let update = move || _ = update_clicked.send(());

    let tray = Tray::new(refresh, mouse_used, update, Autostart::for_this_program()?)?;

    let (installed, update) = channel();
    let program = std::env::current_exe()?;
    std::thread::spawn(move || {
        self_update::clean(&program);
        if settings.check_for_updates {
            std::thread::sleep(FIRST_UPDATE_CHECK);
            offer_updates(program, tray, update_clicks, installed);
        }
    });

    let read_others = devices::others(others_may_have_changed);
    let tell = events.clone();
    others::watch(read_others, mouse_poll, others_inbox, move |devices| _ = tell.send(Event::Others(devices)));
    let tell = events.clone();
    airpods::watch(settings.air_pods, move |pods| _ = tell.send(Event::Pods(pods)));

    let mouse = devices::mice(mouse_may_have_changed);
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
    Ok(update.try_recv().ok())
}

/// Shows updates in the menu and installs them when the user chooses that.
fn offer_updates(program: PathBuf, tray: Tray, clicks: Receiver<()>, installed: Sender<Installed>) {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("a test checks this");
    let updates = SelfUpdate { program, current, fetch: web::get, check_every: UPDATE_CHECK, retry: UPDATE_RETRY };
    updates.run(clicks, |news| match news {
        News::Available { version, first_time } => {
            tray.set_update(Update::Available(version.to_string()));
            if first_time {
                tray.notify(&format!("Battery HUD {version} is available"), "Right-click the battery icon to update.");
            }
        }
        News::Installing => tray.set_update(Update::Installing),
        News::Failed { version, error } => {
            tray.set_update(Update::Available(version.to_string()));
            update_failed(&error);
        }
        News::Installed(update) => {
            _ = installed.send(update);
            tray.close();
        }
    });
}

fn update_failed(error: &std::io::Error) {
    tray::show_error(&format!("The update did not work. You still have the version from before.\n\n{error}"));
}

fn load_settings() -> Result<Settings, Box<dyn Error>> {
    let path = std::env::current_exe()?.with_file_name("appsettings.json");
    match std::fs::read_to_string(&path) {
        Ok(json) => Settings::parse(&json).map_err(|e| format!("{} is not valid: {e}", path.display()).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(error) => Err(format!("{}: {error}", path.display()).into()),
    }
}
