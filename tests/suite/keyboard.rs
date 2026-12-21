use battery_hud::keyboard::{Screen, format, picture};
use battery_hud::updater::Display;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Notes every call, so that the order can be checked too.
struct Fake {
    name: &'static str,
    works: Arc<Mutex<bool>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl Display for Fake {
    fn show(&mut self, lines: &[String; 2]) -> bool {
        self.calls.lock().unwrap().push(format!("{} {}", self.name, lines[0]));
        *self.works.lock().unwrap()
    }

    fn release(&mut self) {
        self.calls.lock().unwrap().push(format!("{} released", self.name));
    }
}

struct World {
    gg: Arc<Mutex<bool>>,
    keyboard: Arc<Mutex<bool>>,
    calls: Arc<Mutex<Vec<String>>>,
    screen: Screen<Fake, Fake>,
}

impl World {
    fn new(gg: bool, retry: Duration) -> Self {
        let (gg, keyboard, calls) = (Arc::new(Mutex::new(gg)), Arc::new(Mutex::new(true)), Arc::default());
        let fake = |name, works: &Arc<Mutex<bool>>| Fake { name, works: works.clone(), calls: Arc::clone(&calls) };
        let screen = Screen::new(fake("gg", &gg), fake("keyboard", &keyboard), retry);
        Self { gg, keyboard, calls, screen }
    }

    fn show(&mut self, text: &str) -> (bool, Vec<String>) {
        let reached = self.screen.show(&[text.into(), String::new()]);
        (reached, std::mem::take(&mut *self.calls.lock().unwrap()))
    }
}

const NEVER: Duration = Duration::from_secs(3600);

/// Two programs drawing on one screen would overwrite each other.
#[test]
fn the_keyboard_is_left_to_gg_while_gg_runs() {
    let mut world = World::new(true, NEVER);
    assert_eq!(world.show("A"), (true, vec!["gg A".into()]));
}

#[test]
fn draws_directly_without_gg_and_does_not_keep_asking_for_it() {
    let mut world = World::new(false, NEVER);
    assert_eq!(world.show("A"), (true, vec!["gg A".into(), "keyboard A".into()]));
    assert_eq!(world.show("B"), (true, vec!["keyboard B".into()]));
}

/// Asking GG can take a second, so the keyboard comes first.
#[test]
fn goes_back_to_gg_once_it_runs_again() {
    let mut world = World::new(false, Duration::ZERO);
    world.show("A");
    assert_eq!(world.show("B"), (true, vec!["keyboard B".into(), "gg B".into()]));
    *world.gg.lock().unwrap() = true;
    assert_eq!(world.show("C"), (true, vec!["keyboard C".into(), "gg C".into(), "keyboard released".into()]));
    assert_eq!(world.show("D"), (true, vec!["gg D".into()]));
}

/// On a keyboard that only GG can draw on, waiting would just leave the screen empty.
#[test]
fn keeps_asking_for_gg_while_the_keyboard_cannot_be_reached() {
    let mut world = World::new(false, NEVER);
    *world.keyboard.lock().unwrap() = false;
    world.show("A");
    *world.gg.lock().unwrap() = true;
    assert!(world.show("B").0);
}

#[test]
fn says_when_nothing_can_be_reached() {
    let mut world = World::new(false, NEVER);
    *world.keyboard.lock().unwrap() = false;
    assert!(!world.show("A").0);
}

fn path(id: &str) -> String {
    format!(r"\\?\HID#{id}#8&1a2b3c&0&0000#{{4d1e55b2-f16f-11cf-88cb-001111000030}}")
}

#[test]
fn only_known_keyboards_are_drawn_on() {
    let is_screen = |id: &str| format(&path(id)).is_some();
    assert!(is_screen("VID_1038&PID_161C&MI_01"));
    assert!(is_screen("vid_1038&pid_1610&mi_01"));
    assert!(!is_screen("VID_1038&PID_161C&MI_00&Col01")); // its keys
    assert!(!is_screen("VID_1038&PID_1640&MI_01")); // nobody is sure yet how this one wants its pictures
    assert!(!is_screen("VID_046D&PID_161C&MI_01"));
}

fn rows(lines: [&str; 2]) -> Vec<usize> {
    let picture = picture(&lines.map(String::from));
    (0..40).filter(|row| picture[row * 16..][..16].iter().any(|byte| *byte != 0)).collect()
}

#[test]
fn lines_are_drawn_in_their_own_half() {
    assert!(rows(["", ""]).is_empty());
    let (top, bottom) = (rows(["G502 X PLUS 84%", ""]), rows(["", "G502 X PLUS 84%"]));
    assert!(top.len() >= 8 && top.iter().all(|row| *row < 20), "{top:?}");
    assert!(bottom.len() >= 8 && bottom.iter().all(|row| *row >= 20), "{bottom:?}");
}

#[test]
fn the_longest_line_fits() {
    let draw = |text: &str| picture(&[text.into(), String::new()]);
    assert_ne!(draw("G502 X PLUS 100%+"), draw("G502 X PLUS 100%"), "the plus is not visible");
    assert_ne!(draw("L100+ R100+ C100+"), draw("L100+ R100+ C100"), "the plus is not visible");
}

#[test]
fn report_has_the_command_before_the_picture() {
    let report = format(&path("VID_1038&PID_161C&MI_01")).unwrap().report(&[0xAB; 640]);
    assert_eq!(report.len(), 643);
    assert_eq!(report[..3], [0, 0x61, 0xAB]);
    assert_eq!(report[640..], [0xAB, 0xAB, 0]);
}

/// It accepts the older command too, but then shows nothing.
#[test]
fn apex_pro_tkl_2023_gets_its_own_command_and_length() {
    let format = format(&path("VID_1038&PID_1628&MI_01")).expect("not known as a screen");
    let report = format.report(&[0xAB; 640]);
    assert_eq!(report.len(), 645);
    assert_eq!(report[..4], [0, 0x1F, 0x81, 0xAB]);
    assert_eq!(report[642..], [0xAB, 0, 0]);
}
