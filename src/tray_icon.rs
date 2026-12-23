//! What the icon near the clock looks like while it shows how full a battery is.

use crate::flyout::{Drawing, create};
use crate::model::Level;
use crate::paint::Canvas;
use crate::panel::{Area, Color, Colors, Font, Shape};
use crate::settings::{Settings, TrayIcon};
use crate::updater::Report;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windows::core::Result;

const WHITE: Color = 0xffff_ffff;

/// The level for the icon, or None when that has to be the logo.
pub fn level(report: &Report, settings: &Settings) -> Option<Level> {
    if settings.tray_icon == TrayIcon::Logo {
        return None;
    }
    let is_low = |level: Level| level.is_low(settings.low_battery_percent);
    let known = report.shown.iter().filter(|entry| entry.level.percent.is_some());
    // The first of these that differs decides: false comes before true.
    let order = |name: &str, level: Level| {
        let is_chosen = settings.tray_device.as_deref() == Some(name);
        (!is_low(level), !is_chosen, level.charging, level.percent)
    };
    let level = known.min_by_key(|entry| order(entry.name(), entry.level))?.level;
    // The one that is low can be asleep. Then the warning would stand beside the level of another one.
    (is_low(level) == report.low).then_some(level)
}

/// Draws the icon line by line, with blue in the lowest byte and in the highest one how much of a pixel can be seen.
/// `style` must not be the logo.
pub fn draw(style: TrayIcon, percent: u8, low: bool, size: usize) -> Vec<u32> {
    let color = if low { Colors::LIGHT.low } else { Colors::LIGHT.ok };
    let mut pixels = vec![color & 0xff_ffff; size * size];
    let percent = percent.min(100);
    match style {
        TrayIcon::Number => number(&mut pixels, size, percent),
        _ => battery(&mut pixels, size, percent, color),
    }

    let mut tile = vec![0; size * size];
    let whole = Area { x: 0.0, y: 0.0, width: size as f32, height: size as f32 };
    // As round as the logo.
    Canvas::new(&mut tile, size, 1.0).draw(&Shape::Fill { area: whole, radius: size as f32 * 0.23, color: WHITE });
    pixels.iter().zip(tile).map(|(pixel, tile)| tile << 24 | pixel).collect()
}

/// A lying battery. All its edges are between two pixels.
fn battery(pixels: &mut [u32], size: usize, percent: u8, ground: Color) {
    let part = |of: f32| (size as f32 * of).round().max(1.0);
    let (line, side, top, end) = (part(0.07), part(0.11), part(0.24), part(0.07));
    let size_in_dots = size as f32;
    let body = Area { x: side, y: top, width: size_in_dots - 2.0 * side - end, height: size_in_dots - 2.0 * top };
    let shrink = |area: Area, by: f32| Area {
        x: area.x + by,
        y: area.y + by,
        width: area.width - 2.0 * by,
        height: area.height - 2.0 * by,
    };
    let inside = shrink(body, line);
    let room = shrink(inside, (size / 15) as f32);
    // Only a full battery looks full, and one that is not empty has something left.
    let full = match percent {
        0 => 0.0,
        100 => room.width,
        _ => (room.width * f32::from(percent) / 100.0).round().clamp(1.0, room.width - 1.0),
    };
    let pole = part(0.2);
    let pole = Area { x: body.x + body.width, y: ((size_in_dots - pole) / 2.0).floor(), width: end, height: pole };

    let mut canvas = Canvas::new(pixels, size, 1.0);
    canvas.draw(&Shape::Fill { area: body, radius: line, color: WHITE });
    canvas.draw(&Shape::Fill { area: inside, radius: 0.0, color: ground });
    canvas.draw(&Shape::Fill { area: Area { width: full, ..room }, radius: 0.0, color: WHITE });
    canvas.draw(&Shape::Fill { area: pole, radius: 0.0, color: WHITE });
}

/// As big as there is room for.
fn number(pixels: &mut [u32], size: usize, percent: u8) {
    let room = size - 2 * (size / 16).max(1);
    let fits = |text: &str, height| {
        let letters = Letters::new(text, height);
        letters.width <= room && letters.height <= room * 3 / 4
    };
    // The widest numbers decide for all others, so that the size stays the same while the battery gets empty.
    let widest: &[&str] = if percent == 100 { &["100"] } else { &["40", "44", "48", "88"] };
    let heights = (6..=size as i32).rev();
    let Some(height) = heights.into_iter().find(|height| widest.iter().all(|text| fits(text, *height))) else { return };
    let letters = Letters::new(&percent.to_string(), height);
    let (left, top) = ((size - letters.width) / 2, (size - letters.height) / 2);
    for (line, from) in letters.cover.chunks(letters.width).enumerate() {
        let to = &mut pixels[(top + line) * size + left..][..letters.width];
        for (pixel, cover) in to.iter_mut().zip(from) {
            *pixel = lighter(*pixel, *cover);
        }
    }
}

/// Lets white cover a part of a pixel, up to 255.
fn lighter(pixel: u32, cover: u8) -> u32 {
    let channel = |shift: u32| {
        let old = pixel >> shift & 0xff;
        (old + ((255 - old) * u32::from(cover) + 127) / 255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// A text without any room around it.
struct Letters {
    width: usize,
    height: usize,
    /// How much of each pixel the letters cover.
    cover: Vec<u8>,
}

impl Letters {
    fn new(text: &str, height: i32) -> Self {
        let font = create(Font::Strong, height as f32 / Font::Strong.size());
        let drawing = Drawing::text(text, font, height);
        let _ = unsafe { DeleteObject(font.into()) };
        let (pixels, width) = (drawing.pixels(), drawing.width);
        let cover = |at: usize| (pixels[at] & 0xff) as u8;
        // What can hardly be seen does not count, or the number would not look centered.
        let inked: Vec<(usize, usize)> =
            (0..pixels.len()).filter(|at| cover(*at) > 0x30).map(|at| (at % width, at / width)).collect();
        let ends = |at: fn(&(usize, usize)) -> usize| {
            let (first, last) = (inked.iter().map(at).min(), inked.iter().map(at).max());
            (first.unwrap_or(0), last.unwrap_or(0) + 1)
        };
        let ((left, right), (top, bottom)) = (ends(|at| at.0), ends(|at| at.1));
        let cover = (top..bottom).flat_map(|y| (left..right).map(move |x| y * width + x)).map(cover).collect();
        Self { width: right - left, height: bottom - top, cover }
    }
}

/// Whoever gets the icon has to destroy it.
pub fn icon(style: TrayIcon, percent: u8, low: bool, size: usize) -> Result<HICON> {
    let pixels = draw(style, percent, low, size);
    let empty = vec![0u16; size.div_ceil(16) * size]; // Windows only looks at it when no pixel can be seen
    let size = size as i32;
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast()));
        let mask = CreateBitmap(size, size, 1, 1, Some(empty.as_ptr().cast()));
        let parts = ICONINFO { fIcon: true.into(), hbmColor: color, hbmMask: mask, ..Default::default() };
        let icon = CreateIconIndirect(&parts);
        for bitmap in [color, mask] {
            let _ = DeleteObject(bitmap.into());
        }
        icon
    }
}
