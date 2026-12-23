use battery_hud::history::{Clock, DAYS, History, STEP};

const DAY: u64 = 24 * 60 * 60;
/// A Wednesday, 2026-12-23 at 16:00 in London.
const NOW: u64 = 1_798_041_600;

/// What the history has for each of these percents, `minutes` apart. The last one is from now.
fn history(percents: &[Option<u8>], minutes: u64) -> History {
    let mut history = History::default();
    for (index, percent) in percents.iter().enumerate() {
        if let Some(percent) = percent {
            history.add(*percent, NOW - minutes * 60 * (percents.len() - 1 - index) as u64);
        }
    }
    history
}

fn london() -> Clock {
    Clock { now: NOW, offset: 0 }
}

/// The lines of the chart as (day, percent), rounded to a hundredth of a day.
fn lines(history: &History, clock: Clock) -> Vec<Vec<(f32, u8)>> {
    let round = |at: f32| (at * 100.0).round() / 100.0;
    history.lines(clock).into_iter().map(|line| line.into_iter().map(|(at, percent)| (round(at), percent)).collect()).collect()
}

/// The chart has seven days, and today is the last one.
#[test]
fn a_level_is_where_its_time_is() {
    assert_eq!(DAYS, 7);
    // 16:00 is two thirds of the seventh day. A level lasts a quarter of an hour.
    assert_eq!(lines(&history(&[Some(50)], 1), london()), [[(6.67, 50), (6.68, 50)]]);
    let mut start = History::default();
    start.add(80, NOW - 16 * 3600 - 6 * DAY);
    assert_eq!(lines(&start, london())[0][0], (0.0, 80), "midnight six days ago");
}

/// At this moment it is already Thursday, 01:00 in Tokyo, and still 10:00 in Chicago.
#[test]
fn days_begin_at_midnight_where_the_pc_is() {
    let now = history(&[Some(50)], 1);
    let at = |hours: i64| lines(&now, Clock { now: NOW, offset: hours * 3600 })[0][0].0;
    assert_eq!((at(9), at(-6)), (6.04, 6.42));
}

#[test]
fn the_last_level_of_a_quarter_hour_counts() {
    let mut history = History::default();
    assert!(history.add(52, NOW), "this one is new");
    assert!(!history.add(51, NOW + STEP / 2));
    assert!(!history.add(50, NOW + STEP - 1));
    assert!(history.add(49, NOW + STEP));
    let line = &history.lines(Clock { now: NOW + STEP, offset: 0 })[0];
    assert_eq!(line.iter().map(|point| point.1).collect::<Vec<_>>(), [50, 49, 49]);
}

/// A level that stays the same needs no points in between.
#[test]
fn lines_have_only_the_points_they_need() {
    let same = history(&[Some(50); 40], 15);
    assert_eq!(same.lines(london())[0].len(), 2);
    let drops = history(&[Some(50), Some(50), Some(50), Some(49), Some(49), Some(49)], 15);
    assert_eq!(drops.lines(london())[0].iter().map(|point| point.1).collect::<Vec<_>>(), [50, 50, 49, 49]);
}

#[test]
fn there_is_a_gap_while_the_pc_was_off() {
    let found = lines(&history(&[Some(50), Some(49), None, None, Some(45), Some(44)], 60), london());
    let percents = |line: &Vec<(f32, u8)>| line.iter().map(|point| point.1).collect::<Vec<_>>();
    assert_eq!(found.iter().map(percents).collect::<Vec<_>>(), [[50, 49, 49], [45, 44, 44]]);
}

/// Mice fall asleep all the time. The chart would look torn.
#[test]
fn two_hours_are_no_gap() {
    let around = |steps: usize| {
        let mut percents = vec![None; steps + 2];
        (percents[0], percents[steps + 1]) = (Some(50), Some(48));
        lines(&history(&percents, 15), london()).len()
    };
    assert_eq!([1, 7, 8, 40].map(around), [1, 1, 2, 2]);
}

/// Otherwise the file would grow forever.
#[test]
fn old_levels_are_forgotten() {
    let mut history = History::default();
    for step in 0..40 * 96 {
        history.add((step % 100) as u8, NOW + step * STEP);
    }
    let now = NOW + 40 * 96 * STEP;
    let json = serde_json::to_string(&history).unwrap();
    assert!(json.len() < 3 * 7 * 96 + 100, "{}", json.len());
    let first = history.lines(Clock { now, offset: 0 })[0][0].0;
    assert!((0.0..0.02).contains(&first), "a whole week is still there: {first}");

    history.add(50, now + 30 * DAY);
    assert_eq!(history.lines(Clock { now: now + 30 * DAY, offset: 0 }).len(), 1);
    assert!(serde_json::to_string(&history).unwrap().len() < 60, "nobody needs a month of nothing");
}

#[test]
fn a_week_without_the_device_leaves_nothing_to_show() {
    let old = history(&[Some(50), Some(49)], 15);
    assert_eq!(old.lines(Clock { now: NOW + 7 * DAY, offset: 0 }), Vec::<Vec<(f32, u8)>>::new());
}

/// The clock of a PC can be wrong until it is online.
#[test]
fn a_clock_that_was_wrong_does_not_stop_it() {
    let mut history = history(&[Some(52), Some(51)], 15);
    history.add(50, NOW + 1000 * DAY);
    history.add(50, NOW + STEP);
    history.add(49, NOW + 2 * STEP);
    let found = history.lines(Clock { now: NOW + 2 * STEP, offset: 0 });
    assert_eq!(found.last().unwrap().iter().map(|point| point.1).collect::<Vec<_>>(), [50, 49, 49]);

    let mut history = self::history(&[Some(52), Some(51), Some(50)], 15);
    history.add(60, NOW - STEP);
    assert_eq!(history.lines(london())[0].iter().map(|point| point.1).collect::<Vec<_>>(), [52, 60, 60], "set back");
}

/// Someone may have edited the file.
#[test]
fn strange_values_do_no_harm() {
    for json in [
        r#"{"End":18446744073709551615,"Levels":[50,null,255]}"#,
        r#"{"End":0,"Levels":[50,50,50]}"#,
        r#"{"End":3,"Levels":[]}"#,
        "{}",
    ] {
        let mut history: History = serde_json::from_str(json).unwrap();
        for offset in [0, i64::MIN / 2, i64::MAX / 2] {
            history.lines(Clock { now: NOW, offset });
            history.lines(Clock { now: 0, offset });
        }
        history.add(50, NOW);
        assert!(!history.lines(london()).is_empty());
        history.add(50, 0);
        history.add(50, u64::MAX);
    }
    let high: History = serde_json::from_str(&format!(r#"{{"End":{},"Levels":[200]}}"#, NOW / STEP)).unwrap();
    assert_eq!(high.lines(london())[0][0].1, 100);
}

#[test]
fn it_is_the_same_after_saving() {
    let history = history(&[Some(50), None, None, Some(45)], 15);
    let json = serde_json::to_string(&history).unwrap();
    assert_eq!(json, format!(r#"{{"End":{},"Levels":[50,null,null,45]}}"#, NOW / STEP));
    assert_eq!(serde_json::from_str::<History>(&json).unwrap(), history);
}

#[test]
fn the_days_have_their_names() {
    assert_eq!(london().days(), ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Today"]);
    let tokyo = Clock { now: NOW, offset: 9 * 3600 };
    assert_eq!(tokyo.days(), ["Fri", "Sat", "Sun", "Mon", "Tue", "Wed", "Today"]);
}

#[test]
fn says_how_long_ago_something_was() {
    let ago = |seconds: u64| london().ago(NOW - seconds);
    assert_eq!(ago(0), "Less than 1 h ago");
    assert_eq!(ago(3599), "Less than 1 h ago");
    assert_eq!(ago(3600), "1 h ago");
    assert_eq!(ago(15 * 3600), "15 h ago");
    assert_eq!(ago(17 * 3600), "Yesterday");
    assert_eq!(ago(40 * 3600 - 1), "Yesterday");
    assert_eq!(ago(40 * 3600 + 1), "2 days ago");
    assert_eq!(ago(30 * DAY), "30 days ago");
    assert_eq!(london().ago(NOW + 100 * DAY), "Less than 1 h ago", "the clock was wrong");
    // Shortly after midnight this is still easier to understand than Yesterday.
    let night = Clock { now: NOW + 9 * 3600, offset: 0 };
    assert_eq!(night.ago(NOW + 7 * 3600), "2 h ago");
}

#[test]
fn knows_what_time_it_is() {
    let clock = Clock::now();
    assert!(clock.now > NOW - 60 * DAY, "{clock:?}");
    assert!(clock.offset.abs() <= 14 * 3600 && clock.offset % 900 == 0, "{clock:?}");
}
