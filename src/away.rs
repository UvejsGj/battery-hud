//! Finds out whether someone is at the PC. The keyboard screen is off while nobody is, because the dots of an OLED wear
//! out.

use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The window gets WM_TIMER with this number when it is time to look again.
pub const TIMER: usize = 2;
/// How soon the screen is on again when someone comes back.
const LOOK_FOR_INPUT: Duration = Duration::from_millis(250);

/// What Windows said about the PC.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Away {
    pub locked: bool,
    pub asleep: bool,
}

impl Away {
    /// Remembers what a message to the window says, if it is one about this.
    pub fn hear(&mut self, message: u32, what: usize) {
        match (message, what as u32) {
            (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => self.locked = true,
            (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => self.locked = false,
            (WM_POWERBROADCAST, PBT_APMSUSPEND) => self.asleep = true,
            (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => self.asleep = false,
            _ => {}
        }
    }

    /// Whether nobody is there, when nobody has used the mouse or keyboard for `idle`. Without a limit, someone always
    /// is.
    pub fn is(&self, idle: Duration, limit: Option<Duration>) -> bool {
        limit.is_some_and(|limit| self.locked || self.asleep || idle >= limit)
    }

    /// How long to wait before looking again, or None when Windows will say something first.
    pub fn next_look(&self, idle: Duration, limit: Option<Duration>) -> Option<Duration> {
        let limit = limit.filter(|_| !self.locked && !self.asleep)?;
        Some(if idle < limit { limit - idle } else { LOOK_FOR_INPUT })
    }
}

/// Makes Windows tell the window when the PC is locked. It does that for sleep anyway.
pub fn watch(window: HWND) {
    let _ = unsafe { WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) };
}

/// Sets the timer.
pub fn look_again(window: HWND, after: Option<Duration>) {
    match after {
        Some(after) => _ = unsafe { SetTimer(Some(window), TIMER, after.as_millis().min(1 << 30) as u32, None) },
        None => _ = unsafe { KillTimer(Some(window), TIMER) },
    }
}

/// How long nobody has used the mouse or keyboard.
pub fn idle() -> Duration {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    if known { since(last.dwTime, unsafe { GetTickCount() }) } else { Duration::ZERO }
}

/// The time between two values of the clock that Windows uses for this. It starts over after 49 days.
pub fn since(then: u32, now: u32) -> Duration {
    const AHEAD: u32 = 60_000;
    let passed = now.wrapping_sub(then);
    // Input can be a moment ahead of the clock.
    if then.wrapping_sub(now) < AHEAD { Duration::ZERO } else { Duration::from_millis(passed.into()) }
}
