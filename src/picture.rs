//! Draws the picture for the keyboard screen, dot by dot.

use crate::display::{Entry, Page};
use crate::model::Level;

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 40;
/// One bit for every dot, row by row, with the leftmost dot in the highest bit.
pub type Picture = [u8; WIDTH * HEIGHT / 8];

/// Where the picture stands after each step, to the right and down. It has to walk around a little, because dots that
/// are always on get darker than the others. This is all the room it has.
const WALK: [(i32, i32); 10] =
    [(0, 0), (1, 0), (1, -1), (0, -1), (-1, -1), (-2, -1), (-3, -1), (-3, 0), (-2, 0), (-1, 0)];
/// After this many steps the picture is where it was.
pub const STEPS: usize = WALK.len();

/// Everything starts here.
const LEFT: i32 = 4;
/// Behind the name of a device that charges.
const BOLT: &str = "...##. ..##.. .##... ###### ...##. ..##.. .##... ##....";
const BIG_BOLT: &str = "....##. ...##.. ..##... .###... ####### ...###. ...##.. ..##... .##.... .#.....";
const PERCENT: &str = "##....# ##...## ....##. ...##.. ..##... .##.... ##...## #....##";

pub fn draw(page: &Page) -> Picture {
    let mut canvas = Canvas([[false; WIDTH]; HEIGHT]);
    // The squares for the pages need some room on the right.
    let paged = page.count > 1;
    let right = if paged { 119 } else { 124 };
    match page.entries.as_slice() {
        [] => {}
        [entry] => match entry.parts {
            None => canvas.one(entry, paged, page.low_battery),
            Some(parts) => {
                canvas.name(&letters(entry), LEFT, 2, right - LEFT);
                canvas.pods(parts, 13, 9, 27, paged, page.low_battery);
            }
        },
        entries => {
            for (entry, top) in entries.iter().zip([2, 22]) {
                match entry.parts {
                    None => canvas.row(entry, top, right, page.low_battery),
                    Some(parts) => canvas.pods(parts, top + 9, 7, top, paged, page.low_battery),
                }
            }
        }
    }
    if paged {
        canvas.squares(page.number, page.count as i32);
    }
    let (right, down) = WALK[page.step % STEPS];
    canvas.moved(right, down).picture()
}

struct Canvas([[bool; WIDTH]; HEIGHT]);

impl Canvas {
    fn dot(&mut self, x: i32, y: i32, on: bool) {
        if let Some(dot) = self.0.get_mut(y as usize).and_then(|row| row.get_mut(x as usize)) {
            *dot = on;
        }
    }

    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, on: bool) {
        for y in y..y + height {
            for x in x..x + width {
                self.dot(x, y, on);
            }
        }
    }

    /// A box without its corners.
    fn round(&mut self, x: i32, y: i32, width: i32, height: i32, on: bool) {
        self.fill(x + 1, y, width - 2, height, on);
        self.fill(x, y + 1, width, height - 2, on);
    }

    /// Draws rows of # and dots, separated by spaces.
    fn stamp(&mut self, rows: &str, x: i32, y: i32, on: bool) {
        for (row, y) in rows.split(' ').zip(y..) {
            for (dot, x) in row.bytes().zip(x..) {
                if dot == b'#' {
                    self.dot(x, y, on);
                }
            }
        }
    }

    fn text(&mut self, text: &str, mut x: i32, y: i32, on: bool) {
        for glyph in text.chars().filter_map(glyph) {
            self.stamp(glyph, x, y, on);
            x += glyph_width(glyph) + 1;
        }
    }

    /// Leaves out the end of a name that is too long. Returns how wide it is then.
    fn name(&mut self, name: &str, x: i32, y: i32, room: i32) -> i32 {
        let mut name = name;
        while width(name) > room {
            name = name[..name.len() - 1].trim_end(); // `letters` only leaves letters of one byte
        }
        self.text(name, x, y, true);
        width(name)
    }

    /// One device that fills the screen.
    fn one(&mut self, entry: &Entry, paged: bool, low: u8) {
        let name = letters(entry);
        let (right, battery) = if paged { (119, 50) } else { (123, 54) };
        let number = right - number_width(entry.level, 2) + 1;
        // A long name goes above the number, which then has to make some room.
        let beside = LEFT + width(&name) + 4 <= number;
        let (name_top, number_top, battery_top) = if beside { (5, 7, 17) } else { (2, 12, 16) };
        self.name(&name, LEFT, name_top, right - LEFT + 1);
        self.battery(LEFT, battery_top, battery, 18, entry.level);
        self.number(entry.level, right, number_top, 2, low);
    }

    /// A device on half of the screen.
    fn row(&mut self, entry: &Entry, top: i32, right: i32, low: u8) {
        let (battery, bolt) = (80, 10);
        let room = if entry.level.charging { battery - bolt } else { battery };
        let name = self.name(&letters(entry), LEFT, top, room);
        if entry.level.charging {
            self.stamp(BOLT, LEFT + name + 4, top - 1, true);
        }
        self.battery(LEFT, top + 9, battery, 7, entry.level);
        // One dot lower in a box, which would otherwise touch what is above it.
        self.number(entry.level, right, top + 1 + i32::from(entry.level.is_low(low)), 1, low);
    }

    /// The left one, the right one and the case beside each other.
    fn pods(&mut self, parts: [Level; 3], top: i32, height: i32, text_top: i32, paged: bool, low: u8) {
        let (step, battery) = if paged { (40, 32) } else { (42, 34) };
        for ((level, letter), index) in parts.into_iter().zip(["L", "R", "C"]).zip(0..) {
            let x = LEFT + step * index;
            self.battery(x, top, battery, height, level);
            self.text(letter, x, text_top, true);
            if level.charging {
                self.stamp(BOLT, x + 8, text_top - 1, true);
            }
            let number = level.percent.map_or("--".into(), |percent| percent.to_string());
            let start = x + battery + 2 - width(&number);
            // An empty case does not stop the music.
            let is_low = level.is_low(low) && letter != "C";
            if is_low {
                self.round(start - 2, text_top - 1, width(&number) + 4, 9, true);
            }
            self.text(&number, start, text_top, !is_low);
        }
    }

    fn battery(&mut self, x: i32, y: i32, width: i32, height: i32, level: Level) {
        self.round(x, y, width, height, true);
        self.fill(x + 1, y + 1, width - 2, height - 2, false);
        let tip = if height > 9 { 6 } else { 3 };
        self.fill(x + width, y + (height - tip) / 2, if height > 9 { 2 } else { 1 }, tip, true);

        let (inner, rows) = (width - 4, height - 4);
        let Some(percent) = level.percent else { return };
        let charge = (f64::from(inner * i32::from(percent)) / 100.0).round_ties_even().clamp(1.0, inner.into()) as i32;
        self.fill(x + 2, y + 2, charge, rows, true);
        if !level.charging {
            return;
        }
        for column in charge..inner {
            for row in (0..rows).filter(|row| (column + row) % 4 == 0) {
                self.dot(x + 2 + column, y + 2 + row, true);
            }
        }
        if height > 9 {
            self.big_bolt(x + 20, y + 3, x + 2 + charge);
        }
    }

    /// Cut out of the charge, which ends at `end`, and drawn where there is none.
    fn big_bolt(&mut self, x: i32, y: i32, end: i32) {
        self.fill(end.max(x - 1), y - 1, (x + 8 - end.max(x - 1)).max(0), 12, false); // no stripes around it
        let mut cut = Canvas([[false; WIDTH]; HEIGHT]);
        cut.stamp(BIG_BOLT, x, y, true);
        for (row, cut) in self.0.iter_mut().zip(cut.0) {
            for (dot, cut) in row.iter_mut().zip(cut) {
                *dot ^= cut;
            }
        }
    }

    /// The big percentage, which ends at `right`.
    fn number(&mut self, level: Level, right: i32, top: i32, scale: i32, low: u8) {
        let mut x = right - number_width(level, scale) + 1;
        let Some(percent) = level.percent else {
            for x in [x, x + 8 * scale] {
                self.fill(x, top + 6 * scale - scale / 2, 6 * scale, 2 * scale, true);
            }
            return;
        };
        let is_low = level.is_low(low);
        if is_low {
            self.round(x - 3, top - 2, right - x + 6, 13 * scale + 4, true);
        }
        for digit in percent.to_string().bytes() {
            self.digit(digit - b'0', x, top, scale, !is_low);
            x += digit_width(digit - b'0', scale) + 2 * scale;
        }
        self.stamp(PERCENT, x, top + 13 * scale - 8, !is_low);
    }

    /// Made of the seven strokes that a pocket calculator uses, with round corners.
    fn digit(&mut self, digit: u8, x: i32, y: i32, scale: i32, on: bool) {
        let (width, height, stroke) = (8 * scale, 13 * scale, 2 * scale);
        if digit == 1 {
            self.fill(x + 3 * scale, y, stroke, height, on);
            self.fill(x + scale, y + scale, stroke, stroke, on);
            return;
        }
        let has = |digits: &[u8]| digits.contains(&digit);
        let (top, middle, bottom) = (!has(&[4]), !has(&[0, 7]), !has(&[4, 7]));
        let (top_left, top_right) = (!has(&[2, 3, 7]), !has(&[5, 6]));
        let (bottom_left, bottom_right) = (has(&[0, 2, 6, 8]), !has(&[2]));
        let half = (height - stroke) / 2;
        for (there, dx, dy, w, h) in [
            (top, 0, 0, width, stroke),
            (middle, 0, half, width, stroke),
            (bottom, 0, height - stroke, width, stroke),
            (top_left, 0, 0, stroke, half + stroke),
            (top_right, width - stroke, 0, stroke, half + stroke),
            (bottom_left, 0, half, stroke, height - half),
            (bottom_right, width - stroke, half, stroke, height - half),
        ] {
            if there {
                self.fill(x + dx, y + dy, w, h, on);
            }
        }
        for (there, corner_x, corner_y, right, down) in [
            (top && top_left, x, y, 1, 1),
            (top && top_right, x + width - 1, y, -1, 1),
            (bottom && bottom_left, x, y + height - 1, 1, -1),
            (bottom && bottom_right, x + width - 1, y + height - 1, -1, -1),
        ] {
            for step in (0..scale).filter(|_| there) {
                for across in 0..scale - step {
                    self.dot(corner_x + right * across, corner_y + down * step, !on);
                }
            }
        }
    }

    /// One square for every page. The full one is the page that shows.
    fn squares(&mut self, number: usize, count: i32) {
        let step = if count > 6 { 4 } else { 6 };
        let top = (HEIGHT as i32 - (count * step - (step - 3))) / 2;
        for index in 0..count {
            let y = top + index * step;
            self.fill(124, y, 3, 3, true);
            self.dot(125, y + 1, index as usize == number);
        }
    }

    fn moved(&self, right: i32, down: i32) -> Self {
        let mut moved = Self([[false; WIDTH]; HEIGHT]);
        for (row, y) in self.0.iter().zip(0..) {
            for (dot, x) in row.iter().zip(0..) {
                moved.dot(x + right, y + down, *dot);
            }
        }
        moved
    }

    fn picture(&self) -> Picture {
        let mut picture = [0; WIDTH * HEIGHT / 8];
        for (byte, dots) in picture.iter_mut().zip(self.0.as_flattened().chunks(8)) {
            *byte = dots.iter().fold(0, |byte, dot| byte << 1 | u8::from(*dot));
        }
        picture
    }
}

fn digit_width(digit: u8, scale: i32) -> i32 {
    if digit == 1 { 5 * scale } else { 8 * scale }
}

fn number_width(level: Level, scale: i32) -> i32 {
    match level.percent {
        Some(percent) => percent.to_string().bytes().map(|d| digit_width(d - b'0', scale) + 2 * scale).sum::<i32>() + 7,
        None => 14 * scale,
    }
}

/// The name in letters that the screen has, or else what the device is.
fn letters(entry: &Entry) -> String {
    let known = |letter: char| match letter {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' | 'Ø' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' => 'Y',
        '’' => '\'',
        letter if letter.is_whitespace() => ' ',
        letter => letter,
    };
    let name = entry.name().chars().flat_map(char::to_uppercase).map(known).filter(|letter| glyph(*letter).is_some());
    let name = name.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { entry.kind.label().into() } else { name }
}

fn width(text: &str) -> i32 {
    text.chars().filter_map(glyph).map(|glyph| glyph_width(glyph) + 1).sum::<i32>() - 1
}

fn glyph_width(glyph: &str) -> i32 {
    glyph.find(' ').unwrap_or(0) as i32
}

fn glyph(letter: char) -> Option<&'static str> {
    Some(match letter {
        'A' => ".###. #...# #...# ##### #...# #...# #...#",
        'B' => "####. #...# #...# ####. #...# #...# ####.",
        'C' => ".###. #...# #.... #.... #.... #...# .###.",
        'D' => "####. #...# #...# #...# #...# #...# ####.",
        'E' => "##### #.... #.... ####. #.... #.... #####",
        'F' => "##### #.... #.... ####. #.... #.... #....",
        'G' => ".###. #...# #.... #.### #...# #...# .###.",
        'H' => "#...# #...# #...# ##### #...# #...# #...#",
        'I' => "### .#. .#. .#. .#. .#. ###",
        'J' => "..### ...#. ...#. ...#. ...#. #..#. .##..",
        'K' => "#...# #..#. #.#.. ##... #.#.. #..#. #...#",
        'L' => "#.... #.... #.... #.... #.... #.... #####",
        'M' => "#...# ##.## #.#.# #.#.# #...# #...# #...#",
        'N' => "#...# ##..# #.#.# #.#.# #..## #...# #...#",
        'O' => ".###. #...# #...# #...# #...# #...# .###.",
        'P' => "####. #...# #...# ####. #.... #.... #....",
        'Q' => ".###. #...# #...# #...# #.#.# #..#. .##.#",
        'R' => "####. #...# #...# ####. #.#.. #..#. #...#",
        'S' => ".#### #.... #.... .###. ....# ....# ####.",
        'T' => "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..",
        'U' => "#...# #...# #...# #...# #...# #...# .###.",
        'V' => "#...# #...# #...# #...# #...# .#.#. ..#..",
        'W' => "#...# #...# #...# #.#.# #.#.# ##.## #...#",
        'X' => "#...# #...# .#.#. ..#.. .#.#. #...# #...#",
        'Y' => "#...# #...# .#.#. ..#.. ..#.. ..#.. ..#..",
        'Z' => "##### ....# ...#. ..#.. .#... #.... #####",
        '0' => ".###. #...# #..## #.#.# ##..# #...# .###.",
        '1' => ".#. ##. .#. .#. .#. .#. ###",
        '2' => ".###. #...# ....# ..##. .#... #.... #####",
        '3' => "####. ....# ....# .###. ....# ....# ####.",
        '4' => "...#. ..##. .#.#. #..#. ##### ...#. ...#.",
        '5' => "##### #.... ####. ....# ....# #...# .###.",
        '6' => ".###. #.... #.... ####. #...# #...# .###.",
        '7' => "##### ....# ...#. ..#.. .#... .#... .#...",
        '8' => ".###. #...# #...# .###. #...# #...# .###.",
        '9' => ".###. #...# #...# .#### ....# ....# .###.",
        '-' => ".... .... .... #### .... .... ....",
        '+' => "..... ..#.. ..#.. ##### ..#.. ..#.. .....",
        '.' => ". . . . . . #",
        '/' => "....# ....# ...#. ..#.. .#... #.... #....",
        '&' => ".##.. #..#. #..#. .##.. #.#.# #..#. .##.#",
        '(' => ".# #. #. #. #. #. .#",
        ')' => "#. .# .# .# .# .# #.",
        ':' => ". . # . # . .",
        '\'' => "# # . . . . .",
        '_' => "..... ..... ..... ..... ..... ..... #####",
        ' ' => "... ... ... ... ... ... ...",
        _ => return None,
    })
}
