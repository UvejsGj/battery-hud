use crate::{charging, level};
use battery_hud::battery_life::BatteryLife;
use battery_hud::display::{Entry, Page};
use battery_hud::history::Clock;
use battery_hud::model::{DeviceId, DeviceStatus, Kind, Level, Other, PodsStatus};
use battery_hud::settings::Settings;
use battery_hud::updater::{Display, Event, Mouse, Options, Updater};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone)]
struct FakeMouse(Arc<Mutex<(Level, usize)>>, Arc<Mutex<Option<String>>>);

/// The other mouse, with 55%.
const OTHER: DeviceId = DeviceId::Usb { maker: 0x046D, product: 0xC54D };

impl FakeMouse {
    fn set(&self, level: Level) { self.0.lock().unwrap().0 = level; }
    fn reads(&self) -> usize { self.0.lock().unwrap().1 }
}

impl Mouse for FakeMouse {
    fn moved(&mut self, mouse: DeviceId) -> bool {
        if mouse == OTHER {
            self.set(level(55));
        }
        mouse == OTHER
    }

    fn read(&mut self) -> DeviceStatus {
        let mut state = self.0.lock().unwrap();
        state.1 += 1;
        DeviceStatus { level: state.0, name: self.1.lock().unwrap().clone() }
    }
}

#[derive(Clone, Default)]
struct FakeScreen(Arc<Mutex<Vec<[String; 2]>>>);

impl FakeScreen {
    fn shown(&self) -> Vec<[String; 2]> { self.0.lock().unwrap().clone() }
    fn count(&self) -> usize { self.0.lock().unwrap().len() }
}

impl Display for FakeScreen {
    fn show(&mut self, page: &Page) -> bool {
        self.0.lock().unwrap().push([0, 1].map(|n| page.entries.get(n).map(|e| e.to_string()).unwrap_or_default()));
        false // GG being away must not change anything
    }
}

fn setup(push_every: u64) -> (FakeMouse, FakeScreen, Updater<FakeMouse, FakeScreen>) {
    setup_with(Duration::from_secs(push_every))
}

fn setup_with(push_every: Duration) -> (FakeMouse, FakeScreen, Updater<FakeMouse, FakeScreen>) {
    let mouse = FakeMouse(Arc::new(Mutex::new((level(82), 0))), Default::default());
    let screen = FakeScreen::default();
    let options = Options { push_every, ..Options::from(&Settings::default()) };
    (mouse.clone(), screen.clone(), Updater::new(mouse, screen, options, BatteryLife::default()))
}

fn pods(left: u8, at: Instant) -> Event {
    Event::Pods(PodsStatus { left: level(left), right: level(80), case: level(100), at })
}

fn device(name: &str, percent: u8) -> Other {
    Other { kind: Kind::Keyboard, status: DeviceStatus { level: level(percent), name: Some(name.into()) } }
}

/// Nobody is there, or someone came back. Also returns what hears when that was done.
fn away(away: bool) -> (Event, mpsc::Receiver<()>) {
    let (done, hears) = mpsc::channel();
    (Event::Away { away, done }, hears)
}

fn names(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(Entry::name).collect()
}

fn secs(seconds: u64) -> Duration { Duration::from_secs(seconds) }

#[test]
fn first_tick_reads_the_mouse_and_shows_both_lines() {
    let (_, screen, mut updater) = setup(5);
    updater.tick(Instant::now());
    assert_eq!(screen.shown(), [["MOUSE 82%", ""]]);
}

#[test]
fn ticks_read_the_mouse_only_when_the_poll_time_has_passed() {
    let (mouse, screen, mut updater) = setup(5);
    let start = Instant::now();
    for (at, reads) in [(0, 1), (10, 1), (29, 1), (30, 2), (35, 2)] {
        updater.tick(start + secs(at));
        assert_eq!(mouse.reads(), reads, "at {at} s");
    }
    assert_eq!(screen.count(), 5);
}

#[test]
fn missing_mouse_is_looked_for_at_every_tick() {
    let (mouse, _, mut updater) = setup(5);
    mouse.set(Level::UNKNOWN);
    let start = Instant::now();
    updater.tick(start);
    updater.tick(start + secs(5));
    assert_eq!(mouse.reads(), 2);
}

#[test]
fn old_pods_values_disappear() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    updater.handle([pods(70, start)], start);
    updater.tick(start + secs(121));
    assert_eq!(screen.shown().iter().map(|l| l[1].as_str()).collect::<Vec<_>>(), ["", "AirPods left 70%, right 80%, case 100%", ""]);
}

#[test]
fn mouse_change_is_read_and_shown_at_once() {
    let (mouse, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    mouse.set(charging(83));
    updater.handle([Event::Mouse], start + secs(1));
    assert_eq!(screen.shown()[1][0], "MOUSE 83%, charging");
}

#[test]
fn another_mouse_is_shown_as_soon_as_it_moves() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    assert!(!updater.handle([Event::Moved(DeviceId::Bluetooth(1))], start)); // the one already shown
    assert!(updater.handle([Event::Moved(OTHER)], start));
    assert_eq!(screen.shown().iter().map(|l| l[0].as_str()).collect::<Vec<_>>(), ["MOUSE 82%", "MOUSE 55%"]);
}

/// Two devices at a time, then the third one, then the first two again.
#[test]
fn three_devices_take_turns() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    for at in [5, 10, 15] {
        updater.tick(start + secs(at));
    }
    let first = ["MOUSE 82%", "G915 60%"].map(String::from);
    let second = ["HEADSET 45%", ""].map(String::from);
    assert_eq!(screen.shown(), [first.clone(), second.clone(), first, second]);
}

#[test]
fn page_turns_on_time_even_when_something_else_was_sent_in_between() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    updater.handle([Event::Others(vec![device("G915", 59), device("HEADSET", 45)])], start + secs(3));
    updater.tick(start + secs(5));
    assert_eq!(screen.shown()[1][1], "G915 59%");
    assert_eq!(screen.shown()[2][0], "HEADSET 45%");
}

#[test]
fn a_change_of_the_mouse_goes_back_to_the_first_page() {
    let (mouse, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    updater.tick(start + secs(5));
    mouse.set(charging(82));
    updater.handle([Event::Mouse], start + secs(6));
    assert_eq!(screen.shown()[2], ["MOUSE 82%, charging", "G915 60%"]);
    updater.tick(start + secs(10)); // the first page also gets its full time
    assert_eq!(screen.shown()[3][0], "MOUSE 82%, charging");
    updater.tick(start + secs(11));
    assert_eq!(screen.shown()[4][0], "HEADSET 45%");
}

#[test]
fn burst_of_changes_is_handled_once() {
    let (mouse, screen, mut updater) = setup(5);
    let now = Instant::now();
    updater.handle([Event::Mouse, pods(60, now), Event::Mouse, pods(70, now), Event::Mouse], now);
    assert_eq!(mouse.reads(), 1);
    assert_eq!(screen.shown(), [["MOUSE 82%", "AirPods left 70%, right 80%, case 100%"]]);
}

/// AirPods repeat their signal several times a second.
#[test]
fn pods_are_shown_at_once_but_only_when_something_changed() {
    let (mouse, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    for _ in 0..20 {
        updater.handle([pods(70, start)], start);
    }
    updater.handle([pods(60, start)], start);
    let seconds: Vec<_> = screen.shown().iter().map(|l| l[1].clone()).collect();
    assert_eq!(seconds, ["", "AirPods left 70%, right 80%, case 100%", "AirPods left 60%, right 80%, case 100%"]);
    assert_eq!(mouse.reads(), 1);
}

#[test]
fn running_updater_reacts_without_waiting_for_the_timer() {
    let (mouse, screen, updater) = setup(3600);
    let (sender, events) = mpsc::channel();
    let (told, tooltips) = mpsc::channel();
    let running = std::thread::spawn(move || updater.run(events, move |report| told.send((report.shown[0].to_string(), report.reached)).unwrap()));

    let wait = Duration::from_secs(5);
    let (line, reached) = tooltips.recv_timeout(wait).unwrap();
    assert_eq!((line.as_str(), reached), ("MOUSE 82%", false));
    mouse.set(charging(83));
    sender.send(Event::Mouse).unwrap();
    assert_eq!(tooltips.recv_timeout(wait).unwrap().0, "MOUSE 83%, charging");

    drop(sender);
    running.join().unwrap();
    assert_eq!(screen.count(), 2);
}

/// The screen is dropped then, which is when it gets cleared.
#[test]
fn quitting_ends_the_updater() {
    let (_, _, updater) = setup(3600);
    let (sender, events) = mpsc::channel();
    let running = std::thread::spawn(move || updater.run(events, |_| {}));
    sender.send(Event::Quit).unwrap();
    running.join().unwrap(); // although the sender is still there
}

/// GG forgets the app after a minute of silence, so a steady stream of signals must not hold back the timer.
#[test]
fn timer_still_runs_while_unchanged_signals_keep_coming() {
    let (_, screen, updater) = setup_with(Duration::from_millis(50));
    let (sender, events) = mpsc::channel();
    let running = std::thread::spawn(move || updater.run(events, |_| {}));
    let end = Instant::now() + Duration::from_millis(600);
    while Instant::now() < end {
        sender.send(pods(70, Instant::now())).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(sender);
    running.join().unwrap();
    assert!(screen.count() >= 5, "only {} pushes", screen.count());
}

fn options(change: impl Fn(&mut Settings)) -> Event {
    let mut settings = Settings::default();
    change(&mut settings);
    Event::Options(Options::from(&settings))
}

#[test]
fn hidden_devices_are_left_out_at_once_and_come_back() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    assert!(updater.handle([options(|s| s.hidden_devices = vec!["MOUSE".into(), "G915".into()])], start));
    assert_eq!(names(&updater.report(start).shown), ["HEADSET"]);
    assert_eq!(names(&updater.report(start).all), ["MOUSE", "G915", "HEADSET"], "the panel shows them still");
    assert_eq!(updater.report(start).names, ["MOUSE", "G915", "HEADSET"], "the menu has to list them still");
    updater.handle([options(|_| {})], start);
    let first = ["MOUSE 82%", "G915 60%"].map(String::from);
    assert_eq!(screen.shown(), [first.clone(), ["HEADSET 45%", ""].map(String::from), first]);
}

#[test]
fn screen_is_empty_when_everything_is_hidden() {
    let (_, screen, mut updater) = setup(5);
    updater.handle([Event::Mouse, options(|s| s.hidden_devices = vec!["MOUSE".into()])], Instant::now());
    assert_eq!(screen.shown(), [["", ""]]);
}

#[test]
fn new_page_time_counts_at_once() {
    let (_, screen, mut updater) = setup(3600);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    updater.handle([options(|s| s.page_seconds = 10)], start + secs(4));
    updater.tick(start + secs(13));
    assert_eq!(screen.shown()[2][0], "MOUSE 82%");
    updater.tick(start + secs(14));
    assert_eq!(screen.shown()[3][0], "HEADSET 45%");
}

#[test]
fn devices_that_went_away_stay_in_the_menu() {
    let (_, _, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60)]), pods(70, start)], start);
    updater.report(start);
    updater.handle([Event::Others(Vec::new())], start + secs(200));
    assert_eq!(updater.report(start + secs(200)).names, ["MOUSE", "G915", "AirPods"]);
}

#[test]
fn low_batteries_are_reported_but_not_those_of_hidden_devices() {
    let (mouse, _, mut updater) = setup(5);
    let now = Instant::now();
    updater.handle([Event::Others(vec![device("G915", 9)]), options(|s| s.hidden_devices = vec!["G915".into()])], now);
    let report = updater.report(now);
    assert_eq!((report.low, report.warnings), (false, vec![]));

    mouse.set(level(12));
    updater.handle([Event::Mouse], now);
    let report = updater.report(now);
    assert_eq!((report.low, report.warnings), (true, vec![("MOUSE".to_string(), 12)]));
    assert_eq!(updater.report(now).warnings, []);
}

#[test]
fn settings_of_zero_seconds_do_not_make_the_updater_spin() {
    let zero = Settings { push_interval_seconds: 0, page_seconds: 0, mouse_poll_seconds: 0, ..Default::default() };
    let options = Options::from(&zero);
    assert_eq!([options.push_every, options.page_time, options.mouse_poll], [secs(1); 3]);
}

/// It can take a moment until a mouse says its name.
#[test]
fn a_mouse_is_not_listed_twice_once_its_name_is_known() {
    let (mouse, _, mut updater) = setup(5);
    let now = Instant::now();
    updater.tick(now);
    assert_eq!(updater.report(now).names, ["MOUSE"]);
    *mouse.1.lock().unwrap() = Some("G502 X PLUS".into());
    updater.handle([Event::Mouse], now);
    assert_eq!(updater.report(now).names, ["G502 X PLUS"]);
}

/// The panel draws the same page as the keyboard.
#[test]
fn the_report_has_the_page_that_is_on_the_screen() {
    let (_, _, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60)]), pods(70, start)], start);
    let first = updater.report(start).page;
    assert_eq!((names(&first.entries), first.number, first.count, first.low_battery), (vec!["MOUSE", "G915"], 0, 2, 20));
    updater.tick(start + secs(5));
    let second = updater.report(start + secs(5)).page;
    assert_eq!((names(&second.entries), second.number, second.count), (vec!["AirPods"], 1, 2));
    updater.tick(start + secs(10));
    assert_eq!(updater.report(start + secs(10)).page, first);
}

/// The page with the last device went away with it.
#[test]
fn the_page_exists_when_devices_go_away() {
    let (_, _, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("G915", 60), device("HEADSET", 45)])], start);
    updater.tick(start + secs(5));
    updater.handle([Event::Others(vec![device("G915", 60)])], start + secs(6));
    let page = updater.report(start + secs(6)).page;
    assert_eq!((names(&page.entries), page.number, page.count), (vec!["MOUSE", "G915"], 0, 1));
}

#[test]
fn the_screen_is_dark_while_nobody_is_there() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    assert!(updater.handle([away(true).0], start));
    updater.tick(start + secs(5));
    updater.handle([Event::Others(vec![device("G915", 60)])], start + secs(6)); // the levels go on changing
    assert_eq!(screen.shown()[1..], [["", ""], ["", ""]]);

    assert!(updater.handle([away(false).0], start + secs(7)));
    assert_eq!(screen.shown().last().unwrap(), &["MOUSE 82%", "G915 60%"]);
}

/// The screen would be on again for a moment otherwise.
#[test]
fn a_mouse_that_reports_a_change_does_not_switch_the_screen_on() {
    let (mouse, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.tick(start);
    updater.handle([away(true).0], start);
    mouse.set(level(5));
    updater.handle([Event::Mouse], start + secs(1));
    assert_eq!(screen.shown().last().unwrap(), &["", ""]);
    assert_eq!(updater.report(start + secs(1)).warnings, [("MOUSE".to_string(), 5)], "Windows can still tell");
}

#[test]
fn starts_with_the_first_page_when_someone_comes_back() {
    let (_, screen, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Mouse, Event::Others(vec![device("A", 1), device("B", 2)])], start);
    updater.handle([away(true).0], start);
    updater.tick(start + secs(5));
    updater.handle([away(false).0], start + secs(6));
    assert_eq!(screen.shown().last().unwrap(), &["MOUSE 82%", "A 1%"]);
}

/// Windows only waits a moment before it falls asleep.
#[test]
fn tells_when_the_screen_is_dark() {
    let (_, screen, mut updater) = setup(5);
    let (event, done) = away(true);
    assert_eq!(done.try_recv(), Err(mpsc::TryRecvError::Empty));
    updater.handle([event], Instant::now());
    assert_eq!(done.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(screen.shown(), [["", ""]]);
}

/// The PC may be asleep right after that, and the old picture would stay on the screen.
#[test]
fn does_not_say_so_before_the_screen_got_it() {
    struct SlowScreen(mpsc::Receiver<()>, mpsc::Sender<bool>);
    impl Display for SlowScreen {
        fn show(&mut self, _: &Page) -> bool {
            self.1.send(self.0.try_recv() == Err(mpsc::TryRecvError::Empty)).unwrap();
            true
        }
    }
    let (event, done) = away(true);
    let (sender, still_waiting) = mpsc::channel();
    let options = Options::from(&Settings::default());
    Updater::new(setup(5).0, SlowScreen(done, sender), options, BatteryLife::default()).handle([event], Instant::now());
    assert_eq!(still_waiting.try_iter().collect::<Vec<_>>(), [true]);
}

#[test]
fn the_picture_moves_once_a_minute() {
    let (_, _, mut updater) = setup(5);
    let start = Instant::now();
    let mut step_after = |seconds| {
        updater.tick(start + secs(seconds));
        updater.report(start + secs(seconds)).page.step
    };
    assert_eq!([0, 5, 55].map(&mut step_after), [0, 0, 0]);
    assert_eq!([61, 65, 122, 185].map(&mut step_after), [1, 1, 2, 3]);
}

/// The names of the full batteries after the mouse has charged.
fn full_after_charging(settings: Settings) -> Vec<String> {
    let (mouse, _, mut updater) = setup(5);
    let start = Instant::now();
    updater.handle([Event::Options(Options::from(&settings))], start);
    mouse.set(charging(99));
    updater.handle([Event::Mouse], start);
    assert!(updater.report(start).full.is_empty());
    mouse.set(charging(100));
    updater.handle([Event::Mouse], start);
    let full = updater.report(start).full;
    assert!(updater.report(start).full.is_empty(), "only once");
    full
}

#[test]
fn tells_which_batteries_are_full() {
    assert_eq!(full_after_charging(Settings::default()), ["MOUSE"]);
}

#[test]
fn nobody_hears_about_full_batteries_that_are_hidden_or_when_it_is_switched_off() {
    let hidden_devices = vec!["MOUSE".into()];
    assert!(full_after_charging(Settings { hidden_devices, ..Settings::default() }).is_empty());
    assert!(full_after_charging(Settings { notify_when_full: false, ..Settings::default() }).is_empty());
}

/// Also of hidden devices, so that the hours are there when they are shown again.
#[test]
fn the_report_tells_how_long_batteries_last() {
    let (mouse, _, mut updater) = setup(5);
    updater.handle([Event::Options(Options { hidden: vec!["MOUSE".into()], ..Options::from(&Settings::default()) })], Instant::now());
    let start = Instant::now();
    let mut report = updater.report(start);
    assert!(report.life.is_empty(), "nobody looked at the mouse yet");
    for half_minute in 0..=5 * 60 {
        let now = start + secs(30 * half_minute);
        mouse.set(level(60 - (half_minute / 60) as u8));
        updater.tick(now);
        report = updater.report(now);
    }
    assert_eq!(report.life.keys().collect::<Vec<_>>(), ["MOUSE"]);
    let mouse = &report.life["MOUSE"];
    assert!((mouse.left.unwrap() - 27.5).abs() < 0.5, "{mouse:?}");
    assert!((mouse.full.unwrap() - 50.0).abs() < 0.5, "{mouse:?}");
    assert_eq!(mouse.history.lines(Clock::now()).len(), 1, "with the time of the PC: {mouse:?}");
}

#[test]
fn what_was_learned_is_saved_at_the_end() {
    let folder = std::env::temp_dir().join(format!("battery-hud-updater-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("life.json");
    let mouse = FakeMouse(Arc::new(Mutex::new((level(82), 0))), Default::default());
    let options = Options { push_every: Duration::from_millis(20), ..Options::from(&Settings::default()) };
    let updater = Updater::new(mouse, FakeScreen::default(), options, BatteryLife::open(file.clone()));
    let (events, inbox) = mpsc::channel();
    let thread = std::thread::spawn(move || updater.run(inbox, |_| {}));
    std::thread::sleep(Duration::from_millis(200));
    assert!(!file.exists());
    events.send(Event::Quit).unwrap();
    thread.join().unwrap();
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("MOUSE") && saved.contains("82"), "{saved}");
    std::fs::remove_dir_all(folder).unwrap();
}
