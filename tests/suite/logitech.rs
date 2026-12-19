use crate::{charging, hex, level};
use battery_hud::hidpp::{self, Reply};
use battery_hud::logitech::{LogitechReader, OnReport, Transport};
use battery_hud::mice::{Moved, Source};
use battery_hud::model::{DeviceId, DeviceStatus, Kind, Level};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Script = fn(&[u8]) -> Option<Vec<u8>>;

/// Everything the fake receivers and the test share.
#[derive(Default)]
struct World {
    /// One script per connected receiver: payload bytes, an error, or silence (None).
    connected: Mutex<Vec<Script>>,
    requests: Mutex<Vec<(usize, Vec<u8>)>>,
    listeners: Mutex<Vec<OnReport>>,
    opened: AtomicUsize,
    closed: AtomicUsize,
    changes: AtomicUsize,
}

struct FakeTransport {
    world: Arc<World>,
    index: usize,
}

impl Transport for FakeTransport {
    fn product(&self) -> u16 {
        product(self.index)
    }

    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, _: Duration) -> Option<Vec<u8>> {
        self.world.requests.lock().unwrap().push((self.index, report.to_vec()));
        let script = *self.world.connected.lock().unwrap().get(self.index)?;
        let reply = script(report);
        assert!(reply.iter().all(|r| is_reply(r)));
        reply
    }

    fn listen(&self, on_report: OnReport) {
        self.world.listeners.lock().unwrap().push(on_report);
    }
}

impl Drop for FakeTransport {
    fn drop(&mut self) {
        self.world.closed.fetch_add(1, SeqCst);
    }
}

impl World {
    fn connect(&self, scripts: &[Script]) {
        *self.connected.lock().unwrap() = scripts.to_vec();
    }

    fn lookups(&self, feature: u16) -> usize {
        self.requests.lock().unwrap().iter().filter(|(_, r)| is_lookup(r, feature)).count()
    }

    fn open_now(&self) -> usize {
        self.opened.load(SeqCst) - self.closed.load(SeqCst)
    }

    fn send(&self, report: &[u8]) {
        for listener in self.listeners.lock().unwrap().iter() {
            listener(report);
        }
    }
}

/// Each fake receiver is another model.
fn product(index: usize) -> u16 {
    0xC500 + index as u16
}

fn used(index: usize) -> DeviceId {
    DeviceId::Usb { maker: 0x046D, product: product(index) }
}

fn setup(scripts: &[Script]) -> (Arc<World>, LogitechReader) {
    setup_for(Kind::Mouse, scripts)
}

fn setup_for(kind: Kind, scripts: &[Script]) -> (Arc<World>, LogitechReader) {
    let world = Arc::new(World::default());
    world.connect(scripts);
    let (open, change) = (world.clone(), world.clone());
    let reader = LogitechReader::new(
        kind,
        move || {
            let count = open.connected.lock().unwrap().len();
            open.opened.fetch_add(count, SeqCst);
            (0..count)
                .map(|index| Box::new(FakeTransport { world: open.clone(), index }) as Box<dyn Transport>)
                .collect()
        },
        move || { change.changes.fetch_add(1, SeqCst); },
    );
    (world, reader)
}

fn is_lookup(r: &[u8], feature: u16) -> bool {
    r[2] == 0 && r[3] >> 4 == 0 && u16::from_be_bytes([r[4], r[5]]) == feature
}

fn is_call(r: &[u8], feature_index: u8, function: u8) -> bool {
    r[2] == feature_index && r[3] >> 4 == function
}

fn ok(request: &[u8], payload: &[u8]) -> Option<Vec<u8>> {
    let mut report = request[..4].to_vec();
    report.extend(payload);
    report.resize(20, 0);
    Some(report)
}

/// What a receiver answers when the device is not there or not awake.
fn absent(r: &[u8]) -> Option<Vec<u8>> {
    Some(vec![0x10, r[1], 0x8F, r[2], r[3], 0x08, 0x00])
}

/// A mouse on device index 1 with the unified battery feature at index 5, and no name.
fn nameless(r: &[u8]) -> Option<Vec<u8>> {
    match r {
        _ if r[1] != 1 => absent(r),
        _ if is_lookup(r, 0x1004) => ok(r, &[5]),
        _ if is_call(r, 5, 1) => ok(r, &[82, 4, 0, 0]),
        _ => absent(r),
    }
}

/// The same mouse, also reporting a name through feature index 3.
fn g502(r: &[u8]) -> Option<Vec<u8>> {
    match r {
        _ if r[1] == 1 && is_lookup(r, 0x0005) => ok(r, &[3]),
        _ if r[1] == 1 && is_call(r, 3, 1) => ok(r, b"G502 X PLUS"),
        _ => nameless(r),
    }
}

fn superlight(r: &[u8]) -> Option<Vec<u8>> {
    match r {
        _ if r[1] == 1 && is_lookup(r, 0x0005) => ok(r, &[3]),
        _ if r[1] == 1 && is_call(r, 3, 1) => ok(r, b"PRO X 2"),
        _ if r[1] == 1 && is_call(r, 5, 1) => ok(r, &[55, 4, 0, 0]),
        _ => nameless(r),
    }
}

/// One receiver with a keyboard on index 1 and a mouse on index 2.
fn keyboard_and_mouse(r: &[u8]) -> Option<Vec<u8>> {
    let keyboard = r[1] == 1;
    match r {
        _ if r[1] > 2 => absent(r),
        _ if is_lookup(r, 0x1004) => ok(r, &[5]),
        _ if is_lookup(r, 0x0005) => ok(r, &[3]),
        _ if is_call(r, 3, 2) => ok(r, &[if keyboard { 0 } else { 3 }]),
        _ if is_call(r, 3, 1) => ok(r, if keyboard { b"G915 TKL" } else { b"G502 X PLUS" }),
        _ if is_call(r, 5, 1) => ok(r, &[if keyboard { 60 } else { 82 }, 4, 0, 0]),
        _ => absent(r),
    }
}

fn status(level: Level, name: Option<&str>) -> DeviceStatus {
    DeviceStatus { level, name: name.map(String::from) }
}

const G502: Option<&str> = Some("G502 X PLUS");
const SUPERLIGHT: Option<&str> = Some("PRO X 2");

#[test]
fn reads_level_and_name() {
    let (_, mut mouse) = setup(&[g502]);
    assert_eq!(mouse.read(), status(level(82), G502));
}

#[test]
fn later_reads_only_ask_for_the_level() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.requests.lock().unwrap().clear();
    assert_eq!(mouse.read(), status(level(82), G502));
    assert_eq!(world.requests.lock().unwrap().len(), 1);
}

#[test]
fn falls_back_to_the_voltage_feature() {
    let (_, mut mouse) = setup(&[|r| match r {
        _ if is_lookup(r, 0x1004) => ok(r, &[0]),
        _ if is_lookup(r, 0x1001) => ok(r, &[6]),
        _ if is_call(r, 6, 0) => ok(r, &[0x0E, 0xE3, 0x00]),
        _ => absent(r),
    }]);
    assert_eq!(mouse.read().level, level(50));
}

/// Office mice and keyboards from before about 2020.
#[test]
fn falls_back_to_the_older_battery_feature() {
    let (_, mut mouse) = setup(&[|r| match r {
        _ if r[1] != 1 => absent(r),
        _ if is_lookup(r, 0x1000) => ok(r, &[4]),
        _ if r[2] == 0 => ok(r, &[0]),
        _ if is_call(r, 4, 0) => ok(r, &[70, 50, 0]),
        _ => absent(r),
    }]);
    assert_eq!(mouse.read().level, level(70));
}

/// Devices from before HID++ 2.0 know no features. They have numbered registers, read with short reports, and
/// the receiver knows their kind (payload byte 7) and name.
fn old_device(r: &[u8], kind: u8, has_percentage: bool) -> Option<Vec<u8>> {
    let error = |code| Some(vec![0x10, r[1], 0x8F, r[2], r[3], code, 0]);
    match *r {
        [0x10, 1, 0x81, 0x0D, ..] if has_percentage => Some(vec![0x10, 1, 0x81, 0x0D, 90, 0, 0x30]),
        [0x10, 1, 0x81, 0x07, ..] => Some(vec![0x10, 1, 0x81, 0x07, 5, 0, 0]),
        [0x10, 1, 0x81, ..] => error(2),
        [0x10, 0xFF, 0x83, 0xB5, 0x20, ..] => Some(hex(&format!("11 FF 83 B5 20 09 08 10 1A 04 00 {kind:02X} 00 00 00 00 00 00 00 00"))),
        [0x10, 0xFF, 0x83, 0xB5, 0x40, ..] => Some(hex("11 FF 83 B5 40 04 4D 37 30 35 00 00 00 00 00 00 00 00 00 00")),
        [0x11, 1, ..] => error(1), // "I do not know this command"
        _ => absent(r),
    }
}

#[test]
fn old_mouse_is_read_through_its_registers() {
    let (_, mut mouse) = setup(&[|r| old_device(r, 2, true)]);
    assert_eq!(mouse.read(), status(level(90), Some("M705")));
    assert_eq!(mouse.read(), status(level(90), Some("M705")));
}

#[test]
fn old_mouse_with_only_a_rough_level_works_too() {
    let (_, mut mouse) = setup(&[|r| old_device(r, 2, false)]);
    assert_eq!(mouse.read(), status(level(60), Some("M705")));
}

#[test]
fn old_keyboard_is_not_a_mouse() {
    let (_, mut mouse) = setup(&[|r| old_device(r, 1, true)]);
    assert_eq!(mouse.read(), status(Level::UNKNOWN, None));
    let (_, mut keyboard) = setup_for(Kind::Keyboard, &[|r| old_device(r, 1, true)]);
    assert_eq!(keyboard.read(), status(level(90), Some("M705")));
}

#[test]
fn no_receiver_means_unknown() {
    let (_, mut mouse) = setup(&[]);
    assert_eq!(mouse.read(), status(Level::UNKNOWN, None));
}

#[test]
fn uses_the_receiver_that_has_a_mouse_and_closes_the_others() {
    let (world, mut mouse) = setup(&[absent, g502]);
    assert_eq!(mouse.read().level, level(82));
    assert_eq!(world.open_now(), 1);
}

#[test]
fn sleeping_mouse_keeps_its_name_and_comes_back() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.connect(&[absent]);
    assert_eq!(mouse.read(), status(Level::UNKNOWN, G502));
    assert_eq!(world.open_now(), 0);
    world.connect(&[g502]);
    assert_eq!(mouse.read(), status(level(82), G502));
}

#[test]
fn plugging_in_the_cable_is_followed_within_one_read() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.connect(&[absent, |r| match r {
        _ if r[1] != 0xFF => absent(r), // a wired mouse answers on index FF
        _ if is_lookup(r, 0x1004) => ok(r, &[5]),
        _ if is_call(r, 5, 1) => ok(r, &[83, 4, 1, 0]),
        _ => absent(r),
    }]);
    assert_eq!(mouse.read().level, charging(83));
}

#[test]
fn another_mouse_does_not_inherit_the_old_name() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.connect(&[nameless]);
    world.send(&[]); // no effect
    world.connect(&[absent]);
    mouse.read();
    world.connect(&[nameless]);
    assert_eq!(mouse.read(), status(level(82), None));
}

#[test]
fn slow_reply_is_asked_for_twice() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let (_, mut mouse) = setup(&[|r| if ASKED.fetch_add(1, SeqCst) == 0 { None } else { g502(r) }]);
    assert_eq!(mouse.read().level, level(82));
}

/// A late reply to the 0x1004 lookup would look exactly like a reply to the 0x1001 lookup.
#[test]
fn voltage_feature_is_not_looked_up_after_a_timeout() {
    let (world, mut mouse) = setup(&[|r| if is_lookup(r, 0x1004) { None } else { absent(r) }]);
    assert_eq!(mouse.read().level, Level::UNKNOWN);
    assert_eq!(world.lookups(0x1001), 0);
}

#[test]
fn name_is_asked_for_again_after_a_timeout() {
    let (world, mut mouse) = setup(&[|r| if is_lookup(r, 0x0005) { None } else { g502(r) }]);
    assert_eq!(mouse.read(), status(level(82), None));
    world.connect(&[g502]);
    assert_eq!(mouse.read(), status(level(82), G502));
}

#[test]
fn battery_change_is_reported_at_once() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.send(&[0x11, 1, 7, 0, 1, 2, 3]); // some other feature
    assert_eq!(world.changes.load(SeqCst), 0);
    world.send(&[0x11, 1, 5, 0, 82, 8, 1]);
    assert_eq!(world.changes.load(SeqCst), 1);
}

#[test]
fn keyboard_and_mouse_on_one_receiver_are_told_apart() {
    let (_, mut mouse) = setup(&[keyboard_and_mouse]);
    assert_eq!(mouse.read(), status(level(82), G502));
    let (_, mut keyboard) = setup_for(Kind::Keyboard, &[keyboard_and_mouse]);
    assert_eq!(keyboard.read(), status(level(60), Some("G915 TKL")));
}

#[test]
fn mouse_is_never_shown_as_a_keyboard() {
    let (_, mut keyboard) = setup_for(Kind::Keyboard, &[g502, superlight, nameless]);
    assert_eq!(keyboard.read(), status(Level::UNKNOWN, None));
}

/// A mouse that says what it is. Function 2 of its battery feature answers with zeros, as a keyboard does.
fn typed_mouse(r: &[u8]) -> Option<Vec<u8>> {
    match r {
        _ if r[1] != 1 => absent(r),
        _ if is_lookup(r, 0x1004) => ok(r, &[5]),
        _ if is_lookup(r, 0x0005) => ok(r, &[3]),
        _ if is_call(r, 3, 2) => ok(r, &[3]),
        _ if is_call(r, 3, 1) => ok(r, b"G502 X PLUS"),
        _ if is_call(r, 5, 1) => ok(r, &[82, 4, 0, 0]),
        _ => ok(r, &[0]),
    }
}

/// A device that has just woken up: its answers come once more, after the next question.
struct AnswersTwice(Mutex<Option<Vec<u8>>>);

impl Transport for AnswersTwice {
    fn product(&self) -> u16 {
        product(0)
    }

    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, _: Duration) -> Option<Vec<u8>> {
        let answer = typed_mouse(report);
        let late = std::mem::replace(&mut *self.0.lock().unwrap(), answer.clone());
        late.into_iter().chain(answer).find(|report| is_reply(report))
    }

    fn listen(&self, _: OnReport) {}
}

#[test]
fn late_answers_are_not_taken_for_the_next_one() {
    let open = || vec![Box::new(AnswersTwice(Mutex::default())) as Box<dyn Transport>];
    assert_eq!(LogitechReader::new(Kind::Keyboard, open, || {}).read(), status(Level::UNKNOWN, None));
    assert_eq!(LogitechReader::new(Kind::Mouse, open, || {}).read(), status(level(82), G502));
}

/// When another program asks at the same moment, its answer can look exactly like ours.
#[test]
fn answer_to_another_program_does_not_make_a_mouse_a_keyboard() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let (_, mut keyboard) = setup_for(Kind::Keyboard, &[|r| {
        let mixed_up = is_lookup(r, 0x0005) && ASKED.fetch_add(1, SeqCst) == 0;
        if mixed_up { ok(r, &[5]) } else { typed_mouse(r) }
    }]);
    assert_eq!(keyboard.read(), status(Level::UNKNOWN, None));
    assert!(ASKED.load(SeqCst) > 0);
}

#[test]
fn the_mouse_that_moves_is_shown() {
    let (world, mut mouse) = setup(&[g502, superlight]);
    assert_eq!(mouse.read(), status(level(82), G502));

    assert_eq!(mouse.moved(used(1)), Moved::Changed);
    assert_eq!(mouse.read(), status(level(55), SUPERLIGHT));
    assert_eq!(world.open_now(), 1);

    assert_eq!(mouse.moved(used(0)), Moved::Changed);
    assert_eq!(mouse.read(), status(level(82), G502));
}

#[test]
fn moving_the_shown_mouse_asks_nothing() {
    let (world, mut mouse) = setup(&[g502, superlight]);
    mouse.read();
    world.requests.lock().unwrap().clear();
    assert_eq!(mouse.moved(used(0)), Moved::Same);
    assert_eq!(world.requests.lock().unwrap().len(), 0);
}

#[test]
fn mice_without_battery_and_of_other_makers_are_left_to_others() {
    let (world, mut mouse) = setup(&[g502, absent]);
    mouse.read();
    assert_eq!(mouse.moved(used(1)), Moved::Unknown);
    world.requests.lock().unwrap().clear();
    assert_eq!(mouse.moved(DeviceId::Usb { maker: 0x1532, product: product(1) }), Moved::Unknown);
    assert_eq!(mouse.moved(DeviceId::Bluetooth(0xF1A2B3C4D5E6)), Moved::Unknown);
    assert_eq!(world.requests.lock().unwrap().len(), 0);
    assert_eq!(mouse.read(), status(level(82), G502));
}

#[test]
fn mouse_that_is_switched_off_and_on_again_is_shown_when_it_moves() {
    let (world, mut mouse) = setup(&[g502, superlight]);
    mouse.moved(used(1));
    mouse.read();
    world.connect(&[g502, absent]);
    assert_eq!(mouse.read(), status(level(82), G502));
    world.connect(&[g502, superlight]);
    assert_eq!(mouse.moved(used(1)), Moved::Changed);
    assert_eq!(mouse.read(), status(level(55), SUPERLIGHT));
}

#[test]
fn sleeping_mouse_is_found_as_soon_as_it_moves() {
    let (world, mut mouse) = setup(&[g502]);
    mouse.read();
    world.connect(&[absent]);
    mouse.read();
    world.connect(&[g502]);
    assert_eq!(mouse.moved(used(0)), Moved::Changed);
    assert_eq!(mouse.read(), status(level(82), G502));
}

/// After both slept, the one that was used last is looked for first.
#[test]
fn last_used_mouse_comes_first() {
    let (world, mut mouse) = setup(&[g502, superlight]);
    mouse.moved(used(1));
    mouse.read();
    world.connect(&[absent, absent]);
    assert_eq!(mouse.read(), status(Level::UNKNOWN, SUPERLIGHT));
    world.connect(&[g502, superlight]);
    assert_eq!(mouse.read(), status(level(55), SUPERLIGHT));
}

#[test]
fn name_of_the_other_mouse_is_not_kept_when_the_new_one_is_slow() {
    let (_, mut mouse) = setup(&[g502, |r| if is_lookup(r, 0x0005) { None } else { superlight(r) }]);
    mouse.read();
    mouse.moved(used(1));
    assert_eq!(mouse.read(), status(level(55), None));
}

#[test]
fn fake_replies_are_real_replies() {
    let call = hidpp::Call { software: 0x0B, device: 1, feature: 0, function: 0 };
    assert_eq!(call.reply(&absent(&call.request(&[])).unwrap()), Some(Reply::Error(8)));
}
