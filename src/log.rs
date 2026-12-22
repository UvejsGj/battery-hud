//! A short text file beside the program that says when the app started, why it closed, and what went wrong. It stays
//! on the PC. People can add it to a report on GitHub, so it has no user name in it.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

pub const FILE: &str = "battery-hud-log.txt";
/// When the file gets larger than this, the older half goes.
pub const LIMIT: u64 = 64 * 1024;
/// In characters.
const LONGEST: usize = 500;
/// The time and two spaces.
const TIME: usize = 21;

const STARTED: &str = "Started ";
const CLOSED: &str = "Closed ";
const CRASHED: &str = "Crashed: ";

pub struct Log {
    file: PathBuf,
    /// The folder with the name of the user.
    home: Option<String>,
    one_at_a_time: Mutex<()>,
}

impl Log {
    pub fn new(file: PathBuf) -> Self {
        let home = std::env::var("USERPROFILE").ok().filter(|home| !home.is_empty());
        Self { file, home, one_at_a_time: Mutex::default() }
    }

    pub fn start(&self, windows_build: &str) {
        let before = fs::read_to_string(&self.file).unwrap_or_default();
        let entries = before.lines().filter_map(|line| line.get(TIME..));
        let ends = |entry: &&str| [STARTED, CLOSED, CRASHED].iter().any(|kind| entry.starts_with(kind));
        if entries.rev().find(ends).is_some_and(|entry| entry.starts_with(STARTED)) {
            self.write("The app did not close normally before this.");
        }
        self.write(&format!("{STARTED}version {} on Windows build {windows_build}", env!("CARGO_PKG_VERSION")));
    }

    pub fn closed(&self, why: &str) {
        self.write(&format!("{CLOSED}{why}"));
    }

    pub fn crashed(&self, place: &str) {
        self.write(&format!("{CRASHED}{place}"));
    }

    /// The app works without a log, so nobody hears about it when this fails.
    pub fn write(&self, text: &str) {
        let line = format!("{}  {}\r\n", now(), self.tidy(text));
        let _lock = self.one_at_a_time.lock().unwrap_or_else(PoisonError::into_inner);
        let size = fs::metadata(&self.file).map_or(0, |file| file.len());
        if size + line.len() as u64 > LIMIT {
            self.forget_older_half();
        }
        let file = OpenOptions::new().append(true).create(true).open(&self.file);
        let _ = file.and_then(|mut file| file.write_all(line.as_bytes()));
    }

    fn forget_older_half(&self) {
        let text = fs::read(&self.file).unwrap_or_default();
        let half = &text[text.len() / 2..];
        let next_line = half.iter().position(|byte| *byte == b'\n').map_or(half.len(), |end| end + 1);
        let _ = fs::write(&self.file, &half[next_line..]);
    }

    /// One line, not too long, and without the name of the user.
    fn tidy(&self, text: &str) -> String {
        let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(home) = &self.home {
            // Windows does not care about upper and lower case in paths.
            while let Some(at) = text.to_ascii_lowercase().find(&home.to_ascii_lowercase()) {
                text.replace_range(at..at + home.len(), "%USERPROFILE%");
            }
        }
        match text.char_indices().nth(LONGEST) {
            Some((end, _)) => format!("{}...", &text[..end]),
            None => text,
        }
    }
}

fn now() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

static LOG: OnceLock<Log> = OnceLock::new();

/// From now on the functions below write to this file, and a crash does too.
pub fn open(file: PathBuf, windows_build: &str) {
    let log = LOG.get_or_init(|| Log::new(file));
    log.start(windows_build);
    std::panic::set_hook(Box::new(|panic| log.crashed(&describe(panic))));
    unsafe { SetUnhandledExceptionFilter(Some(on_exception)) };
}

/// Does nothing before `open`.
pub fn write(text: &str) {
    if let Some(log) = LOG.get() {
        log.write(text);
    }
}

/// None before `open`.
pub fn file() -> Option<&'static Path> {
    LOG.get().map(|log| log.file.as_path())
}

pub fn closed(why: &str) {
    if let Some(log) = LOG.get() {
        log.closed(why);
    }
}

fn describe(panic: &PanicHookInfo) -> String {
    let text = panic.payload_as_str().unwrap_or("no text");
    panic.location().map_or(text.into(), |place| format!("{place}: {text}"))
}

/// For errors that Rust does not notice, such as a wrong memory access in a part of Windows.
unsafe extern "system" fn on_exception(exception: *const EXCEPTION_POINTERS) -> i32 {
    if let Some(record) = unsafe { exception.as_ref().and_then(|exception| exception.ExceptionRecord.as_ref()) }
        && let Some(log) = LOG.get()
    {
        let place = place(record.ExceptionAddress as usize);
        log.crashed(&format!("error {:08x} in {place}", record.ExceptionCode.0));
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// Windows loads programs to other addresses each time, so only the distance from the start of the file says something.
fn place(address: usize) -> String {
    let mut module = HMODULE::default();
    let mut path = [0; 512];
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let length = unsafe {
        if GetModuleHandleExW(flags, PCWSTR(address as _), &mut module).is_err() {
            return "unknown code".into();
        }
        GetModuleFileNameW(Some(module), &mut path) as usize
    };
    let path = String::from_utf16_lossy(&path[..length]);
    let name = Path::new(&path).file_name().map_or("?".into(), |name| name.to_string_lossy());
    format!("{name} at {:x}", address - module.0 as usize)
}
