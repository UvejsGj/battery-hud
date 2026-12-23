use crate::{charging, level};
use battery_hud::display::{Entry, Page};
use battery_hud::glide::{Glide, Thing};
use battery_hud::menu::{Action, Menu, Update};
use battery_hud::model::{Kind, Level};
use battery_hud::paint::Icon;
use battery_hud::panel::{Area, Click, Colors, Font, Screen, Shape, View, WIDTH, place, rise, view};
use battery_hud::settings::{Change, Settings};
use battery_hud::updater::Report;
use std::time::{Duration, Instant};

fn device(kind: Kind, name: &str, level: Level) -> Entry {
    Entry { kind, name: Some(name.into()), level, parts: None }
}

fn pods(left: Level, right: Level, case: Level) -> Entry {
    Entry { parts: Some([left, right, case]), ..device(Kind::Earbuds, "AirPods", left) }
}

fn mouse() -> Entry {
    device(Kind::Mouse, "G502 X PLUS", level(82))
}

/// What the updater tells about `all` when `hidden` ones are left out.
fn report(all: &[Entry], hidden: &[&str]) -> Report {
    let shown: Vec<Entry> = all.iter().filter(|entry| !hidden.contains(&entry.name())).cloned().collect();
    let count = shown.len().div_ceil(2).max(1);
    let page = Page { entries: shown.iter().take(2).cloned().collect(), number: 0, count, low_battery: 20, step: 0 };
    Report { all: all.to_vec(), shown, page, reached: true, ..Report::default() }
}

fn menu(hidden: &[&str], update: Update) -> Menu {
    let hidden_devices = hidden.iter().map(|name| name.to_string()).collect();
    let settings = Settings { hidden_devices, ..Settings::default() };
    Menu { settings, devices: Vec::new(), update, facts: None }
}

/// Every letter is half as wide as it is high.
fn measure(text: &str, font: Font) -> f32 {
    text.chars().count() as f32 * font.size() / 2.0
}

/// Nothing moves.
fn still() -> Glide {
    Glide::new(false, Instant::now())
}

fn devices(all: &[Entry], hidden: &[&str]) -> View {
    view(Screen::Devices, &menu(hidden, Update::None), &report(all, hidden), false, &Colors::LIGHT, &mut still(), &measure)
}

/// The same when it is known how long these last.
fn devices_with_hours(all: &[Entry], hidden: &[&str], hours: &[(&str, f64)], colors: &Colors) -> View {
    let hours = hours.iter().map(|(name, hours)| (name.to_string(), *hours)).collect();
    let report = Report { hours, ..report(all, hidden) };
    view(Screen::Devices, &menu(hidden, Update::None), &report, false, colors, &mut still(), &measure)
}

fn settings(settings: Settings, autostart: bool) -> View {
    let menu = Menu { settings, devices: Vec::new(), update: Update::None, facts: None };
    view(Screen::Settings, &menu, &Report::default(), autostart, &Colors::LIGHT, &mut still(), &measure)
}

fn missing(facts: Option<&[&str]>) -> View {
    let facts = facts.map(|facts| facts.iter().map(|fact| fact.to_string()).collect());
    let menu = Menu { facts, ..menu(&[], Update::None) };
    view(Screen::Missing, &menu, &Report::default(), false, &Colors::LIGHT, &mut still(), &measure)
}

/// The texts from top to bottom, those beside each other joined with `|`.
fn texts(view: &View) -> Vec<String> {
    let mut found: Vec<(Area, &str)> = view
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { text, area, .. } => Some((*area, text.as_str())),
            _ => None,
        })
        .collect();
    let middle = |area: &Area| area.y + area.height / 2.0;
    found.sort_by(|a, b| (middle(&a.0), a.0.x).partial_cmp(&(middle(&b.0), b.0.x)).unwrap());
    let mut lines: Vec<(f32, String)> = Vec::new();
    for (area, text) in found {
        match lines.last_mut() {
            Some((at, line)) if (*at - middle(&area)).abs() < 1.5 => *line += &format!("|{text}"),
            _ => lines.push((middle(&area), text.into())),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

fn clicks(view: &View) -> Vec<Click> {
    view.buttons.iter().map(|button| button.click.clone()).collect()
}

fn change(change: Change) -> Click {
    Click::Do(Action::Change(change))
}

/// The filled parts of the bars, in dots.
fn bars(view: &View, colors: &Colors) -> Vec<(f32, bool)> {
    let bar = |shape: &Shape| match shape {
        Shape::Fill { area, color, .. } if area.height == 6.0 && *color != colors.track => {
            Some((area.width, *color == colors.low))
        }
        _ => None,
    };
    view.shapes.iter().filter_map(bar).collect()
}

/// All states that look different.
fn states() -> Vec<(&'static str, View)> {
    let all = [
        device(Kind::Mouse, "G502 X PLUS", charging(82)),
        device(Kind::Keyboard, "A keyboard with a name that is much longer than the panel is wide", level(9)),
        device(Kind::Headset, "HEADSET", Level::UNKNOWN),
        pods(charging(100), charging(100), charging(100)),
    ];
    let with = |update| view(Screen::Devices, &menu(&[], update), &report(&all, &[]), false, &Colors::DARK, &mut still(), &measure);
    let unreached = Report { reached: false, ..report(&all, &[]) };
    vec![
        ("devices", devices(&all, &[])),
        ("hours", devices_with_hours(&all, &[], &all.each_ref().map(|entry| (entry.name(), 1234.0)), &Colors::DARK)),
        ("hidden", devices(&all, &["G502 X PLUS", "AirPods"])),
        ("all hidden", devices(&all[..1], &["G502 X PLUS"])),
        ("nothing", devices(&[], &[])),
        ("no keyboard", view(Screen::Devices, &menu(&[], Update::None), &unreached, false, &Colors::DARK, &mut still(), &measure)),
        ("update", with(Update::Available("0.1.0-beta.10".into()))),
        ("installing", with(Update::Installing)),
        ("looking", missing(None)),
        ("missing", missing(Some(&["A fact", "046d:c547 A fact with a name that is much longer than the panel is wide"]))),
        ("settings", settings(Settings::default(), true)),
        ("own numbers", settings(Settings { page_seconds: 7, low_battery_percent: 33, screen_off_minutes: 120, ..Settings::default() }, false)),
    ]
}

#[test]
fn shows_every_device_with_its_battery() {
    let all = [
        device(Kind::Mouse, "G502 X PLUS", charging(82)),
        device(Kind::Keyboard, "G915 TKL", level(60)),
        device(Kind::Headset, "HEADSET", level(9)),
        pods(level(70), charging(80), level(100)),
    ];
    assert_eq!(texts(&devices(&all, &[])), [
        "Battery HUD",
        "On your keyboard now. Next: HEADSET, AirPods",
        "G502 X PLUS|Charging|82%",
        "G915 TKL|60%",
        "HEADSET|Low|9%",
        "AirPods",
        "Left|70%|Right|80%|Case|100%",
        "Something missing?",
    ]);
}

#[test]
fn shows_how_many_hours_are_left() {
    let all = [
        mouse(),
        device(Kind::Keyboard, "G915 TKL", level(60)),
        device(Kind::Headset, "HEADSET", level(9)),
        pods(level(70), level(80), level(100)),
    ];
    let hours = [("G502 X PLUS", 21.4), ("HEADSET", 1.8), ("AirPods", 3.1)];
    assert_eq!(texts(&devices_with_hours(&all, &[], &hours, &Colors::LIGHT))[2..], [
        "G502 X PLUS|82%",
        "About 20 h left",
        "G915 TKL|60%",
        "HEADSET|Low|9%",
        "About 2 h left",
        "AirPods|About 3 h left",
        "Left|70%|Right|80%|Case|100%",
        "Something missing?",
    ]);
}

#[test]
fn a_hidden_device_shows_no_hours() {
    let shown = devices_with_hours(&[mouse()], &["G502 X PLUS"], &[("G502 X PLUS", 21.4)], &Colors::LIGHT);
    assert_eq!(texts(&shown)[2..], ["G502 X PLUS|Not on the keyboard", "Something missing?"]);
    assert_eq!(shown.height, devices(&[mouse()], &["G502 X PLUS"]).height);
}

#[test]
fn bars_are_as_long_as_the_battery_is_full() {
    let all = [
        mouse(),
        device(Kind::Keyboard, "A", level(100)),
        device(Kind::Keyboard, "B", level(20)),
        device(Kind::Keyboard, "C", charging(20)),
        device(Kind::Keyboard, "D", Level::UNKNOWN),
    ];
    let shown = bars(&devices(&all, &[]), &Colors::LIGHT);
    assert_eq!(shown.iter().map(|(width, low)| (width.round(), *low)).collect::<Vec<_>>(), [
        (190.0, false),
        (232.0, false),
        (46.0, true),
        (46.0, false)
    ]);
    // A nearly empty battery is not the same as one that nobody knows.
    assert_eq!(bars(&devices(&[device(Kind::Mouse, "A", level(1))], &[]), &Colors::LIGHT), [(6.0, true)]);
}

/// A case that is nearly empty is no reason to worry: the keyboard screen does not warn about it either.
#[test]
fn only_the_pods_themselves_can_be_low() {
    let shown = bars(&devices(&[pods(level(8), level(80), level(10))], &[]), &Colors::LIGHT);
    assert_eq!(shown.iter().map(|(_, low)| *low).collect::<Vec<_>>(), [true, false, false]);
}

#[test]
fn an_unknown_level_shows_dashes() {
    assert_eq!(texts(&devices(&[device(Kind::Mouse, "G915", Level::UNKNOWN)], &[]))[2], "G915|--");
}

#[test]
fn a_hidden_device_stays_in_its_place_and_can_be_shown_again() {
    let shown = devices(&[mouse(), device(Kind::Headset, "HEADSET", level(9)), pods(level(8), level(8), level(8))], &[
        "G502 X PLUS",
        "AirPods",
    ]);
    assert_eq!(texts(&shown)[1..], [
        "On your keyboard now",
        "G502 X PLUS|Not on the keyboard",
        "HEADSET|Low|9%",
        "AirPods|Not on the keyboard",
        "Something missing?",
    ]);
    assert_eq!(bars(&shown, &Colors::LIGHT).len(), 1);
    assert_eq!(clicks(&shown), [
        Click::Do(Action::Refresh),
        Click::Open(Screen::Settings),
        change(Change::ShowDevice("G502 X PLUS".into())),
        change(Change::ShowDevice("HEADSET".into())),
        change(Change::ShowDevice("AirPods".into())),
        Click::Open(Screen::Missing),
    ]);
}

#[test]
fn icons_tell_what_a_device_is_and_whether_it_is_hidden() {
    let all = [
        mouse(),
        device(Kind::Keyboard, "G915 TKL", level(60)),
        device(Kind::Headset, "HEADSET", level(50)),
        pods(level(70), level(80), level(90)),
    ];
    let icons = |hidden: &[&str]| -> Vec<Icon> {
        let icon = |shape: &Shape| match shape {
            Shape::Icon { icon, .. } => Some(*icon),
            _ => None,
        };
        devices(&all, hidden).shapes.iter().filter_map(icon).skip(2).collect() // without those at the top
    };
    use Icon::*;
    assert_eq!(icons(&[]), [Mouse, Eye, Keyboard, Eye, Headset, Eye, Earbuds, Eye]);
    assert_eq!(icons(&["G915 TKL"]), [Mouse, Eye, Keyboard, EyeOff, Headset, Eye, Earbuds, Eye]);
}

#[test]
fn says_what_is_on_the_keyboard() {
    let caption = |all: &[Entry], hidden: &[&str]| texts(&devices(all, hidden))[1].clone();
    let [a, b, c] = ["A", "B", "C"].map(|name| device(Kind::Mouse, name, level(50)));
    assert_eq!(caption(&[a.clone(), b.clone()], &[]), "On your keyboard now");
    assert_eq!(caption(&[a.clone(), b.clone(), c.clone()], &[]), "On your keyboard now. Next: C");
    assert_eq!(caption(std::slice::from_ref(&a), &["A"]), "All devices are hidden");

    // After the last page comes the first one again.
    let mut last = report(&[a, b, c.clone()], &[]);
    last.page = Page { entries: vec![c], number: 1, ..last.page };
    let shown = view(Screen::Devices, &menu(&[], Update::None), &last, false, &Colors::LIGHT, &mut still(), &measure);
    assert_eq!(texts(&shown)[1], "On your keyboard now. Next: A, B");
}

#[test]
fn shows_the_same_picture_as_the_keyboard() {
    let report = report(&[mouse()], &[]);
    let shown = view(Screen::Devices, &menu(&[], Update::None), &report, false, &Colors::LIGHT, &mut still(), &measure);
    let pictures: Vec<_> = shown
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Picture { picture, .. } => Some(**picture),
            _ => None,
        })
        .collect();
    assert_eq!(pictures, [battery_hud::picture::draw(&report.page)]);
}

#[test]
fn says_what_to_do_when_something_is_missing() {
    let nothing = [
        "Battery HUD",
        "No devices found yet",
        "Switch your mouse on, or check that its receiver is plugged in.",
        "Something missing?",
    ];
    assert_eq!(texts(&devices(&[], &[])), nothing);
    let never_found = Entry { name: None, ..mouse() };
    assert_eq!(texts(&devices(&[never_found], &[])), nothing);

    let unreached = Report { reached: false, ..report(&[mouse()], &[]) };
    let shown = view(Screen::Devices, &menu(&[], Update::None), &unreached, false, &Colors::LIGHT, &mut still(), &measure);
    assert_eq!(texts(&shown), [
        "Battery HUD",
        "No keyboard with a screen found",
        "You still see your batteries here. Plug the keyboard in to see them there too.",
        "G502 X PLUS|82%",
        "Something missing?",
    ]);
    assert!(!shown.shapes.iter().any(|shape| matches!(shape, Shape::Picture { .. })));
}

#[test]
fn shows_what_goes_to_github() {
    let help = "Your browser opens with the text below. Add what is missing, then send it there. You need a GitHub account.";
    let shown = missing(Some(&["Batteries: none", "046d:c547 USB Receiver"]));
    assert_eq!(texts(&shown), [
        "Something missing?",
        "Report it on GitHub",
        help,
        "Batteries: none",
        "046d:c547 USB Receiver",
        "Open GitHub",
    ]);
    assert_eq!(clicks(&shown), [Click::Open(Screen::Devices), Click::Do(Action::OpenIssue)]);

    let looking = missing(None);
    assert_eq!(texts(&looking)[3..], ["Looking for your devices..."]);
    assert_eq!(clicks(&looking), [Click::Open(Screen::Devices)]);
}

/// Everything that is sent has to be there to read.
#[test]
fn long_facts_go_on_in_the_next_line() {
    let fact = "046d:c547 USB Receiver (2 ff00 7/7/0, 2 ff00 20/20/0, 1 ff43 64/64/0, 1 ff43 20/20/0)";
    let shown = texts(&missing(Some(&[fact])));
    let lines = &shown[3..shown.len() - 1];
    assert!(lines.len() > 1, "{lines:?}");
    assert_eq!(lines.join(" "), fact);
}

#[test]
fn offers_an_update() {
    let shown = |update| view(Screen::Devices, &menu(&[], update), &report(&[mouse()], &[]), false, &Colors::LIGHT, &mut still(), &measure);
    let ready = shown(Update::Available("0.1.0-beta.9".into()));
    assert_eq!(texts(&ready)[1], "Beta 9 is ready|Update");
    assert!(clicks(&ready).contains(&Click::Do(Action::Update)));
    assert_eq!(texts(&shown(Update::Available("0.2.0".into())))[1], "Version 0.2.0 is ready|Update");

    let installing = shown(Update::Installing);
    assert_eq!(texts(&installing)[1], "Updating...");
    assert!(!clicks(&installing).contains(&Click::Do(Action::Update)));
    assert!(!clicks(&shown(Update::None)).contains(&Click::Do(Action::Update)));
}

#[test]
fn the_logo_is_red_while_a_battery_is_low() {
    for low in [false, true] {
        let report = Report { low, ..report(&[mouse()], &[]) };
        let shown = view(Screen::Devices, &menu(&[], Update::None), &report, false, &Colors::LIGHT, &mut still(), &measure);
        assert!(shown.shapes.iter().any(|shape| matches!(shape, Shape::Logo { low: red, .. } if *red == low)));
    }
}

#[test]
fn settings_have_all_choices() {
    let shown = settings(Settings::default(), true);
    assert_eq!(texts(&shown), [
        "Settings",
        "Switch devices every",
        "If you have more than two",
        "3 s|5 s|10 s",
        "Low battery warning",
        "Notifies you once, and turns the icon red",
        "Off|10%|20%",
        "Turn the keyboard screen off",
        "When you are away, and while the PC is locked",
        "Never|5 min|15 min",
        "Tell when a battery is full",
        "Start with Windows",
        "Look for updates",
        "Asks GitHub once a day",
        concat!("Version ", env!("CARGO_PKG_VERSION"), "|Problem log|Exit"),
    ]);
    assert_eq!(clicks(&shown), [
        Click::Open(Screen::Devices),
        change(Change::PageSeconds(3)),
        change(Change::PageSeconds(5)),
        change(Change::PageSeconds(10)),
        change(Change::LowBattery(0)),
        change(Change::LowBattery(10)),
        change(Change::LowBattery(20)),
        change(Change::ScreenOff(0)),
        change(Change::ScreenOff(5)),
        change(Change::ScreenOff(15)),
        change(Change::NotifyWhenFull),
        Click::Do(Action::Autostart),
        change(Change::CheckForUpdates),
        Click::Do(Action::OpenLog),
        Click::Do(Action::Exit),
    ]);
}

/// Chosen ones stand on the green of the panel.
#[test]
fn settings_show_what_is_chosen() {
    let chosen = |page_seconds, low_battery_percent, screen_off_minutes| {
        let numbers = Settings { page_seconds, low_battery_percent, screen_off_minutes, ..Settings::default() };
        let shown = settings(numbers, false);
        let green = |shape: &Shape| match shape {
            Shape::Text { text, color, .. } if *color == Colors::LIGHT.on_accent => Some(text.clone()),
            _ => None,
        };
        shown.shapes.iter().filter_map(green).collect::<Vec<_>>()
    };
    assert_eq!(chosen(3, 0, 0), ["3 s", "Off", "Never"]);
    assert_eq!(chosen(10, 20, 15), ["10 s", "20%", "15 min"]);
    assert_eq!(chosen(7, 33, 1), ["7 s", "33%", "1 min"], "from the settings file");
}

#[test]
fn switches_show_whether_they_are_on() {
    let on = |notify_when_full, autostart, check_for_updates| -> Vec<bool> {
        let shown = settings(Settings { notify_when_full, check_for_updates, ..Settings::default() }, autostart);
        let fills: Vec<(Area, u32)> = shown
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Fill { area, color, .. } => Some((*area, *color)),
                _ => None,
            })
            .collect();
        let switches = fills.windows(2).filter(|fills| (fills[0].0.width, fills[0].0.height) == (40.0, 20.0));
        let is_on = |fills: &[(Area, u32)]| {
            let ((switch, color), (knob, _)) = (fills[0], fills[1]);
            let (left, right) = (knob.x - switch.x, switch.x + switch.width - knob.x - knob.width);
            assert!(left.min(right) == 4.0 && left != right, "the knob is at one end");
            assert_eq!(left > right, color == Colors::LIGHT.ok, "the knob and the color say the same");
            left > right
        };
        switches.map(is_on).collect()
    };
    assert_eq!(on(true, false, false), [true, false, false]);
    assert_eq!(on(false, true, false), [false, true, false]);
    assert_eq!(on(false, false, true), [false, false, true]);
}

#[test]
fn everything_has_its_own_room() {
    let bottom = |area: &Area| area.y + area.height;
    let apart = |a: &Area, b: &Area| {
        a.x + a.width <= b.x + 0.01 || b.x + b.width <= a.x + 0.01 || bottom(a) <= b.y + 0.01 || bottom(b) <= a.y + 0.01
    };
    for (state, view) in states() {
        let batteries_and_lines: Vec<Area> = view
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Fill { area, .. } if area.height == 6.0 => Some(*area),
                Shape::Line { x, y, width, .. } => Some(Area { x: *x, y: *y, width: *width, height: 1.0 }),
                _ => None,
            })
            .collect();
        let texts: Vec<(&String, Area)> = view
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text { text, area, .. } => Some((text, *area)),
                _ => None,
            })
            .collect();
        let areas = texts.iter().map(|(_, area)| area).chain(view.buttons.iter().map(|button| &button.area));
        for area in areas {
            assert!(area.x >= 16.0 && area.x + area.width <= WIDTH - 16.0, "{state}: {area:?} is too far out");
            assert!(area.y >= 12.0 && bottom(area) <= view.height - 16.0, "{state}: {area:?} is not in the panel");
            assert!(area.width > 0.0 && area.height > 0.0, "{state}: {area:?}");
        }
        for (index, (text, area)) in texts.iter().enumerate() {
            let on = batteries_and_lines.iter().find(|line| !apart(area, line));
            assert!(on.is_none(), "{state}: {text:?} {area:?} is on {on:?}");
            for (other, other_area) in &texts[index + 1..] {
                assert!(apart(area, other_area), "{state}: {text:?} {area:?} is on {other:?} {other_area:?}");
            }
        }
        for (index, button) in view.buttons.iter().enumerate() {
            for other in &view.buttons[index + 1..] {
                assert!(apart(&button.area, &other.area), "{state}: {:?} is on {:?}", button.click, other.click);
                assert_ne!(button.click, other.click, "{state}");
            }
        }
    }
}

/// Names can be cut, but not what the rest says.
#[test]
fn only_long_names_are_cut() {
    for (state, view) in states() {
        for shape in &view.shapes {
            if let Shape::Text { text, area, font, wrap, .. } = shape {
                let fits = measure(text, *font) <= area.width + 0.01 || *wrap;
                assert!(fits || text.starts_with("A keyboard") || text.starts_with("On your"), "{state}: {text:?} {area:?}");
            }
        }
    }
}

const WORK: [i32; 4] = [0, 0, 1920, 1032];

#[test]
fn opens_in_the_corner_with_the_tray_icon() {
    let size = (360, 400);
    assert_eq!(place(WORK, (1750, 1056), size, 12), (1548, 620), "taskbar at the bottom");
    assert_eq!(place([0, 48, 1920, 1080], (1750, 20), size, 12), (1548, 60), "at the top");
    assert_eq!(place([60, 0, 1920, 1080], (30, 1000), size, 12), (72, 668), "on the left");
    assert_eq!(place([-1920, 0, 0, 1032], (-170, 1056), size, 12), (-372, 620), "on a screen left of the main one");
}

#[test]
fn starts_at_the_top_of_the_screen_when_it_is_too_high() {
    assert_eq!(place([0, 0, 800, 380], (700, 400), (360, 400), 12), (428, 0));
}

/// It never gets nearer to the edge of the screen than that, where the taskbar or another screen begins.
#[test]
fn comes_from_the_edge_that_is_nearest() {
    let way = |y| [0.0, 0.5, 1.0].map(|part| rise(WORK, y, 400, part, 12));
    assert_eq!(way(620), [632, 626, 620], "taskbar at the bottom");
    assert_eq!(way(12), [0, 6, 12], "at the top");
}

#[test]
fn finds_the_button_at_a_place() {
    let view = devices(&[mouse()], &[]);

    for button in &view.buttons {
        let Area { x, y, width, height } = button.area;
        assert_eq!(view.click_at(x + width / 2.0, y + height / 2.0), Some(&button.click));
    }
    assert_eq!(view.click_at(1.0, 1.0), None);
}

#[test]
fn the_keyboard_goes_through_the_buttons_in_a_circle() {
    let view = devices(&[mouse()], &[]);
    let all = clicks(&view);

    assert_eq!(view.next(None, true), all.first());
    assert_eq!(view.next(None, false), all.last());
    assert_eq!(view.next(all.first(), true), all.get(1));
    assert_eq!(view.next(all.get(1), false), all.first());
    assert_eq!(view.next(all.last(), true), all.first());
    assert_eq!(view.next(all.first(), false), all.last());
}

#[test]
fn the_keyboard_starts_over_when_its_button_is_gone() {
    let view = devices(&[mouse()], &[]);

    assert_eq!(view.next(Some(&Click::Do(Action::Exit)), true), clicks(&view).first());
}

/// A panel that is open and changes.
struct Moving {
    start: Instant,
    glide: Glide,
}

impl Moving {
    fn new() -> Self {
        let start = Instant::now();
        Self { start, glide: Glide::new(true, start) }
    }

    /// What it shows this many milliseconds after it opened.
    fn at(&mut self, ms: u64, show: impl FnOnce(&mut Glide) -> View) -> View {
        self.glide.set_time(self.start + Duration::from_millis(ms));
        show(&mut self.glide)
    }
}

fn moving_devices(all: &[Entry], hidden: &[&str], hours: &[(&str, f64)], glide: &mut Glide) -> View {
    let hours = hours.iter().map(|(name, hours)| (name.to_string(), *hours)).collect();
    let report = Report { hours, ..report(all, hidden) };
    view(Screen::Devices, &menu(hidden, Update::None), &report, false, &Colors::LIGHT, glide, &measure)
}

fn moving_settings(settings: Settings, glide: &mut Glide) -> View {
    let menu = Menu { settings, devices: Vec::new(), update: Update::None, facts: None };
    view(Screen::Settings, &menu, &Report::default(), false, &Colors::LIGHT, glide, &measure)
}

fn fills(view: &View) -> Vec<(Area, u32)> {
    let fill = |shape: &Shape| match shape {
        Shape::Fill { area, color, .. } => Some((*area, *color)),
        _ => None,
    };
    view.shapes.iter().filter_map(fill).collect()
}

/// How much of a text can be seen, from 0 to 1.
fn strength(view: &View, wanted: &str) -> Option<f32> {
    view.shapes.iter().find_map(|shape| match shape {
        Shape::Text { text, color, .. } if text == wanted => Some((color >> 24) as f32 / 255.0),
        _ => None,
    })
}

#[test]
fn batteries_fill_up_when_the_panel_opens() {
    let mut panel = Moving::new();
    let all = [mouse(), pods(level(70), level(40), level(100))];
    let mut widths = |ms| -> Vec<f32> {
        let view = panel.at(ms, |glide| moving_devices(&all, &[], &[], glide));
        assert!(texts(&view).contains(&"G502 X PLUS|82%".to_string()), "the number is always right");
        bars(&view, &Colors::LIGHT).into_iter().map(|(width, _)| width).collect()
    };
    let still: Vec<f32> = bars(&devices(&all, &[]), &Colors::LIGHT).into_iter().map(|(width, _)| width).collect();

    assert_eq!(widths(0), [6.0; 4]);
    let middle = widths(100);
    assert!(middle.iter().zip(&still).all(|(width, full)| *width > 6.0 && width < full), "{middle:?} of {still:?}");
    assert_eq!(widths(450), still);
}

#[test]
fn a_row_shrinks_when_its_device_is_hidden() {
    let all = [mouse(), device(Kind::Keyboard, "G915 TKL", level(60))];
    let hours = [("G502 X PLUS", 21.4)];
    let mut panel = Moving::new();
    let open = panel.at(0, |glide| moving_devices(&all, &[], &hours, glide));
    assert_eq!((strength(&open, "About 20 h left"), strength(&open, "Not on the keyboard")), (Some(1.0), None));

    let mut hidden = |ms| panel.at(ms, |glide| moving_devices(&all, &["G502 X PLUS"], &hours, glide));
    let heights: Vec<f32> = (1000..=1200).step_by(10).map(|ms| hidden(ms).height).collect();
    assert_eq!(heights[0], open.height);
    assert_eq!(heights[20], open.height - 18.0);
    let steps: Vec<f32> = heights.windows(2).map(|two| two[0] - two[1]).collect();
    assert!(steps.iter().all(|step| (0.0..3.0).contains(step)), "{steps:?}");

    // What goes and what comes are both there for a moment.
    let mut shown = |ms| panel.at(ms, |glide| moving_devices(&all, &[], &hours, glide));
    shown(2000);
    let middle = shown(2040);
    for text in ["About 20 h left", "Not on the keyboard"] {
        let strength = strength(&middle, text);
        assert!(strength.is_some_and(|strength| (0.05..0.95).contains(&strength)), "{text}: {strength:?}");
    }
}

#[test]
fn the_knob_of_a_switch_glides() {
    let mut panel = Moving::new();
    let mut knob = |ms, notify_when_full| {
        let settings = Settings { notify_when_full, ..Settings::default() };
        let fills = fills(&panel.at(ms, |glide| moving_settings(settings, glide)));
        let at = fills.iter().position(|(area, _)| (area.width, area.height) == (40.0, 20.0)).unwrap();
        (fills[at + 1].0.x - fills[at].0.x, fills[at].1)
    };
    assert_eq!(knob(0, true), (24.0, Colors::LIGHT.ok));
    assert_eq!(knob(1000, false), (24.0, Colors::LIGHT.ok));
    let (x, color) = knob(1040, false);
    assert!((5.0..23.0).contains(&x), "{x}");
    assert!(color != Colors::LIGHT.ok && color != Colors::LIGHT.control, "{color:x}");
    assert_eq!(knob(1200, false), (4.0, Colors::LIGHT.control));
}

#[test]
fn what_is_chosen_glides_to_the_next_choice() {
    let mut panel = Moving::new();
    let mut green = |ms, page_seconds| {
        let settings = Settings { page_seconds, ..Settings::default() };
        let view = panel.at(ms, |glide| moving_settings(settings, glide));
        let boxes: Vec<Area> =
            fills(&view).into_iter().filter(|(area, _)| area.height == 30.0).map(|(area, _)| area).collect();
        assert_eq!(boxes.len(), 3, "one for each setting");
        boxes[0].x
    };
    let (first, third) = (green(0, 3), Moving::new().at(0, |glide| {
        moving_settings(Settings { page_seconds: 10, ..Settings::default() }, glide)
    }));
    let third = fills(&third).into_iter().find(|(area, _)| area.height == 30.0).unwrap().0.x;
    assert_eq!(green(1000, 10), first);
    let middle = green(1040, 10);
    assert!(first < middle && middle < third, "{first} {middle} {third}");
    assert_eq!(green(1200, 10), third);
}

#[test]
fn the_refresh_icon_turns_around_once() {
    let mut panel = Moving::new();
    let click = panel.start + Duration::from_millis(1000);
    let turn = |panel: &mut Moving, ms| {
        let view = panel.at(ms, |glide| moving_devices(&[mouse()], &[], &[], glide));
        let turn = view.shapes.iter().find_map(|shape| match shape {
            Shape::Icon { icon: Icon::Refresh, turn, .. } => Some(*turn),
            _ => None,
        });
        turn.unwrap()
    };
    assert_eq!(turn(&mut panel, 0), 1.0, "which looks the same as 0");

    panel.glide.again(Thing::Refresh, click, Duration::from_millis(600));

    assert_eq!(turn(&mut panel, 1000), 0.0);
    assert!((0.1..0.9).contains(&turn(&mut panel, 1100)));
    assert_eq!(turn(&mut panel, 1600), 1.0);
}

/// Windows would go on drawing forever.
#[test]
fn devices_with_the_same_name_come_to_rest() {
    let all = [device(Kind::Mouse, "G PRO", level(20)), device(Kind::Mouse, "G PRO", level(90))];
    let mut panel = Moving::new();
    for ms in [0, 200, 400, 600] {
        panel.at(ms, |glide| moving_devices(&all, &[], &[], glide));
    }
    assert!(!panel.glide.is_moving());
}

#[test]
fn a_light_runs_along_batteries_that_charge() {
    let all = [
        device(Kind::Mouse, "A", charging(50)),
        device(Kind::Keyboard, "B", level(50)),
        device(Kind::Headset, "C", charging(50)),
        pods(level(50), charging(100), level(50)),
    ];
    let shown = devices(&all, &["C"]);
    let bars: Vec<Area> = fills(&shown).into_iter().map(|(area, _)| area).filter(|area| area.height == 6.0).collect();
    let at = |area: &Area| (area.x, area.y, area.width);
    let lights: Vec<_> = shown.lights.iter().map(at).collect();
    assert_eq!(lights.len(), 2, "not for B, and C is hidden");
    assert!(lights.iter().all(|light| bars.iter().any(|bar| at(bar) == *light)), "on the full part of the bar");
    assert_eq!(settings(Settings::default(), true).lights, []);

    // It would shine through a battery that is on its way out.
    let mut panel = Moving::new();
    panel.at(0, |glide| moving_devices(&all[..1], &[], &[], glide));
    assert_eq!(panel.at(1000, |glide| moving_devices(&all[..1], &["A"], &[], glide)).lights.len(), 1);
    assert_eq!(panel.at(1040, |glide| moving_devices(&all[..1], &["A"], &[], glide)).lights, []);
}

/// After every change the panel is the same as one that opened with it.
#[test]
fn ends_up_where_it_belongs() {
    let [a, b] = [mouse(), device(Kind::Keyboard, "G915 TKL", level(60))];
    let pods = pods(level(70), charging(80), level(100));
    let hours: &[(&str, f64)] = &[("G502 X PLUS", 21.4), ("AirPods", 3.1)];
    let plugged = Entry { level: charging(83), ..a.clone() };
    type State<'a> = (Vec<Entry>, &'a [&'a str], &'a [(&'a str, f64)]);
    let states: Vec<State> = vec![
        (vec![a.clone(), b.clone(), pods.clone()], &[], &[]),
        (vec![a.clone(), b.clone(), pods.clone()], &[], hours),
        (vec![a.clone(), b.clone(), pods.clone()], &["AirPods", "G915 TKL"], hours),
        (vec![plugged, b.clone(), pods.clone()], &["G915 TKL"], &hours[1..]),
        (vec![b.clone(), pods.clone()], &[], hours),
        (vec![], &[], &[]),
        (vec![a, b, pods], &["G502 X PLUS"], hours),
    ];
    let mut panel = Moving::new();
    for (index, (all, hidden, hours)) in states.iter().enumerate() {
        let start = 1000 * index as u64;
        for ms in [0, 16, 33, 100, 450] {
            let shown = panel.at(start + ms, |glide| moving_devices(all, hidden, hours, glide));
            if ms == 450 {
                let still = moving_devices(all, hidden, hours, &mut still());
                assert_eq!(format!("{shown:?}"), format!("{still:?}"), "state {index}");
            }
        }
        assert!(!panel.glide.is_moving(), "state {index}");
    }
}

/// Then its picture can be used again, instead of drawing all of it for every step.
#[test]
fn a_page_stays_the_same_while_it_only_moves_as_a_whole() {
    let all = [mouse()];
    let mut panel = Moving::new();
    panel.at(0, |glide| moving_devices(&all, &[], &[], glide));
    let still = panel.at(1000, |glide| moving_devices(&all, &[], &[], glide));

    let click = panel.start + Duration::from_millis(1000);
    for thing in [Thing::Panel, Thing::Page] {
        panel.glide.again(thing, click, Duration::from_millis(200));
    }
    assert_eq!(panel.at(1050, |glide| moving_devices(&all, &[], &[], glide)), still);

    panel.glide.again(Thing::Refresh, click, Duration::from_millis(200));
    assert_ne!(panel.at(1050, |glide| moving_devices(&all, &[], &[], glide)), still, "the icon of the button turns");
}
