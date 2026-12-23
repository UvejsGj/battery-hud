use crate::{charging, level};
use battery_hud::display::Entry;
use battery_hud::model::{Kind, Level};
use battery_hud::settings::{Settings, TrayIcon};
use battery_hud::tray_icon::{draw, icon, level as shown_level};
use battery_hud::updater::Report;
use std::collections::HashSet;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// What icons are drawn in, depending on the scaling of the screen.
const SIZES: [usize; 7] = [16, 20, 24, 28, 32, 40, 48];
const WHITE: u32 = 0xff_ffff;

fn device(name: &str, level: Level) -> Entry {
    Entry { kind: Kind::Mouse, name: Some(name.into()), level, parts: None }
}

/// The percent in the icon for these devices, or None for the logo.
fn percent(devices: &[(&str, Level)], chosen: Option<&str>) -> Option<u8> {
    let shown: Vec<Entry> = devices.iter().map(|(name, level)| device(name, *level)).collect();
    let low = shown.iter().any(|entry| entry.level.is_low(20));
    let settings = Settings { tray_device: chosen.map(String::from), ..Settings::default() };
    shown_level(&Report { shown, low, ..Report::default() }, &settings).and_then(|level| level.percent)
}

#[test]
fn shows_the_battery_that_is_the_emptiest() {
    assert_eq!(percent(&[("mouse", level(60)), ("headset", level(35)), ("pods", level(80))], None), Some(35));
    assert_eq!(percent(&[("mouse", Level::UNKNOWN), ("headset", level(35))], None), Some(35));
}

/// Nobody has to care about it right now.
#[test]
fn one_that_charges_only_counts_when_all_do() {
    assert_eq!(percent(&[("mouse", level(60)), ("headset", charging(5))], None), Some(60));
    assert_eq!(percent(&[("mouse", charging(60)), ("headset", charging(5))], None), Some(5));
}

#[test]
fn shows_the_chosen_device_unless_another_battery_is_low() {
    assert_eq!(percent(&[("mouse", level(60)), ("headset", level(35))], Some("mouse")), Some(60));
    assert_eq!(percent(&[("mouse", level(60)), ("headset", level(15))], Some("mouse")), Some(15));
    assert_eq!(percent(&[("mouse", level(60)), ("headset", level(35))], Some("away")), Some(35));
    assert_eq!(percent(&[("mouse", Level::UNKNOWN), ("headset", level(35))], Some("mouse")), Some(35));
}

#[test]
fn shows_the_logo_when_there_is_no_level() {
    assert_eq!(percent(&[], None), None);
    assert_eq!(percent(&[("mouse", Level::UNKNOWN)], None), None);
    let report = Report { shown: vec![device("mouse", level(60))], ..Report::default() };
    assert_eq!(shown_level(&report, &Settings { tray_icon: TrayIcon::Logo, ..Settings::default() }), None);
}

/// The warning stays while a device with a low battery sleeps. A red icon with the level of another one would lie.
#[test]
fn shows_the_red_logo_while_the_low_one_sleeps() {
    let shown = vec![device("mouse", Level::UNKNOWN), device("headset", level(80))];
    assert_eq!(shown_level(&Report { shown, low: true, ..Report::default() }, &Settings::default()), None);
}

/// Where the white pixels are: left, top, right and bottom, from the edges of the icon.
fn margins(pixels: &[u32], size: usize) -> [usize; 4] {
    let white: Vec<(usize, usize)> =
        (0..size * size).filter(|at| pixels[*at] >> 8 & 0xff > 0xc0).map(|at| (at % size, at / size)).collect();
    let (x, y) = (white.iter().map(|at| at.0), white.iter().map(|at| at.1));
    [x.clone().min().unwrap(), y.clone().min().unwrap(), size - 1 - x.max().unwrap(), size - 1 - y.max().unwrap()]
}

#[test]
fn stands_on_the_tile_of_the_logo() {
    for size in SIZES {
        for style in [TrayIcon::Battery, TrayIcon::Number] {
            for (low, color) in [(false, 0x0e_7458), (true, 0xc4_2b1c)] {
                let pixels = draw(style, 50, low, size);
                assert_eq!(pixels.len(), size * size);
                for corner in [0, size - 1, size * (size - 1), size * size - 1] {
                    assert!(pixels[corner] >> 24 < 0x80, "{size}: corners are round");
                }
                assert_eq!(pixels[size / 2], 0xff00_0000 | color, "{size}: the edge in the middle");
                let margins = margins(&pixels, size);
                assert!(margins.iter().all(|margin| *margin >= 1), "{style:?} {size}: {margins:?}");
            }
        }
    }
}

#[test]
fn the_battery_fills_up() {
    for size in SIZES {
        let white = |percent| {
            let pixels = draw(TrayIcon::Battery, percent, false, size);
            pixels.iter().filter(|pixel| *pixel & WHITE == WHITE).count()
        };
        let all: Vec<usize> = (0..=100).map(white).collect();
        assert!(all.is_sorted(), "{size}: {all:?}");
        assert!(all[1] > all[0], "{size}: something is left");
        assert!(all[99] < all[100] && all[100] > all[0] + size, "{size}: only 100% is full: {all:?}");
        let steps = all.iter().collect::<HashSet<_>>().len();
        assert!(steps >= 7, "{size}: only {steps} steps");
    }
}

#[test]
fn every_number_looks_different_and_is_in_the_middle() {
    for size in SIZES {
        let (mut seen, mut heights) = (HashSet::new(), HashSet::new());
        for percent in 0..=100 {
            let pixels = draw(TrayIcon::Number, percent, false, size);
            let [left, top, right, bottom] = margins(&pixels, size);
            // Digits have faint edges, which count for the place but not here.
            let is_centered = left.abs_diff(right) <= 2 && top.abs_diff(bottom) <= 1;
            assert!(is_centered, "{percent} at {size}: {left} {top} {right} {bottom}");
            assert!(seen.insert(pixels), "{percent} at {size}");
            if percent < 100 {
                heights.insert(size - top - bottom);
            }
        }
        // It must not jump while the battery gets empty. Some digits are a little higher than others.
        let (lowest, highest) = (heights.iter().min().unwrap(), heights.iter().max().unwrap());
        assert!(highest - lowest <= 1 + size / 32, "{size}: {heights:?}");
        assert!(lowest * 2 >= size, "{size}: {lowest} is too small to read");
    }
}

#[test]
fn windows_takes_it_as_an_icon() {
    for size in SIZES {
        for style in [TrayIcon::Battery, TrayIcon::Number] {
            let icon = icon(style, 40, false, size).unwrap();
            let mut info = ICONINFO::default();
            unsafe {
                GetIconInfo(icon, &mut info).unwrap();
                assert!(info.fIcon.as_bool() && !info.hbmColor.is_invalid(), "{size}");
                assert!(DeleteObject(info.hbmColor.into()).as_bool() && DeleteObject(info.hbmMask.into()).as_bool());
                DestroyIcon(icon).unwrap();
            }
        }
    }
}
