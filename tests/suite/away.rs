use battery_hud::away::Away;
use std::time::Duration;
use windows::Win32::UI::WindowsAndMessaging::*;

const LIMIT: Option<Duration> = Some(minutes(5));

const fn minutes(minutes: u64) -> Duration {
    Duration::from_secs(minutes * 60)
}

#[test]
fn nobody_is_there_after_a_while_without_input() {
    let away = Away::default();
    assert!(!away.is(Duration::ZERO, LIMIT));
    assert!(!away.is(minutes(5) - Duration::from_millis(1), LIMIT));
    assert!(away.is(minutes(5), LIMIT));
}

#[test]
fn a_locked_or_sleeping_pc_does_not_have_to_wait() {
    assert!(Away { locked: true, ..Away::default() }.is(Duration::ZERO, LIMIT));
    assert!(Away { asleep: true, ..Away::default() }.is(Duration::ZERO, LIMIT));
}

#[test]
fn without_a_limit_the_screen_always_stays_on() {
    let away = Away { locked: true, asleep: true };
    assert!(!away.is(minutes(600), None));
    assert_eq!(away.next_look(minutes(600), None), None);
}

/// It would be a waste to look all the time.
#[test]
fn looks_again_when_the_time_is_up() {
    assert_eq!(Away::default().next_look(minutes(2), LIMIT), Some(minutes(3)));
}

#[test]
fn looks_often_while_waiting_for_someone_to_come_back() {
    let next = Away::default().next_look(minutes(7), LIMIT).unwrap();
    assert!(next <= Duration::from_millis(500) && next >= Duration::from_millis(100), "{next:?}");
}

/// Windows says when that is over.
#[test]
fn does_not_look_while_the_pc_is_locked() {
    assert_eq!(Away { locked: true, ..Away::default() }.next_look(minutes(7), LIMIT), None);
    assert_eq!(Away { asleep: true, ..Away::default() }.next_look(minutes(1), LIMIT), None);
}

/// What is known after these messages from Windows.
fn after(messages: &[(u32, u32)]) -> Away {
    let mut away = Away::default();
    for (message, what) in messages {
        away.hear(*message, *what as usize);
    }
    away
}

#[test]
fn windows_says_when_the_pc_is_locked() {
    let (lock, unlock) = ((WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK), (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK));
    assert_eq!(after(&[lock]), Away { locked: true, asleep: false });
    assert_eq!(after(&[lock, unlock]), Away::default());
}

/// It is often locked when it wakes up.
#[test]
fn windows_says_when_the_pc_sleeps() {
    let power = |what| (WM_POWERBROADCAST, what);
    assert_eq!(after(&[power(PBT_APMSUSPEND)]), Away { locked: false, asleep: true });
    assert_eq!(after(&[power(PBT_APMSUSPEND), power(PBT_APMRESUMEAUTOMATIC)]), Away::default());
    let locked = [(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK), power(PBT_APMSUSPEND), power(PBT_APMRESUMEAUTOMATIC)];
    assert_eq!(after(&locked), Away { locked: true, asleep: false });
}

/// The numbers mean something else in other messages.
#[test]
fn other_messages_change_nothing() {
    let others = [
        (WM_POWERBROADCAST, WTS_SESSION_LOCK),
        (WM_WTSSESSION_CHANGE, PBT_APMSUSPEND),
        (WM_TIMER, WTS_SESSION_LOCK),
        (WM_TIMER, PBT_APMSUSPEND),
    ];
    assert_eq!(after(&others), Away::default());
}

/// Nobody pressed a key for a negative time, or since long before the PC was started.
#[test]
fn windows_knows_how_long_nobody_did_anything() {
    let idle = battery_hud::away::idle();
    assert!(idle < Duration::from_secs(60 * 60 * 24 * 40), "{idle:?}");
}

/// Windows counts milliseconds in a number that starts over after 49 days.
#[test]
fn the_clock_may_start_over() {
    assert_eq!(battery_hud::away::since(u32::MAX - 999, 2000), Duration::from_secs(3));
    assert_eq!(battery_hud::away::since(5000, 7000), Duration::from_secs(2));
}

/// A key pressed right now can have a time that the clock has not reached yet.
#[test]
fn input_from_a_moment_ahead_is_from_now() {
    assert_eq!(battery_hud::away::since(5016, 5000), Duration::ZERO);
}
