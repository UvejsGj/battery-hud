use battery_hud::flyout::{Drawing, Look};
use battery_hud::glide::Glide;
use battery_hud::menu::{Action, Menu, Update};
use battery_hud::panel::{Align, Area, Button, Click, Colors, Font, Screen, Shape, View, WIDTH, view};
use battery_hud::settings::Settings;
use battery_hud::updater::Report;
use std::time::Instant;

const FONTS: [Font; 5] = [Font::Title, Font::Strong, Font::Normal, Font::Small, Font::Big];

fn text(text: &str, area: Area, align: Align) -> Shape {
    Shape::Text { text: text.into(), area, font: Font::Normal, color: 0xff00_0000, align, wrap: false }
}

fn view_of(shape: Shape) -> View {
    View { height: 40.0, shapes: vec![shape], buttons: Vec::new(), lights: Vec::new() }
}

/// The columns that differ from the empty panel, from the first to the last one.
fn used_columns(look: &Look, view: &View) -> Option<(usize, usize)> {
    let drawing = look.draw(view, None, None);
    let (pixels, width) = (drawing.pixels(), drawing.width);
    let empty = pixels[0];
    let used = |x: &usize| pixels.iter().skip(*x).step_by(width).any(|pixel| *pixel != empty);
    let columns: Vec<usize> = (0..width).filter(used).collect();
    Some((*columns.first()?, *columns.last()?))
}

#[test]
fn longer_texts_are_wider() {
    let look = Look::new(1.0, false);

    for font in FONTS {
        let short = look.measure("8%", font);
        assert!(short > 5.0, "{font:?} is {short} wide");
        assert!(look.measure("100%", font) > short, "{font:?}");
    }
}

/// The layout is for a screen without scaling, so the widths must be so too.
#[test]
fn texts_are_as_wide_on_any_screen() {
    let small = Look::new(1.0, false).measure("On your keyboard now", Font::Normal);

    for scale in [1.25, 1.5, 1.75, 2.0, 3.0] {
        let width = Look::new(scale, false).measure("On your keyboard now", Font::Normal);
        assert!((width - small).abs() < small * 0.06, "{width} instead of {small} at {scale}");
    }
}

#[test]
fn draws_texts_where_they_belong() {
    let look = Look::new(1.0, false);
    let area = Area { x: 100.0, y: 10.0, width: 100.0, height: 20.0 };

    let (left, end) = used_columns(&look, &view_of(text("HUD", area, Align::Left))).unwrap();
    let (start, right) = used_columns(&look, &view_of(text("HUD", area, Align::Right))).unwrap();
    let (from, to) = used_columns(&look, &view_of(text("HUD", area, Align::Center))).unwrap();

    assert!((100..104).contains(&left) && end < 150, "{left} to {end}");
    assert!(start > 150 && (196..=200).contains(&right), "{start} to {right}");
    assert!((from + to).abs_diff(300) <= 3, "{from} to {to}");
}

#[test]
fn cuts_texts_that_are_too_long() {
    let look = Look::new(1.0, false);
    let area = Area { x: 100.0, y: 10.0, width: 60.0, height: 20.0 };

    let (_, end) = used_columns(&look, &view_of(text("A very long name of a mouse", area, Align::Left))).unwrap();

    assert!(end <= 160, "until {end}");
}

#[test]
fn long_help_goes_on_in_the_next_line() {
    let look = Look::new(1.0, false);
    let area = Area { x: 100.0, y: 0.0, width: 100.0, height: 40.0 };
    let mut shape = text("Switch your mouse on", area, Align::Left);
    if let Shape::Text { wrap, .. } = &mut shape {
        *wrap = true;
    }

    let drawing = look.draw(&view_of(shape), None, None);
    let empty = Colors::LIGHT.panel & 0xff_ffff;
    let lines = drawing.pixels().chunks(drawing.width).map(|line| line.iter().any(|pixel| *pixel != empty));
    let used: Vec<usize> = lines.enumerate().filter_map(|(y, used)| used.then_some(y)).collect();

    assert!(used[0] < 8, "starts at the top, not at {}", used[0]);
    assert!(used[used.len() - 1] > 24, "has two lines, but ends at {}", used[used.len() - 1]);
}

/// A single & would underline the next letter.
#[test]
fn draws_every_character() {
    let look = Look::new(1.0, false);
    let area = Area { x: 100.0, y: 10.0, width: 100.0, height: 20.0 };

    assert!(used_columns(&look, &view_of(text("&", area, Align::Left))).is_some());
}

#[test]
fn the_button_under_the_mouse_stands_out() {
    let look = Look::new(1.0, false);
    let button = Button {
        area: Area { x: 100.0, y: 10.0, width: 32.0, height: 20.0 },
        radius: 0.0,
        click: Click::Open(Screen::Settings),
    };
    let view = View { height: 40.0, shapes: Vec::new(), buttons: vec![button], lights: Vec::new() };
    let click = Click::Open(Screen::Settings);
    let pixel = |hovered, focused, x: usize| look.draw(&view, hovered, focused).pixels()[20 * WIDTH as usize + x];

    let empty = Colors::LIGHT.panel & 0xff_ffff;
    assert_eq!(pixel(None, None, 116), empty);
    assert_ne!(pixel(Some(&click), None, 116), empty);
    assert_eq!(pixel(Some(&click), None, 90), empty);
    // The keyboard puts a ring around it.
    assert_eq!(pixel(None, Some(&click), 116), empty);
    assert_eq!(pixel(None, Some(&click), 99), Colors::LIGHT.text & 0xff_ffff);
}

#[test]
fn the_ring_of_the_keyboard_has_no_gaps() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        let area = Area { x: 100.0, y: 10.0, width: 40.0, height: 20.0 };
        let click = Click::Open(Screen::Settings);
        let view = View { height: 40.0, shapes: Vec::new(), buttons: vec![Button { area, radius: 4.0, click }], lights: Vec::new() };
        let drawing = Look::new(scale, false).draw(&view, None, Some(&view.buttons[0].click));
        let line = &drawing.pixels()[(20.0 * scale) as usize * drawing.width..][..drawing.width];

        let (left, thick) = ((100.0 * scale).round() as usize, (2.0 * scale).round() as usize);
        assert!(line[left - thick..left].iter().all(|pixel| *pixel == Colors::LIGHT.text & 0xff_ffff), "{scale}");
        assert_eq!(line[left], Colors::LIGHT.panel & 0xff_ffff, "{scale}");
    }
}

#[test]
fn draws_the_whole_panel_at_any_scale() {
    let update = Update::Available { version: "1.0".into(), news: vec!["A point".into()] };
    let menu = Menu { settings: Settings::default(), devices: Vec::new(), update, facts: Some(vec!["A fact".into()]) };
    let mut glide = Glide::new(false, Instant::now());
    for (scale, dark) in [(1.0, false), (1.25, true), (1.5, false), (2.0, true)] {
        let look = Look::new(scale, dark);
        let measure = |text: &str, font: Font| look.measure(text, font);
        for screen in [Screen::Devices, Screen::Settings, Screen::Missing] {
            let view = view(screen, &menu, &Report::default(), false, look.colors, &mut glide, &measure);
            let drawing = look.draw(&view, Some(&Click::Do(Action::Refresh)), None);
            assert_eq!(drawing.width, (WIDTH * scale) as usize);
            assert_eq!(drawing.height, (view.height * scale).round() as usize);
            assert_eq!(look.colors, if dark { &Colors::DARK } else { &Colors::LIGHT });
        }
    }
}

/// While a device is being hidden, "47%" goes away at the place where "Not on the keyboard" comes.
#[test]
fn texts_at_the_same_place_keep_their_own_colors() {
    let look = Look::new(1.0, true);
    let at = |y| Area { x: 100.0, y, width: 80.0, height: 20.0 };
    let text = |text: &str, y, color| {
        let (text, font) = (text.into(), Font::Normal);
        Shape::Text { text, area: at(y), font, color, align: Align::Right, wrap: false }
    };
    let gone = || text("47%", 6.0, 0x00ff_ffff);
    let there = || text("Not on", 12.0, 0xffff_ffff);
    let below = || text("Low", 40.0, 0xff00_ff00);
    let drawn = |shapes| {
        let view = View { height: 80.0, shapes, buttons: Vec::new(), lights: Vec::new() };
        look.draw(&view, None, None)
    };
    let expected = drawn(vec![there(), below()]);
    assert!(drawn(vec![gone(), there(), below()]).pixels() == expected.pixels(), "comes later");
    assert!(drawn(vec![there(), below(), gone()]).pixels() == expected.pixels(), "came before");
}

/// A page with one letter, so that it can be found again.
fn page(look: &Look, letter: &str, height: f32) -> Drawing {
    let shape = text(letter, Area { x: 100.0, y: 10.0, width: 40.0, height: 20.0 }, Align::Left);
    look.draw(&View { height, ..view_of(shape) }, None, None)
}

#[test]
fn a_page_slides_away_and_the_next_one_comes() {
    let look = Look::new(1.0, true);
    let (old, new) = (page(&look, "A", 100.0), page(&look, "W", 60.0));
    let ground = look.colors.panel & 0xff_ffff;
    let turned = |height, forward, part| look.turn((&old, 0), (&new, 0), height, forward, part);

    // It begins with one page and ends with the other one.
    assert_eq!(turned(100, true, 0.0).pixels(), old.pixels());
    assert_eq!(turned(60, true, 1.0).pixels(), new.pixels());
    let high = turned(80, true, 1.0);
    assert_eq!(&high.pixels()[..new.pixels().len()], new.pixels());
    assert!(high.pixels()[new.pixels().len()..].iter().all(|pixel| *pixel == ground), "empty below");

    // Where the letters are, and how bright. The old page goes to the left when the next one comes from the right.
    let columns = |drawing: &Drawing| -> Vec<usize> {
        let used = |x: &usize| drawing.pixels().iter().skip(*x).step_by(drawing.width).any(|pixel| *pixel != ground);
        (0..drawing.width).filter(used).collect()
    };
    let first = |drawing: &Drawing| columns(drawing)[0] as i32;
    let empty = page(&look, " ", 100.0);
    for (forward, way) in [(true, 1), (false, -1)] {
        let half = |old, new| look.turn((old, 0), (new, 0), 100, forward, 0.5);
        assert_eq!(first(&half(&old, &empty)), first(&old) - 12 * way);
        assert_eq!(first(&half(&empty, &new)), first(&new) + 12 * way);
        let brightest = |drawing: &Drawing| drawing.pixels().iter().map(|pixel| pixel & 0xff).max().unwrap() as i32;
        let expected = (ground as i32 & 0xff) + (brightest(&old) - (ground as i32 & 0xff)) / 2;
        assert!((brightest(&half(&old, &empty)) - expected).abs() <= 1);
    }
}

/// On a small screen.
#[test]
fn a_scrolled_page_stays_scrolled_while_it_leaves() {
    let look = Look::new(1.0, true);
    let (old, new) = (page(&look, "A", 100.0), page(&look, "W", 60.0));
    let turned = look.turn((&old, 15), (&new, 0), 50, true, 0.0);
    assert_eq!(turned.pixels(), &old.pixels()[15 * old.width..][..50 * old.width]);
}
