//! Draws on the keyboard screen directly over USB, for when SteelSeries GG is not running.
//!
//! The picture format was worked out by the apex-tux project (https://github.com/not-jan/apex-tux).

use crate::hid;
use crate::updater::Display;
use std::ffi::c_void;
use std::fs::File;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::*;
use windows::core::w;

const WIDTH: usize = 128;
const HEIGHT: usize = 40;
/// One bit for every dot, row by row, with the leftmost dot in the highest bit.
const PICTURE: usize = WIDTH * HEIGHT / 8;
/// Report number 0, the command, the picture and a zero.
pub const REPORT: usize = PICTURE + 3;
const DRAW: u8 = 0x61;

/// Apex Pro, Apex 7, Apex Pro TKL, Apex 7 TKL and Apex 5. Newer models expect another picture format.
const PRODUCTS: [&str; 5] = ["1610", "1612", "1614", "1618", "161c"];

/// Leaves the screen to GG while it runs, because two programs would draw over each other.
pub struct Screen<G, K> {
    gg: G,
    keyboard: K,
    retry: Duration,
    /// When GG last failed to answer, or None while it does answer.
    gg_missed: Option<Instant>,
}

impl<G: Display, K: Display> Screen<G, K> {
    /// Without GG, it is asked again every `retry`.
    pub fn new(gg: G, keyboard: K, retry: Duration) -> Self {
        Self { gg, keyboard, retry, gg_missed: None }
    }
}

impl<G: Display, K: Display> Display for Screen<G, K> {
    fn show(&mut self, lines: &[String; 2]) -> bool {
        let Some(missed) = self.gg_missed else {
            if self.gg.show(lines) {
                return true;
            }
            self.gg_missed = Some(Instant::now());
            return self.keyboard.show(lines);
        };

        // The keyboard goes first, because it can take a second to find out that GG is still away.
        let shown = self.keyboard.show(lines);
        if shown && missed.elapsed() < self.retry {
            return true;
        }
        if self.gg.show(lines) {
            self.gg_missed = None;
            self.keyboard.release();
            return true;
        }
        self.gg_missed = Some(Instant::now());
        shown
    }
}

/// The screen of the keyboard itself.
#[derive(Default)]
pub struct Keyboard(Option<File>);

impl Display for Keyboard {
    fn show(&mut self, lines: &[String; 2]) -> bool {
        let report = report(&picture(lines));
        if self.0.as_ref().is_some_and(|file| hid::set_feature(file, &report)) {
            return true;
        }
        // Not opened yet, or the keyboard was unplugged in the meantime.
        self.0 = hid::open_screen().filter(|file| hid::set_feature(file, &report));
        self.0.is_some()
    }

    fn release(&mut self) {
        self.0 = None;
    }
}

impl Drop for Keyboard {
    /// The keyboard would keep showing the last levels after the app is closed.
    fn drop(&mut self) {
        if let Some(file) = &self.0 {
            hid::set_feature(file, &report(&[0; PICTURE]));
        }
    }
}

/// Whether this HID path belongs to the screen of a keyboard that understands our pictures.
pub fn is_screen(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    PRODUCTS.iter().any(|product| path.contains(&format!("vid_1038&pid_{product}&mi_01")))
}

pub fn report(picture: &[u8; PICTURE]) -> [u8; REPORT] {
    let mut report = [0; REPORT];
    report[1] = DRAW;
    report[2..][..PICTURE].copy_from_slice(picture);
    report
}

/// Windows draws the letters. The picture stays empty if it cannot.
pub fn picture(lines: &[String; 2]) -> [u8; PICTURE] {
    #[repr(C)]
    struct Format {
        header: BITMAPINFOHEADER,
        colors: [u32; 2],
    }
    let format = Format {
        header: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH as i32,
            biHeight: -(HEIGHT as i32), // negative puts the top row first
            biPlanes: 1,
            biBitCount: 1,
            ..Default::default()
        },
        colors: [0, 0xFFFFFF],
    };

    let mut picture = [0; PICTURE];
    let mut dots: *mut c_void = std::ptr::null_mut();
    unsafe {
        let canvas = CreateCompatibleDC(None);
        let info = (&raw const format).cast::<BITMAPINFO>();
        if let Ok(bitmap) = CreateDIBSection(Some(canvas), info, DIB_RGB_COLORS, &mut dots, None, 0) {
            // 17 letters of this size fit, which is enough for "G502 X PLUS 100%+".
            let font = CreateFontW(
                -13, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS, NONANTIALIASED_QUALITY, FIXED_PITCH.0.into(), w!("Consolas"),
            );
            SelectObject(canvas, bitmap.into());
            SelectObject(canvas, font.into());
            SetTextColor(canvas, COLORREF(0xFFFFFF));
            SetBkColor(canvas, COLORREF(0));
            for (line, top) in lines.iter().zip([3, 21]) {
                let letters: Vec<u16> = line.encode_utf16().collect();
                let _ = TextOutW(canvas, 4, top, &letters);
            }
            let _ = GdiFlush(); // Windows may still be drawing
            picture.copy_from_slice(std::slice::from_raw_parts(dots.cast(), PICTURE));
            let _ = DeleteDC(canvas);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteObject(font.into());
        } else {
            let _ = DeleteDC(canvas);
        }
    }
    picture
}
