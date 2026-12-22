use battery_hud::log::{self, LIMIT, Log};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// A folder that is removed after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("battery-hud-log-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join(log::FILE)
    }

    fn log(&self) -> Log {
        Log::new(self.file())
    }

    /// The entries without their time.
    fn entries(&self) -> Vec<String> {
        let text = fs::read_to_string(self.file()).unwrap();
        assert!(text.ends_with("\r\n"), "{text:?}");
        text.lines().map(entry).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Checks that a line starts with something like "2026-12-22 14:03:12  ".
fn entry(line: &str) -> String {
    let (time, entry) = line.split_at(21);
    let shape: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    assert_eq!(shape, "0000-00-00 00:00:00  ", "{line:?}");
    assert!(&time[..4] >= "2026", "{line:?}");
    entry.into()
}

const NOT_NORMAL: &str = "The app did not close normally before this.";

#[test]
fn says_when_the_app_started_and_why_it_closed() {
    let folder = Folder::new("start");
    let log = folder.log();
    log.start("26300");
    log.closed("with Exit");
    let started = concat!("Started version ", env!("CARGO_PKG_VERSION"), " on Windows build 26300");
    assert_eq!(folder.entries(), [started, "Closed with Exit"]);
}

#[test]
fn says_when_the_last_run_did_not_end_normally() {
    let folder = Folder::new("unexpected");
    folder.log().start("1");
    folder.log().write("Keyboard screen: found");
    folder.log().start("2");
    assert_eq!(folder.entries()[2], NOT_NORMAL);
    assert_eq!(folder.entries().len(), 4);
}

#[test]
fn a_normal_end_or_a_crash_needs_no_second_entry() {
    let folder = Folder::new("expected");
    folder.log().start("1");
    folder.log().closed("with Exit");
    folder.log().start("2");
    folder.log().crashed("somewhere");
    folder.log().start("3");
    assert_eq!(folder.entries().iter().filter(|entry| *entry == NOT_NORMAL).count(), 0);
    assert_eq!(folder.entries()[3], "Crashed: somewhere");
}

#[test]
fn stays_small_and_keeps_the_newest_entries() {
    let folder = Folder::new("small");
    let log = folder.log();
    let mut before = 0;
    let mut smallest = LIMIT;
    for number in 0..4000 {
        log.write(&format!("Entry {number}"));
        let size = fs::metadata(folder.file()).unwrap().len();
        assert!(size <= LIMIT);
        if size < before {
            smallest = smallest.min(size);
        }
        before = size;
    }
    let entries = folder.entries(); // every line is whole
    assert_eq!(entries.last().unwrap(), "Entry 3999");
    // Only the older half goes.
    assert!((LIMIT / 3..LIMIT).contains(&smallest), "{smallest}");
}

/// People put this file on GitHub.
#[test]
fn has_no_user_name() {
    let folder = Folder::new("private");
    let home = std::env::var("USERPROFILE").unwrap();
    folder.log().write(&format!("{home}\\Apps\\a.json is not valid, {}\\b too", home.to_uppercase()));
    assert_eq!(folder.entries(), [r"%USERPROFILE%\Apps\a.json is not valid, %USERPROFILE%\b too"]);
}

#[test]
fn an_entry_is_one_short_line() {
    let folder = Folder::new("line");
    folder.log().write("This was not changed.\n\nNo\tspace");
    folder.log().write(&"ä".repeat(5000));
    let entries = folder.entries();
    assert_eq!(entries[0], "This was not changed. No space");
    assert_eq!(entries[1], "ä".repeat(500) + "...");
    assert_eq!(entries.len(), 2);
}

/// Some folders cannot be written to. The app works anyway.
#[test]
fn a_missing_folder_is_no_problem() {
    let log = Log::new(PathBuf::from(r"C:\battery-hud does not exist\log.txt"));
    log.start("1");
    log.write("Nobody reads this");
}

/// Runs `crash` in a process of its own, and returns the log.
fn crash_in(test: &str, how: &str) -> Vec<String> {
    let folder = Folder::new(test);
    let mut child = Command::new(std::env::current_exe().unwrap());
    child.args(["--exact", "log::crash", "--ignored"]).env("CRASH", how).env("CRASH_LOG", folder.file());
    assert!(!child.output().unwrap().status.success());
    folder.entries()
}

#[test]
#[ignore = "started by the tests below"]
fn crash() {
    let (Ok(how), Ok(file)) = (std::env::var("CRASH"), std::env::var("CRASH_LOG")) else { return };
    log::open(PathBuf::from(file), "1");
    match how.as_str() {
        "panic" => panic!("on purpose\nwith two lines"),
        _ => unsafe { std::ptr::without_provenance_mut::<u8>(16).write_volatile(1) },
    }
}

#[test]
fn a_panic_says_where_it_happened() {
    let entries = crash_in("panic", "panic");
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert!(entries[1].starts_with(r"Crashed: tests\suite\log.rs:"), "{entries:?}");
    assert!(entries[1].ends_with(": on purpose with two lines"), "{entries:?}");
}

#[test]
fn a_wrong_memory_access_says_where_it_happened() {
    let entries = crash_in("memory", "memory");
    assert_eq!(entries.len(), 2, "{entries:?}");
    let place = entries[1].strip_prefix("Crashed: error c0000005 in suite-").expect(&entries[1]);
    let (_, offset) = place.split_once(".exe at ").expect(place);
    assert!(u64::from_str_radix(offset, 16).is_ok_and(|offset| offset > 0 && offset < 1 << 28), "{place}");
}
