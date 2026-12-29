#![windows_subsystem = "windows"] // no console window

use battery_hud::battery_life::{self, BatteryLife};
use battery_hud::gamesense::{self, GameSense};
use battery_hud::keyboard::{Keyboard, Screen};
use battery_hud::menu::Update;
use battery_hud::self_update::{self, Installed, News, Order, Release, SelfUpdate, Version};
use battery_hud::settings::{self, Change, Settings};
use battery_hud::startup::Autostart;
use battery_hud::tray::{self, Handlers, Tray};
use battery_hud::updater::{Event, Options, Updater};
use battery_hud::{airpods, devices, display, issue, log, others, startup, web};
use std::cell::Cell;
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// The installer starts the app with this, so that people see where it is.
const OPEN: &str = "--open";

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
        Err(error) => {
            tray::show_error(&format!("Battery HUD cannot start.\n\n{error}"));
            log::closed("because of this error");
        }
    }
}

/// Returns an update if that is why the app ends.
fn run() -> Result<Option<Installed>, Box<dyn Error>> {
    let Some(_only_copy) = startup::only_copy("BatteryHud") else {
        if tray::open_running() {
            return Ok(None);
        }
        return Err("It is already running. Look for its icon near the clock.".into());
    };

    let program = std::env::current_exe()?;
    log::open(program.with_file_name(log::FILE), &issue::windows_build());
    startup::tell_version(startup::INSTALLED, &program, env!("CARGO_PKG_VERSION"));
    let settings_file = program.with_file_name("appsettings.json");
    let settings = Settings::load(&settings_file)?;
    let options = Options::from(&settings);
    let battery_life = BatteryLife::open(program.with_file_name(battery_life::FILE));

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

    let away = {
        let events = events.clone();
        move |away| {
            let (done, is_done) = channel();
            _ = events.send(Event::Away { away, done });
            is_done
        }
    };

    let (update_orders, orders) = channel();
    let update = {
        let update_orders = update_orders.clone();
        move || _ = update_orders.send(Order::Install)
    };
    let check = {
        let update_orders = update_orders.clone();
        move || _ = update_orders.send(Order::Check)
    };
    let ask_controllers = Arc::new(AtomicBool::new(settings.controller_battery_over_bluetooth));
    let change = {
        let (events, others, ask) = (events.clone(), others_may_have_changed.clone(), ask_controllers.clone());
        move |change: &Change| {
            let settings = settings::change(&settings_file, change)?;
            let on = settings.controller_battery_over_bluetooth;
            if ask.swap(on, Relaxed) != on {
                others();
            }
            _ = events.send(Event::Options(Options::from(&settings)));
            _ = update_orders.send(Order::Look(settings.check_for_updates));
            Ok(settings)
        }
    };

    let handlers = Handlers {
        refresh: Box::new(refresh),
        mouse_used: Box::new(mouse_used),
        away: Box::new(away),
        update: Box::new(update),
        check: Box::new(check),
        change: Box::new(change),
    };
    let tray = Tray::new(handlers, settings.clone(), Autostart::for_this_program()?)?;
    if std::env::args().any(|argument| argument == OPEN) {
        tray.open();
    }

    let (installed, update) = channel();
    std::thread::spawn(move || {
        self_update::clean(&program);
        offer_updates(program, tray, orders, settings.check_for_updates, installed);
    });

    let read_others = devices::others(others_may_have_changed, ask_controllers);
    let tell = events.clone();
    others::watch(read_others, options.mouse_poll, others_inbox, move |devices| _ = tell.send(Event::Others(devices)));
    let tell = events.clone();
    airpods::watch(settings.air_pods, move |pods| _ = tell.send(Event::Pods(pods)));

    let mouse = devices::mice(mouse_may_have_changed);
    let gg = GameSense::new(|| gamesense::parse_address(&std::fs::read_to_string(gamesense::core_props_path())?));
    let screen = Screen::new(gg, Keyboard::default(), GG_RETRY);
    let (done, finished) = channel();
    std::thread::spawn(move || {
        let reached = Cell::new(None);
        Updater::new(mouse, screen, options, battery_life).run(inbox, |report| {
            if reached.replace(Some(report.reached)) != Some(report.reached) {
                log::write(if report.reached { "Keyboard screen: found" } else { "Keyboard screen: not found" });
            }
            let (warning, full) = (display::warning(&report.warnings), report.full.join("\n"));
            tray.show(report);
            for (title, text) in [("Low battery", warning), ("Fully charged", full)] {
                if !text.is_empty() {
                    tray.notify(title, &text);
                }
            }
        });
        _ = done.send(());
    });

    let exit_chosen = tray.run();
    _ = events.send(Event::Quit);
    _ = finished.recv_timeout(Duration::from_secs(3)); // the time it needs to clear the screen
    let update = update.try_recv().ok();
    log::closed(match update {
        Some(_) => "to start the new version",
        None if exit_chosen => "with Exit",
        None => "because another program asked for it",
    });
    Ok(update)
}

/// Shows updates in the panel and installs them when the user chooses that.
fn offer_updates(
    program: PathBuf,
    tray: Tray,
    orders: Receiver<Order>,
    looking: bool,
    installed: Sender<Installed>,
) {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("a test checks this");
    let updates = SelfUpdate {
        program,
        current,
        fetch: web::get,
        first_check: FIRST_UPDATE_CHECK,
        check_every: UPDATE_CHECK,
        retry: UPDATE_RETRY,
    };
    let offer = |release: Release| {
        tray.set_update(Update::Available { version: release.version.to_string(), news: release.news });
    };
    updates.run(orders, looking, |news| match news {
        News::Available { release, first_time } => {
            let version = release.version;
            offer(release);
            if first_time {
                tray.notify(&format!("Battery HUD {version} is available"), "Click the battery icon to update.");
            }
        }
        News::Installing => tray.set_update(Update::Installing),
        News::Newest => tray.set_update(Update::Newest),
        News::Unreachable => tray.set_update(Update::Unreachable),
        News::Failed { release, error } => {
            offer(release);
            update_failed(&error);
        }
        News::Installed(update) => {
            _ = installed.send(update);
            tray.close();
        }
        News::Stopped => tray.set_update(Update::None),
    });
}

fn update_failed(error: &std::io::Error) {
    tray::show_error(&format!("The update did not work. You still have the version from before.\n\n{error}"));
}
