use battery_hud::flyout::Look;
use battery_hud::menu::{Action, Menu, Update};
use battery_hud::panel::{Align, Area, Button, Click, Colors, Font, Screen, Shape, View, WIDTH, view};
use battery_hud::settings::Settings;
use battery_hud::updater::Report;

const FONTS: [Font; 4] = [Font::Title, Font::Strong, Font::Normal, Font::Small];

fn text(text: &str, area: Area, align: Align) -> Shape {
    Shape::Text { text: text.into(), area, font: Font::Normal, color: 0xff00_0000, align, wrap: false }
}

fn view_of(shape: Shape) -> View {
    View { height: 40.0, shapes: vec![shape], buttons: Vec::new() }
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
    let view = View { height: 40.0, shapes: Vec::new(), buttons: vec![button] };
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
        let view = View { height: 40.0, shapes: Vec::new(), buttons: vec![Button { area, radius: 4.0, click }] };
        let drawing = Look::new(scale, false).draw(&view, None, Some(&view.buttons[0].click));
        let line = &drawing.pixels()[(20.0 * scale) as usize * drawing.width..][..drawing.width];

        let (left, thick) = ((100.0 * scale).round() as usize, (2.0 * scale).round() as usize);
        assert!(line[left - thick..left].iter().all(|pixel| *pixel == Colors::LIGHT.text & 0xff_ffff), "{scale}");
        assert_eq!(line[left], Colors::LIGHT.panel & 0xff_ffff, "{scale}");
    }
}

#[test]
fn draws_the_whole_panel_at_any_scale() {
    let update = Update::Available("1.0".into());
    let menu = Menu { settings: Settings::default(), devices: Vec::new(), update, facts: Some(vec!["A fact".into()]) };
    for (scale, dark) in [(1.0, false), (1.25, true), (1.5, false), (2.0, true)] {
        let look = Look::new(scale, dark);
        let measure = |text: &str, font: Font| look.measure(text, font);
        for screen in [Screen::Devices, Screen::Settings, Screen::Missing] {
            let view = view(screen, &menu, &Report::default(), false, look.colors, &measure);
            let drawing = look.draw(&view, Some(&Click::Do(Action::Refresh)), None);
            assert_eq!(drawing.width, (WIDTH * scale) as usize);
            assert_eq!(drawing.height, (view.height * scale).round() as usize);
            assert_eq!(look.colors, if dark { &Colors::DARK } else { &Colors::LIGHT });
        }
    }
}
