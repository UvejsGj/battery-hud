//! Draws on the keyboard screen directly over USB, for when SteelSeries GG is not running.
//!
//! The picture formats were worked out by the projects apex-tux (https://github.com/not-jan/apex-tux) and, for the
//! Apex Pro TKL 2023, steelclock-go (https://github.com/pozitronik/steelclock-go).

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

/// How some models want to get their pictures.
pub struct Format {
    products: &'static [&'static str],
    /// What the keyboard is told before the picture.
    command: &'static [u8],
    /// Windows only sends reports that are exactly as long as the keyboard says.
    pub length: usize,
}

const FORMATS: [Format; 2] = [
    // Apex Pro, Apex 7, Apex Pro TKL, Apex 7 TKL and Apex 5
    Format { products: &["1610", "1612", "1614", "1618", "161c"], command: &[0x61], length: 643 },
    // Apex Pro TKL 2023. Never send it 0x83 instead of 0x81: that saves the picture in the keyboard for good.
    Format { products: &["1628"], command: &[0x1F, 0x81], length: 645 },
];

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
pub struct Keyboard(Option<(File, &'static Format)>);

impl Display for Keyboard {
    fn show(&mut self, lines: &[String; 2]) -> bool {
        let picture = picture(lines);
        let draw = |(file, format): &(File, &Format)| hid::set_feature(file, &format.report(&picture));
        if self.0.as_ref().is_some_and(draw) {
            return true;
        }
        // Not opened yet, or the keyboard was unplugged in the meantime.
        self.0 = hid::open_screen().filter(draw);
        self.0.is_some()
    }

    fn release(&mut self) {
        self.0 = None;
    }
}

impl Drop for Keyboard {
    /// The keyboard would keep showing the last levels after the app is closed.
    fn drop(&mut self) {
        if let Some((file, format)) = &self.0 {
            hid::set_feature(file, &format.report(&[0; PICTURE]));
        }
    }
}

/// The format for this HID path, if it belongs to the screen of a keyboard that we can draw on.
pub fn format(path: &str) -> Option<&'static Format> {
    let path = path.to_ascii_lowercase();
    let is_screen = |product: &&str| path.contains(&format!("vid_1038&pid_{product}&mi_01"));
    FORMATS.iter().find(|format| format.products.iter().any(is_screen))
}

impl Format {
    /// Report number 0, the command, the picture, and zeros up to the full length.
    pub fn report(&self, picture: &[u8; PICTURE]) -> Vec<u8> {
        let mut report = [&[0], self.command, picture].concat();
        report.resize(self.length, 0);
        report
    }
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
