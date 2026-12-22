use crate::{charging, level};
use battery_hud::display::{Entry, Page};
use battery_hud::model::{Kind, Level};
use battery_hud::picture::{HEIGHT, Picture, STEPS, WIDTH, draw};

fn device(name: &str, level: Level) -> Entry {
    Entry { kind: Kind::Mouse, name: Some(name.into()), level, parts: None }
}

fn pods(left: Level, right: Level, case: Level) -> Entry {
    Entry { kind: Kind::Earbuds, name: Some("AirPods".into()), level: left, parts: Some([left, right, case]) }
}

fn page(entries: &[Entry], number: usize, count: usize) -> Page {
    Page { entries: entries.to_vec(), number, count, low_battery: 20, step: 0 }
}

/// Rows of # and dots, as in the files.
fn rows(picture: &Picture) -> Vec<String> {
    let dot = |x: usize, y: usize| picture[y * WIDTH / 8 + x / 8] & (0x80 >> (x % 8)) != 0;
    (0..HEIGHT).map(|y| (0..WIDTH).map(|x| if dot(x, y) { '#' } else { '.' }).collect()).collect()
}

fn shown(entries: &[Entry]) -> Vec<String> {
    rows(&draw(&page(entries, 0, 1)))
}

/// Whether anything is drawn in these columns and rows.
fn any(rows: &[String], columns: std::ops::Range<usize>, lines: std::ops::Range<usize>) -> bool {
    rows[lines].iter().any(|row| row[columns.clone()].contains('#'))
}

#[track_caller]
fn assert_looks_like(expected: &str, page: Page) {
    let drawn = rows(&draw(&page)).join("\n") + "\n";
    assert!(drawn == expected.replace('\r', ""), "expected\n{expected}\nbut got\n{drawn}");
}

/// The files are the design, dot by dot.
macro_rules! looks_like {
    ($file:literal, $page:expr) => {
        assert_looks_like(include_str!(concat!("../pictures/", $file, ".txt")), $page)
    };
}

#[test]
fn one_device_fills_the_screen() {
    looks_like!("one", page(&[device("G502 X PLUS", level(65))], 0, 1));
    looks_like!("full", page(&[device("PRO X 2", level(100))], 0, 1));
    looks_like!("charging", page(&[device("G502 X PLUS", charging(82))], 0, 1));
}

#[test]
fn two_devices_share_the_screen() {
    looks_like!("two", page(&[device("G502 X PLUS", level(65)), device("PRO X 2", level(91))], 0, 1));
}

#[test]
fn a_low_battery_stands_out() {
    looks_like!("low", page(&[device("G502 X PLUS", level(65)), device("HEADSET", level(9))], 0, 1));
}

#[test]
fn squares_tell_the_page() {
    looks_like!("page1", page(&[device("G502 X PLUS", charging(82)), device("G915 TKL", level(60))], 0, 2));
}

#[test]
fn airpods_show_left_right_and_case() {
    looks_like!("pods", page(&[pods(level(70), level(80), level(100))], 0, 1));
}

#[test]
fn other_cases_look_as_they_did_when_someone_last_checked_them() {
    looks_like!("above", page(&[device("PRO X SUPERLIGHT 2", charging(100))], 0, 1));
    looks_like!("unknown", page(&[device("G502 X PLUS", Level::UNKNOWN), device("PRO X SUPERLIGHT 2", level(100))], 0, 1));
    looks_like!("mouse-and-pods", page(&[device("G502 X PLUS", charging(65)), pods(charging(70), level(8), charging(100))], 0, 1));
    looks_like!("pods-page2", page(&[pods(level(70), level(80), level(100))], 1, 2));
}

#[test]
fn nothing_is_drawn_when_there_is_nothing_to_show() {
    assert_eq!(draw(&Page::default()), [0; 640]);
}

/// Whatever the name is, the number stays readable.
#[test]
fn no_name_gets_in_the_way_of_the_number() {
    for name in ["PRO X SUPERLIGHT 2", "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "IIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIII"] {
        for level in [level(5), level(42), charging(42), level(100), charging(100), Level::UNKNOWN] {
            for count in [1, 2] {
                let draw = |name: &str| rows(&draw(&page(&[device(name, level), device("B", level)], 0, count)));
                let (named, other) = (draw(name), draw("B"));
                for y in 0..HEIGHT {
                    assert_eq!(named[y][85..], other[y][85..], "{name} {level:?} {count}");
                }
                assert!(!any(&named, 85..86, 0..20), "{name} {level:?} {count}: no gap before the number");
            }
        }
    }
}

/// "G502 X PLUS" is wider than the space beside a big 100%.
#[test]
fn a_name_that_does_not_fit_beside_the_big_number_goes_above_it() {
    let beside = shown(&[device("G502 X PLUS", level(99))]);
    assert!(any(&beside, 80..128, 7..10));
    let above = shown(&[device("G502 X PLUS", level(100))]);
    assert!(any(&above, 4..65, 2..9), "the name");
    assert!(!any(&above, 0..128, 9..12), "a gap below the name");
    assert!(any(&above, 63..124, 12..14), "the number");
    let whole = shown(&[device("PRO X SUPERLIGHT 2", level(100))]);
    let cut = shown(&[device("PRO X SUPERLIGHT", level(100))]);
    assert_ne!(whole, cut, "the 2 is not visible");
}

#[test]
fn an_unknown_level_shows_dashes_and_an_empty_battery() {
    for entries in [vec![device("A", Level::UNKNOWN)], vec![device("A", Level::UNKNOWN), device("B", level(50))]] {
        let unknown = shown(&entries);
        let row = if entries.len() == 1 { 17 + 9 } else { 2 + 9 + 3 };
        assert_eq!(unknown[row][..8], *"....#...", "the battery is not empty");
        assert!(any(&unknown, 100..125, 0..40), "no dashes");
    }
}

/// Or it would look like an unknown one.
#[test]
fn an_almost_empty_battery_still_has_some_charge() {
    for percent in [0, 1] {
        assert_eq!(shown(&[device("A", level(percent))])[17 + 9][..8], *"....#.#.", "{percent}% alone");
        let two = shown(&[device("A", level(percent)), device("B", level(50))]);
        assert_eq!(two[2 + 9 + 3][..8], *"....#.#.", "{percent}% in a row");
    }
}

/// While the battery is not half full, the bolt is not cut out of the charge but drawn beside it.
#[test]
fn the_bolt_shows_at_every_level() {
    for percent in 1..=100 {
        let (charged, not) = (shown(&[device("A", charging(percent))]), shown(&[device("A", level(percent))]));
        let bolt: Vec<_> = (20..30).map(|y| charged[y][24..31].to_string()).collect();
        let plain: Vec<_> = (20..30).map(|y| not[y][24..31].to_string()).collect();
        let changed = |x: usize, y: usize| bolt[y].as_bytes()[x] != plain[y].as_bytes()[x];
        for (y, row) in ["....##.", "...##..", "..##...", ".###...", "#######", "...###.", "...##..", "..##...", ".##....", ".#....."].iter().enumerate() {
            for (x, dot) in row.bytes().enumerate() {
                assert_eq!(changed(x, y), dot == b'#', "{percent}%: dot {x},{y}");
            }
        }
    }
}

#[test]
fn a_mouse_and_airpods_fit_on_one_page() {
    let both = shown(&[device("G502 X PLUS", level(65)), pods(level(70), level(8), charging(100))]);
    let alone = shown(&[device("G502 X PLUS", level(65)), device("B", level(1))]);
    assert_eq!(both[..20], alone[..20]);
    for column in [4..38, 46..80, 88..124] {
        assert!(any(&both, column.clone(), 22..29) && any(&both, column, 31..38));
    }
    assert!(!any(&both, 0..128, 39..40));
}

#[test]
fn airpods_leave_room_for_the_squares() {
    let pods = pods(charging(100), charging(100), charging(100));
    for entries in [vec![pods.clone()], vec![device("A", level(5)), pods]] {
        let drawn = rows(&draw(&page(&entries, 0, 2)));
        assert!(!any(&drawn, 122..124, 0..40));
        assert!(any(&drawn, 124..127, 15..24));
    }
}

#[test]
fn a_low_airpod_stands_out_but_not_a_low_case() {
    let drawn = |left, case| shown(&[pods(level(left), level(80), level(case))]);
    let (low, case) = (drawn(20, 100), drawn(70, 9));
    assert!(low[26][22..38].contains("####"), "the number has no box");
    assert!(!any(&case, 0..128, 26..27), "the case is not what runs out");
}

#[test]
fn there_is_a_square_for_every_page() {
    let squares = |number, count| {
        let drawn = rows(&draw(&page(&[device("A", level(50))], number, count)));
        let full: Vec<bool> = (0..HEIGHT - 2)
            .filter(|y| (*y == 0 || !drawn[y - 1][124..127].contains('#')) && drawn[*y][124..127].contains('#'))
            .map(|y| drawn[y + 1][124..127] == *"###")
            .collect();
        full
    };
    assert_eq!(squares(0, 1), [false; 0]);
    assert_eq!(squares(0, 3), [true, false, false]);
    assert_eq!(squares(2, 3), [false, false, true]);
    assert_eq!(squares(6, 9), [false, false, false, false, false, false, true, false, false]);
}

/// The names of Bluetooth devices can be anything.
#[test]
fn letters_that_the_screen_does_not_have_are_replaced_or_left_out() {
    let name = |name: &str| shown(&[device(name, level(50))]);
    assert_eq!(name("Müse"), name("MUSE"));
    assert_eq!(name("MX 小米 3"), name("MX 3"));
    assert_eq!(name("小米"), name("MOUSE"));
    let missing: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-+./&():'_".chars()
        .filter(|letter| name(&format!("A{letter}A")) == name("AA"))
        .collect();
    assert_eq!(missing, []);
}

/// Every kind of page, with all that can be close to an edge.
fn all_pages() -> Vec<Page> {
    let long = |level| device("A NAME THAT IS MUCH TOO LONG FOR THE SCREEN", level);
    let levels: Vec<Level> =
        [1, 9, 10, 11, 18, 20, 65, 88, 100].into_iter().flat_map(|n| [level(n), charging(n)]).chain([Level::UNKNOWN]).collect();
    let mut pages = Vec::new();
    for (number, count) in [(0, 1), (0, 2), (1, 2), (8, 9)] {
        for level in &levels {
            for entry in [device("G502 X PLUS", *level), long(*level), pods(*level, *level, *level)] {
                pages.push(page(std::slice::from_ref(&entry), number, count));
                pages.push(page(&[entry.clone(), entry], number, count));
            }
        }
    }
    pages
}

/// The dots of an OLED get weaker when they are always on, so the picture walks around a little.
#[test]
fn the_picture_moves_without_losing_a_dot() {
    let lit = |page: &Page| draw(page).iter().map(|byte| byte.count_ones()).sum::<u32>();
    for page in all_pages() {
        for step in 0..STEPS {
            let moved = Page { step, ..page.clone() };
            assert_eq!(lit(&moved), lit(&page), "step {step} of {page:?}");
        }
    }
}

/// Where the first dot of a picture is.
fn corner(step: usize) -> (i32, i32) {
    let rows = rows(&draw(&Page { step, ..page(&[device("G502 X PLUS", level(65))], 0, 1) }));
    let left = rows.iter().filter_map(|row| row.find('#')).min().unwrap();
    (left as i32, rows.iter().position(|row| row.contains('#')).unwrap() as i32)
}

/// Nobody should notice it.
#[test]
fn the_picture_moves_by_one_dot_at_a_time() {
    let places: Vec<(i32, i32)> = (0..STEPS).map(corner).collect();
    for (at, place) in places.iter().enumerate() {
        let (x, y) = places[(at + 1) % STEPS];
        assert_eq!((x - place.0).abs() + (y - place.1).abs(), 1, "after step {at}");
        assert!(!places[..at].contains(place), "step {at} is somewhere new");
    }
    assert_eq!(corner(STEPS), corner(0));
    let columns = places.iter().map(|place| place.0);
    assert!(columns.clone().max().unwrap() - columns.min().unwrap() >= 4, "further than a line is thick");
}
