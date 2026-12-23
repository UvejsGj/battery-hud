use crate::{charging, level};
use battery_hud::battery_life::{BatteryLife, Life, rounded, text};
use battery_hud::display::Entry;
use battery_hud::history::Clock;
use battery_hud::model::{Kind, Level};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn entry(name: &str, level: Level) -> Entry {
    Entry { kind: Kind::Mouse, name: Some(name.into()), level, parts: None }
}

/// A PC with one mouse, whose battery is looked at every 30 seconds.
struct Pc {
    life: BatteryLife,
    now: Instant,
    /// In seconds since 1970.
    time: u64,
    mouse: Life,
    hours: Option<f64>,
}

impl Pc {
    fn new(life: BatteryLife) -> Self {
        Self { life, now: Instant::now(), time: 1_798_041_600, mouse: Life::default(), hours: None }
    }

    /// The mouse has this level for some minutes.
    fn has(&mut self, level: Level, minutes: u64) -> &mut Self {
        for _ in 0..minutes * 2 {
            self.mouse = self.life.watch(&[entry("G502", level)], self.now, self.time).remove("G502").unwrap();
            self.hours = self.mouse.left;
            self.now += Duration::from_secs(30);
            self.time += 30;
        }
        self
    }

    /// Every percent in `levels` lasts this long.
    fn drains(&mut self, levels: std::ops::RangeInclusive<u8>, minutes: u64) -> &mut Self {
        for percent in levels.rev() {
            self.has(level(percent), minutes);
        }
        self
    }

    /// The PC sleeps, or the app does not run.
    fn is_off(&mut self, minutes: u64) -> &mut Self {
        self.now += Duration::from_secs(60 * minutes);
        self.time += 60 * minutes;
        self
    }

    /// The hours that are left when the mouse has this level now.
    #[track_caller]
    fn expect(&mut self, percent: u8, hours: f64) {
        self.has(level(percent), 1);
        let found = self.hours.expect("the hours are not known");
        assert!((found - hours).abs() < hours * 0.03, "{found} instead of {hours}");
    }

    #[track_caller]
    fn expect_nothing(&mut self, percent: u8) {
        self.has(level(percent), 1);
        assert_eq!(self.hours, None);
    }
}

fn pc() -> Pc {
    Pc::new(BatteryLife::default())
}

/// A folder for the file, which does not exist yet.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("battery-hud-life-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("battery-life.json")
    }

    /// The app starts.
    fn open(&self) -> BatteryLife {
        BatteryLife::open(self.file())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn hours_come_from_how_fast_the_battery_gets_empty() {
    pc().drains(51..=60, 30).expect(50, 25.0);
    pc().drains(51..=60, 6).expect(50, 5.0);
}

/// Nobody knows how long it had the first level before, so that one does not count.
#[test]
fn a_wrong_number_is_worse_than_none() {
    let mut pc = pc();
    pc.has(level(60), 3).drains(57..=59, 30);
    assert_eq!(pc.hours, None);
    pc.expect(56, 28.0);
}

/// The level can drop quickly at first, for example right after charging.
#[test]
fn a_few_quick_drops_are_not_enough() {
    pc().drains(96..=100, 1).expect_nothing(95);
}

#[test]
fn time_asleep_does_not_count() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        pc.has(level(percent), 10).has(Level::UNKNOWN, 45).has(level(percent), 20);
    }
    pc.expect(50, 25.0);
}

/// It can get to the next percent while it dozes off or wakes up.
#[test]
fn a_drop_during_a_short_sleep_counts() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        pc.has(level(percent), 30).has(Level::UNKNOWN, 20);
    }
    pc.expect(50, 25.0);
}

/// Someone may have used it with another PC, or it got empty by itself.
#[test]
fn a_drop_that_nobody_watched_does_not_count() {
    let mut pc = pc();
    pc.drains(51..=60, 30).is_off(600).drains(36..=40, 30).expect(35, 17.5);
    pc.has(Level::UNKNOWN, 600).drains(16..=20, 30).expect(15, 7.5);
}

#[test]
fn a_night_without_a_drop_changes_nothing() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        pc.has(level(percent), 10).is_off(600).has(level(percent), 20);
    }
    pc.expect(50, 25.0);
}

#[test]
fn a_battery_that_charges_has_no_hours() {
    let mut pc = pc();
    pc.drains(51..=60, 30).has(charging(50), 1);
    assert_eq!(pc.hours, None);
    pc.has(Level { percent: None, charging: true }, 1);
    assert_eq!(pc.hours, None);
}

/// It also stays at 100% for a while then.
#[test]
fn what_was_learned_is_still_there_after_charging() {
    let mut pc = pc();
    pc.drains(51..=60, 30).has(charging(80), 60).has(level(100), 1);
    pc.expect(100, 50.0);
    pc.has(level(100), 300).drains(96..=99, 30).expect(95, 47.5);
}

#[test]
fn charging_while_the_pc_is_off_is_noticed() {
    let mut pc = pc();
    pc.drains(51..=60, 30).is_off(600).drains(86..=90, 30).expect(85, 42.5);
}

/// Someone puts in new batteries.
#[test]
fn a_battery_that_is_suddenly_fuller_starts_over() {
    let mut pc = pc();
    pc.drains(51..=60, 30).has(level(100), 300).drains(46..=99, 6).expect(45, 4.5);
}

/// A quick charge that the device did not mention. The way back to the level before would look like a very slow percent.
#[test]
fn a_few_more_percent_at_once_start_over() {
    pc().drains(51..=60, 30).has(level(50), 1).has(level(57), 1).drains(49..=56, 30).expect(48, 24.0);
}

#[test]
fn a_little_more_every_time_starts_over_too() {
    let mut pc = pc();
    pc.drains(51..=60, 30).has(level(50), 1).has(level(55), 1).has(level(60), 1).has(level(61), 1);
    pc.drains(49..=60, 30).expect(48, 24.0);
}

#[test]
fn a_short_charge_does_not_make_the_battery_last_longer() {
    pc().drains(51..=60, 30).has(charging(54), 5).drains(49..=54, 30).expect(48, 24.0);
}

#[test]
fn a_charge_between_two_starts_is_noticed() {
    let folder = Folder::new("charged");
    Pc::new(folder.open()).drains(51..=60, 30).has(level(50), 1).life.save();
    Pc::new(folder.open()).drains(49..=58, 30).expect(48, 24.0);
}

/// A battery recovers a little when it is not used.
#[test]
fn levels_that_waver_count_once() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        pc.has(level(percent), 10).has(level(percent + 1), 10).has(level(percent), 5).has(level(percent + 2), 5);
    }
    pc.expect(50, 25.0);
}

/// After a night without use the level can be a little higher. If the app started over then, the way back would look
/// like use.
#[test]
fn a_battery_that_recovers_every_night_does_not_look_empty_sooner() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        pc.has(level(percent), 15).is_off(600).has(level(percent + 3), 5).has(level(percent + 1), 5).has(level(percent), 5);
    }
    pc.expect(50, 25.0);
}

/// Then this mouse needs 2% for an hour of use and a night, but only 1% for the hour.
#[test]
fn a_small_drop_over_night_does_not_count() {
    let mut pc = pc();
    for percent in [60, 58, 56, 54, 52] {
        pc.has(level(percent), 30).has(level(percent - 1), 15).is_off(600).has(level(percent - 2), 15);
    }
    pc.has(level(50), 30).expect(49, 49.0);
}

/// Levels that come from the voltage of the battery can do that.
#[test]
fn levels_may_waver_a_lot_if_they_do_it_slowly() {
    let mut pc = pc();
    for percent in (51..=60).rev() {
        for more in [0, 2, 4, 6, 8, 6, 4, 2] {
            pc.has(level(percent + more), 4);
        }
    }
    pc.expect(50, 26.6);
}

#[test]
fn devices_with_steps_of_ten_need_two_of_them() {
    let mut pc = pc();
    pc.has(level(100), 100).has(level(90), 30);
    assert_eq!(pc.hours, None);
    pc.expect(80, 4.0);
}

/// Some devices only know full, good, low and critical, or four bars. The hours would be far off.
#[test]
fn rough_levels_give_no_hours() {
    pc().has(level(100), 600).has(level(60), 600).has(level(20), 600).expect_nothing(5);
    pc().has(level(100), 600).has(level(75), 600).has(level(50), 600).expect_nothing(25);
}

/// For example after the lights were switched on.
#[test]
fn newer_use_matters_more() {
    let mut pc = pc();
    pc.drains(61..=90, 60).expect(60, 60.0);
    pc.drains(41..=60, 12).has(level(40), 1);
    let hours = pc.hours.unwrap();
    assert!((8.0..=14.0).contains(&hours), "{hours} is too far from 8");
}

#[test]
fn every_device_is_on_its_own() {
    let (mut life, start) = (BatteryLife::default(), Instant::now());
    let mut hours = HashMap::new();
    for minute in 0..=600 {
        let now = start + Duration::from_secs(60 * minute);
        let mouse = entry("mouse", level(60 - (minute / 30) as u8));
        let headset = entry("headset", level(90 - (minute / 10) as u8));
        hours = life.watch(&[mouse, headset], now, 60 * minute);
    }
    let rounded = |name: &str| hours[name].left.unwrap().round();
    assert_eq!((rounded("mouse"), rounded("headset")), (20.0, 5.0));
}

/// Their levels would get mixed up.
#[test]
fn two_devices_with_the_same_name_have_no_hours() {
    let (mut life, start) = (BatteryLife::default(), Instant::now());
    for minute in 0..=300 {
        let now = start + Duration::from_secs(60 * minute);
        let same = level(60 - (minute / 30) as u8);
        assert!(life.watch(&[entry("KEYBOARD", same), entry("KEYBOARD", same)], now, 60 * minute).is_empty());
    }
}

#[test]
fn a_device_that_was_never_found_is_no_device() {
    let nothing = Entry { name: None, ..entry("", Level::UNKNOWN) };
    assert!(BatteryLife::default().watch(&[nothing], Instant::now(), 0).is_empty());
}

#[test]
fn it_remembers_after_a_restart() {
    let folder = Folder::new("restart");
    let mut pc = Pc::new(folder.open());
    pc.drains(51..=60, 30).has(level(50), 1);
    Pc::new(folder.open()).expect(50, 25.0);
}

/// People close the app and switch the PC off more often than the battery drops by a percent.
#[test]
fn a_restart_does_not_lose_a_step() {
    let folder = Folder::new("step");
    for percent in (51..=60).rev() {
        Pc::new(folder.open()).has(level(percent), 15).life.save();
        Pc::new(folder.open()).has(level(percent), 15).has(level(percent - 1), 1).life.save();
    }
    Pc::new(folder.open()).expect(50, 25.0);
}

/// Windows can end the app at any time, and then too much would be missing.
#[test]
fn it_saves_every_few_minutes() {
    let folder = Folder::new("minutes");
    let mut pc = Pc::new(folder.open());
    pc.drains(59..=61, 5).has(level(58), 4);
    let before = fs::read_to_string(folder.file()).unwrap();
    pc.has(level(58), 5);
    assert_ne!(fs::read_to_string(folder.file()).unwrap(), before);
}

#[test]
fn it_leaves_the_file_alone_while_nothing_changes() {
    let folder = Folder::new("alone");
    let mut pc = Pc::new(folder.open());
    pc.drains(58..=60, 5).has(Level::UNKNOWN, 10);
    fs::remove_file(folder.file()).unwrap();
    pc.has(Level::UNKNOWN, 60);
    assert!(!folder.file().exists());
}

#[test]
fn a_broken_file_starts_over() {
    let folder = Folder::new("broken");
    for text in ["", "{", "[1]", r#"{"G502":{"Seconds":"a"}}"#, r#"{"G502":{"Lowest":900}}"#] {
        fs::write(folder.file(), text).unwrap();
        let mut pc = Pc::new(folder.open());
        pc.expect_nothing(60);
        pc.drains(51..=60, 30).expect(50, 25.0);
        Pc::new(folder.open()).expect(50, 25.0);
    }
}

#[test]
fn hours_are_only_as_exact_as_they_can_be() {
    let texts = [
        (0.0, "Less than 1 h left"), (0.9, "Less than 1 h left"), (1.0, "About 1 h left"), (1.6, "About 2 h left"),
        (9.4, "About 9 h left"), (17.7, "About 18 h left"), (19.8, "About 20 h left"), (21.0, "About 20 h left"),
        (23.0, "About 25 h left"), (98.0, "About 100 h left"), (104.0, "About 100 h left"),
        (137.0, "About 140 h left"), (996.0, "About 1000 h left"), (1234.0, "About 1200 h left"),
    ];
    for (hours, expected) in texts {
        assert_eq!(text(hours), expected, "{hours}");
    }
}

/// The page of a device tells this without the word at the end.
#[test]
fn a_full_battery_has_rounded_hours_too() {
    assert_eq!([0.5, 1.6, 87.0, 137.0].map(rounded), ["Less than 1 h", "About 2 h", "About 85 h", "About 140 h"]);
}

#[test]
fn knows_how_long_a_full_battery_lasts() {
    let mut pc = pc();
    pc.has(level(60), 5);
    assert_eq!(pc.mouse.full, None);
    pc.drains(51..=60, 30).has(level(50), 1);
    assert!((pc.mouse.full.unwrap() - 50.0).abs() < 1.5, "{:?}", pc.mouse.full);
    pc.has(charging(50), 5);
    assert_eq!(pc.mouse.left, None);
    assert!(pc.mouse.full.is_some(), "that does not depend on the level");
}

#[test]
fn knows_when_a_battery_was_charged() {
    let folder = Folder::new("when");
    let mut pc = Pc::new(folder.open());
    pc.has(level(40), 60);
    assert_eq!(pc.mouse.charged, None);
    let charged = pc.has(charging(45), 60).time - 30;
    pc.has(level(60), 120);
    assert_eq!(pc.mouse.charged, Some(charged));
    pc.life.save();
    assert_eq!(Pc::new(folder.open()).has(level(60), 1).mouse.charged, Some(charged));
}

/// For example with the cable in another PC.
#[test]
fn a_battery_that_is_much_fuller_was_charged() {
    let mut pc = pc();
    pc.has(level(40), 60).is_off(600);
    let time = pc.time;
    assert_eq!(pc.has(level(90), 10).mouse.charged, Some(time));
}

#[test]
fn a_battery_that_recovers_was_not_charged() {
    assert_eq!(pc().has(level(40), 60).is_off(600).has(level(43), 10).mouse.charged, None);
}

#[test]
fn keeps_the_levels_for_the_chart() {
    let folder = Folder::new("chart");
    let mut pc = Pc::new(folder.open());
    pc.drains(48..=50, 15).has(Level::UNKNOWN, 180).has(charging(60), 1);
    let clock = Clock { now: pc.time, offset: 0 };
    let percents = |life: &Life| -> Vec<Vec<u8>> {
        life.history.lines(clock).iter().map(|line| line.iter().map(|point| point.1).collect()).collect()
    };
    assert_eq!(percents(&pc.mouse), [vec![50, 49, 48, 48], vec![60, 60]]);
    pc.life.save();
    let again = Pc::new(folder.open()).has(Level::UNKNOWN, 1).mouse.clone();
    assert_eq!(percents(&again), percents(&pc.mouse));
}

/// The one from before beta 14 has no levels.
#[test]
fn an_older_file_still_counts() {
    let folder = Folder::new("older");
    let old = r#"{"G502":{"Seconds":18000.0,"Percent":10.0,"Lowest":50,"Last":50,"Since":60.0}}"#;
    fs::write(folder.file(), old).unwrap();
    let mut pc = Pc::new(folder.open());
    pc.expect(50, 25.0);
    assert_eq!(pc.mouse.charged, None);
}
