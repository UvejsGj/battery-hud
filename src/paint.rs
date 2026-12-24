//! Draws the shapes of the panel with smooth edges. `flyout` lets Windows draw the texts and the logo.

use crate::panel::{Area, Color, Shape, faded};
use crate::picture;

/// Line drawings, except for the bolt, which is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Mouse,
    Keyboard,
    Headset,
    Controller,
    Earbuds,
    Refresh,
    Settings,
    Eye,
    EyeOff,
    Back,
    Bolt,
    Download,
}

impl Icon {
    /// In a square of 24 dots, as in an SVG file with only absolute positions.
    fn path(self) -> &'static str {
        match self {
            Icon::Mouse => {
                "M12 7V10.2M6 9C6 5.69 8.69 3 12 3C15.31 3 18 5.69 18 9V15C18 18.31 15.31 21 12 21C8.69 21 6 18.31 6 15Z"
            }
            Icon::Keyboard => {
                "M6.5 10.3H6.51M10.2 10.3H10.21M13.9 10.3H13.91M17.5 10.3H17.51M8 14H16\
                 M4.5 6.5H19.5C20.6 6.5 21.5 7.4 21.5 8.5V15.5C21.5 16.6 20.6 17.5 19.5 17.5\
                 H4.5C3.4 17.5 2.5 16.6 2.5 15.5V8.5C2.5 7.4 3.4 6.5 4.5 6.5Z"
            }
            Icon::Headset => {
                "M4 14V12C4 7.58 7.58 4 12 4C16.42 4 20 7.58 20 12V14\
                 M5.5 13H7V19H5.5C4.67 19 4 18.33 4 17.5V14.5C4 13.67 4.67 13 5.5 13Z\
                 M18.5 13H17V19H18.5C19.33 19 20 18.33 20 17.5V14.5C20 13.67 19.33 13 18.5 13Z"
            }
            Icon::Controller => {
                "M7.6 6.2H16.4C18.6 6.2 20 7.6 20.5 9.8L21.7 15.3C22.2 17.4 21.1 18.8 19.6 18.8\
                 C18.4 18.8 17.6 18.1 17 17L16 15.2H8L7 17C6.4 18.1 5.6 18.8 4.4 18.8C2.9 18.8 1.8 17.4 2.3 15.3\
                 L3.5 9.8C4 7.6 5.4 6.2 7.6 6.2ZM8.3 9V12.4M6.6 10.7H10M14.6 11.6H14.61M17 9.8H17.01"
            }
            Icon::Earbuds => {
                "M9.5 9.5V18C9.5 18.83 8.83 19.5 8 19.5C7.17 19.5 6.5 18.83 6.5 18V12.8\
                 C5.76 12.92 5 12.81 4.33 12.49C3.66 12.16 3.11 11.63 2.75 10.97C2.39 10.31 2.25 9.56 2.33 8.82\
                 C2.42 8.08 2.74 7.38 3.24 6.83C3.75 6.27 4.41 5.89 5.14 5.73C5.87 5.57 6.64 5.64 7.32 5.94\
                 C8.01 6.23 8.59 6.73 8.98 7.37C9.37 8.01 9.55 8.75 9.5 9.5Z\
                 M14.5 9.5V18C14.5 18.83 15.17 19.5 16 19.5C16.83 19.5 17.5 18.83 17.5 18V12.8\
                 C18.24 12.92 19 12.81 19.67 12.49C20.34 12.16 20.89 11.63 21.25 10.97C21.61 10.31 21.75 9.56 21.67 8.82\
                 C21.58 8.08 21.26 7.38 20.76 6.83C20.25 6.27 19.59 5.89 18.86 5.73C18.13 5.57 17.36 5.64 16.68 5.94\
                 C15.99 6.23 15.41 6.73 15.02 7.37C14.63 8.01 14.45 8.75 14.5 9.5Z"
            }
            Icon::Refresh => {
                "M20 12C20 13.84 19.37 15.63 18.21 17.06C17.04 18.49 15.43 19.47 13.62 19.84\
                 C11.82 20.22 9.94 19.96 8.31 19.11C6.67 18.26 5.38 16.87 4.65 15.18C3.92 13.48 3.8 11.59 4.3 9.82\
                 C4.81 8.05 5.91 6.51 7.42 5.45C8.93 4.4 10.76 3.9 12.59 4.03C14.43 4.17 16.16 4.93 17.5 6.2L20 8.5\
                 M15.5 8.5H20V4"
            }
            Icon::Settings => {
                "M4 7.5H12.5M17.5 7.5H20M4 16.5H6.5M11.5 16.5H20\
                 M12.5 7.5C12.5 6.12 13.62 5 15 5C16.38 5 17.5 6.12 17.5 7.5C17.5 8.88 16.38 10 15 10\
                 C13.62 10 12.5 8.88 12.5 7.5Z\
                 M6.5 16.5C6.5 15.12 7.62 14 9 14C10.38 14 11.5 15.12 11.5 16.5C11.5 17.88 10.38 19 9 19\
                 C7.62 19 6.5 17.88 6.5 16.5Z"
            }
            Icon::Eye => {
                "M2.5 12C2.5 12 6 5.5 12 5.5C18 5.5 21.5 12 21.5 12C21.5 12 18 18.5 12 18.5C6 18.5 2.5 12 2.5 12Z\
                 M9.2 12C9.2 10.45 10.45 9.2 12 9.2C13.55 9.2 14.8 10.45 14.8 12C14.8 13.55 13.55 14.8 12 14.8\
                 C10.45 14.8 9.2 13.55 9.2 12Z"
            }
            Icon::EyeOff => {
                "M4 4L20 20M9.5 5.9C10.31 5.65 11.15 5.52 12 5.5C18 5.5 21.5 12 21.5 12C20.75 13.22 19.84 14.33 18.8 15.3\
                 M6.3 7.7C4.78 8.88 3.49 10.34 2.5 12C2.5 12 6 18.5 12 18.5C13.38 18.49 14.75 18.19 16 17.6\
                 M10 10.1C9.62 10.64 9.45 11.29 9.5 11.95C9.56 12.61 9.85 13.22 10.31 13.69C10.78 14.15 11.39 14.44 12.05 14.5\
                 C12.71 14.55 13.36 14.38 13.9 14"
            }
            Icon::Back => "M19.5 12H5M11 5.5L4.5 12L11 18.5",
            Icon::Bolt => "M13.5 2.5L5 13.5H10.5L9.5 21.5L19 9.8H13L13.5 2.5Z",
            Icon::Download => "M12 4V15M7 10.5L12 15.5L17 10.5M5 20H19",
        }
    }
}

/// How wide the lines are in a square of 24 dots.
const STROKE: f32 = 1.7;

type Point = (f32, f32);

/// Turns the path of an icon into straight pieces.
fn pieces(path: &str) -> Vec<(Point, Point)> {
    let mut pieces = Vec::new();
    let (mut start, mut at): (Point, Point) = Default::default();
    let mut rest = path;
    while let Some(command) = rest.chars().next() {
        rest = &rest[1..];
        let (numbers, next) = rest.split_at(rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len()));
        rest = next;
        let numbers: Vec<f32> = numbers.split(' ').filter_map(|number| number.parse().ok()).collect();
        let to: Vec<Point> = match (command, &numbers[..]) {
            ('M', &[x, y]) => {
                (start, at) = ((x, y), (x, y));
                Vec::new()
            }
            ('L', &[x, y]) => vec![(x, y)],
            ('H', &[x]) => vec![(x, at.1)],
            ('V', &[y]) => vec![(at.0, y)],
            ('C', &[x1, y1, x2, y2, x3, y3]) => (1..=8)
                .map(|step| {
                    let (t, u) = (step as f32 / 8.0, 1.0 - step as f32 / 8.0);
                    let mix = |a, b, c, d| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    (mix(at.0, x1, x2, x3), mix(at.1, y1, y2, y3))
                })
                .collect(),
            _ => vec![start], // Z
        };
        for to in to {
            pieces.push((at, to));
            at = to;
        }
    }
    pieces
}

fn distance((x, y): Point, (from, to): (Point, Point)) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let along = ((x - from.0) * dx + (y - from.1) * dy) / (dx * dx + dy * dy).max(f32::EPSILON);
    let along = along.clamp(0.0, 1.0);
    (x - from.0 - along * dx).hypot(y - from.1 - along * dy)
}

/// Whether a line from the point to the right crosses the edge an odd number of times.
fn is_inside((x, y): Point, edge: &[(Point, Point)]) -> bool {
    let crosses = |&&(from, to): &&(Point, Point)| {
        (from.1 > y) != (to.1 > y) && x < from.0 + (y - from.1) * (to.0 - from.0) / (to.1 - from.1)
    };
    edge.iter().filter(crosses).count() % 2 == 1
}

/// A box in pixels.
#[derive(Clone, Copy)]
struct Pixels {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Pixels {
    /// How much of the pixel at `x` and `y` is in the box with round corners.
    fn cover(&self, radius: f32, x: i32, y: i32) -> f32 {
        let radius = radius.min((self.right - self.left).min(self.bottom - self.top) as f32 / 2.0);
        let from_middle = |start: i32, end: i32, at: i32| {
            (at as f32 + 0.5 - (start + end) as f32 / 2.0).abs() - (end - start) as f32 / 2.0 + radius
        };
        let (dx, dy) = (from_middle(self.left, self.right, x), from_middle(self.top, self.bottom, y));
        let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
        (0.5 - outside).clamp(0.0, 1.0)
    }
}

/// How many pixels borders and lines are thick.
pub fn thin(scale: f32) -> i32 {
    (scale as i32).max(1)
}

/// Something to draw on.
pub struct Canvas<'a> {
    /// Blue is in the lowest byte, and the highest one is not used.
    pixels: &'a mut [u32],
    width: usize,
    /// How many pixels are one dot of the panel.
    scale: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], width: usize, scale: f32) -> Self {
        Self { pixels, width, scale }
    }

    /// Texts and logos are left out.
    pub fn draw(&mut self, shape: &Shape) {
        match shape {
            Shape::Fill { area, radius, color } => self.fill(self.pixels_of(area), radius * self.scale, *color),
            Shape::Border { area, radius, color } => self.border(self.pixels_of(area), radius * self.scale, *color),
            Shape::Line { x, y, width, color } => {
                let area = self.pixels_of(&Area { x: *x, y: *y, width: *width, height: 0.0 });
                self.fill(Pixels { bottom: area.top + thin(self.scale), ..area }, 0.0, *color);
            }
            Shape::Icon { icon, area, color, turn } => self.icon(*icon, area, *color, *turn),
            Shape::Picture { area, picture, color } => self.picture(area, picture, *color),
            Shape::Chart { area, lines, color } => self.chart(area, lines, *color),
            Shape::Light { area, at } => self.light(self.pixels_of(area), *at),
            Shape::Logo { .. } | Shape::Text { .. } => {}
        }
    }

    /// Colors in what is white in another picture of the same size.
    pub fn stamp(&mut self, area: &Area, picture: &[u32], color: Color) {
        let (area, width) = (self.pixels_of(area), self.width);
        self.mix(area, color, |x, y| (picture[y as usize * width + x as usize] & 0xff) as f32 / 255.0);
    }

    /// Adds what differs from the ground in another picture of the same width, moved to the right by `shift` pixels.
    /// `part` tells how much of it can be seen.
    pub fn lay(&mut self, picture: &[u32], shift: i32, part: f32, ground: u32) {
        let width = self.width as i32;
        let mut add = repeated(|(old, new): (u32, u32)| {
            let channel = |shift: u32| {
                let [old, new, ground] = [old, new, ground].map(|color| (color >> shift & 0xff) as f32);
                ((old + (new - ground) * part).round().clamp(0.0, 255.0) as u32) << shift
            };
            channel(0) | channel(8) | channel(16)
        });
        for (line, from) in self.pixels.chunks_mut(self.width).zip(picture.chunks(self.width)) {
            for x in shift.max(0)..width.min(width + shift) {
                let new = from[(x - shift) as usize];
                if new != ground {
                    let pixel = &mut line[x as usize];
                    *pixel = add((*pixel, new));
                }
            }
        }
    }

    /// Edges are always between two pixels, where they are sharp.
    fn pixels_of(&self, area: &Area) -> Pixels {
        let pixel = |at: f32| (at * self.scale).round() as i32;
        Pixels {
            left: pixel(area.x),
            top: pixel(area.y),
            right: pixel(area.x + area.width),
            bottom: pixel(area.y + area.height),
        }
    }

    fn fill(&mut self, area: Pixels, radius: f32, color: Color) {
        self.mix_box(area, radius.ceil() as i32, color, |x, y| area.cover(radius, x, y));
    }

    fn border(&mut self, area: Pixels, radius: f32, color: Color) {
        let thin = thin(self.scale);
        let Pixels { left, top, right, bottom } = area;
        let inner = Pixels { left: left + thin, top: top + thin, right: right - thin, bottom: bottom - thin };
        let inner_radius = (radius - thin as f32).max(0.0);
        let edge = thin.max(radius.ceil() as i32);
        self.mix_box(area, edge, color, |x, y| area.cover(radius, x, y) - inner.cover(inner_radius, x, y));
    }

    fn icon(&mut self, icon: Icon, area: &Area, color: Color, turn: f32) {
        let scale = area.width * self.scale / 24.0;
        let (left, top) = ((area.x * self.scale).round(), (area.y * self.scale).round());
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        let place = |(x, y): Point| {
            let (x, y) = (x - 12.0, y - 12.0);
            (left + (12.0 + x * cos - y * sin) * scale, top + (12.0 + x * sin + y * cos) * scale)
        };
        let pieces: Vec<_> = pieces(icon.path()).into_iter().map(|(from, to)| (place(from), place(to))).collect();

        let area = self.pixels_of(area);
        let nearest = nearest(area, &pieces, STROKE * scale / 2.0 + 1.0);
        self.mix(area, color, |x, y| {
            let (at, distance) = ((x as f32 + 0.5, y as f32 + 0.5), nearest(x, y));
            let inside = match icon {
                Icon::Bolt if is_inside(at, &pieces) => distance,
                Icon::Bolt => -distance,
                _ => STROKE * scale / 2.0 - distance,
            };
            (inside + 0.5).clamp(0.0, 1.0)
        });
    }

    fn chart(&mut self, area: &Area, lines: &[Vec<(f32, f32)>], color: Color) {
        /// In dots.
        const THICK: f32 = 2.0;
        let scale = self.scale;
        let place = |&(x, up): &Point| ((area.x + x * area.width) * scale, (area.y + (1.0 - up) * area.height) * scale);
        let lines: Vec<Vec<Point>> = lines.iter().map(|line| line.iter().map(place).collect()).collect();

        let bottom = self.pixels_of(area).bottom;
        for line in &lines {
            let [first, .., last] = line[..] else { continue };
            let (left, right) = (first.0.floor() as i32, last.0.ceil() as i32);
            let columns: Vec<(f32, f32)> = (left..right).map(|x| below(line, x as f32)).collect();
            self.mix(Pixels { left, right, top: (area.y * scale) as i32, bottom }, faded(color, 0.16), |x, y| {
                let (up, part) = columns[(x - left) as usize];
                (y as f32 + 1.0 - up).clamp(0.0, 1.0) * part
            });
        }

        let ends = |line: &[Point]| line.first().copied().zip(line.last().copied());
        let gaps = lines.windows(2).filter_map(|pair| Some((ends(&pair[0])?.1, ends(&pair[1])?.0))).collect();
        let known = lines.iter().flat_map(|line| line.windows(2).map(|pair| (pair[0], pair[1]))).collect();
        let (half, more) = (THICK * scale / 2.0, THICK);
        let around = self.pixels_of(&Area {
            x: area.x - more,
            y: area.y - more,
            width: area.width + 2.0 * more,
            height: area.height + 2.0 * more,
        });
        let pieces: [(Vec<(Point, Point)>, f32); 2] = [(gaps, 0.35), (known, 1.0)];
        for (pieces, part) in pieces {
            let nearest = nearest(around, &pieces, half + 1.0);
            self.mix(around, faded(color, part), |x, y| (half - nearest(x, y) + 0.5).clamp(0.0, 1.0));
        }
    }

    /// Brightest in its middle. It starts and ends just outside of the area.
    fn light(&mut self, area: Pixels, at: f32) {
        const COLOR: Color = 0x99ff_ffff;
        const HALF: f32 = 24.0;
        let half = HALF * self.scale;
        let middle = area.left as f32 - half + ((area.right - area.left) as f32 + 2.0 * half) * at;
        let radius = (area.bottom - area.top) as f32 / 2.0;
        self.mix(area, COLOR, |x, y| {
            let near = (1.0 - (x as f32 + 0.5 - middle).abs() / half).max(0.0);
            near * near * area.cover(radius, x, y)
        });
    }

    /// Every dot gets the same number of whole pixels. What is left over goes around the picture.
    fn picture(&mut self, area: &Area, picture: &picture::Picture, color: Color) {
        let place = self.pixels_of(area);
        let (width, height) = (picture::WIDTH as i32, picture::HEIGHT as i32);
        let dot = ((place.right - place.left) / width).min((place.bottom - place.top) / height);
        if dot == 0 {
            return;
        }
        let left = place.left + (place.right - place.left - dot * width) / 2;
        let top = place.top + (place.bottom - place.top - dot * height) / 2;
        let area = Pixels { left, top, right: left + dot * width, bottom: top + dot * height };
        self.mix(area, color, |x, y| {
            let at = ((y - top) / dot * width + (x - left) / dot) as usize;
            f32::from(picture[at / 8] >> (7 - at % 8) & 1)
        });
    }

    /// Adds a color to an area. `cover` tells how much of a pixel gets it.
    fn mix(&mut self, area: Pixels, color: Color, cover: impl Fn(i32, i32) -> f32) {
        let (width, height) = (self.width as i32, (self.pixels.len() / self.width) as i32);
        let strength = (color >> 24) as f32 / 255.0;
        for y in area.top.max(0)..area.bottom.min(height) {
            for x in area.left.max(0)..area.right.min(width) {
                let part = cover(x, y) * strength;
                if part > 0.0 {
                    let pixel = &mut self.pixels[(y * width + x) as usize];
                    *pixel = mixed(*pixel, color, part);
                }
            }
        }
    }

    /// The same for a box where `cover` only changes along a line in the first and last `edge` pixels. Everything
    /// between them gets the same, so it is much faster.
    fn mix_box(&mut self, area: Pixels, edge: i32, color: Color, cover: impl Fn(i32, i32) -> f32) {
        let (left, right) = (area.left + edge, area.right - edge);
        if left >= right {
            return self.mix(area, color, cover);
        }
        self.mix(Pixels { right: left, ..area }, color, &cover);
        self.mix(Pixels { left: right, ..area }, color, &cover);

        let height = (self.pixels.len() / self.width) as i32;
        let columns = left.clamp(0, self.width as i32) as usize..right.clamp(0, self.width as i32) as usize;
        let strength = (color >> 24) as f32 / 255.0;
        for y in area.top.max(0)..area.bottom.min(height) {
            let part = cover(left, y) * strength;
            let line = &mut self.pixels[y as usize * self.width..][columns.clone()];
            if part == 1.0 {
                line.fill(color & 0xff_ffff);
            } else if part > 0.0 {
                let mut mix = repeated(|old| mixed(old, color, part));
                line.iter_mut().for_each(|pixel| *pixel = mix(*pixel));
            }
        }
    }
}

/// Tells for each pixel in `area` how far it is from the nearest piece. Each piece only looks as far as `reach`.
fn nearest(area: Pixels, pieces: &[(Point, Point)], reach: f32) -> impl Fn(i32, i32) -> f32 {
    let width = (area.right - area.left).max(0);
    let mut nearest = vec![f32::INFINITY; (width * (area.bottom - area.top).max(0)) as usize];
    let index = move |x: i32, y: i32| ((y - area.top) * width + x - area.left) as usize;
    for &(from, to) in pieces {
        let first = |a: f32, b: f32| (a.min(b) - reach).floor() as i32;
        let end = |a: f32, b: f32| (a.max(b) + reach).ceil() as i32;
        for y in first(from.1, to.1).max(area.top)..end(from.1, to.1).min(area.bottom) {
            for x in first(from.0, to.0).max(area.left)..end(from.0, to.0).min(area.right) {
                let distance = distance((x as f32 + 0.5, y as f32 + 0.5), (from, to));
                let nearest = &mut nearest[index(x, y)];
                *nearest = nearest.min(distance);
            }
        }
    }
    move |x, y| nearest[index(x, y)]
}

/// How high a line is above the middle of the column of pixels that begins at `x`, and how much of this column is
/// between the ends of the line. The line goes from left to right.
fn below(line: &[Point], x: f32) -> (f32, f32) {
    let (first, last) = (line[0], line[line.len() - 1]);
    let part = (last.0.min(x + 1.0) - first.0.max(x)).clamp(0.0, 1.0);
    let middle = (x + 0.5).clamp(first.0, last.0);
    let next = line.partition_point(|point| point.0 < middle).clamp(1, line.len() - 1);
    let (from, to) = (line[next - 1], line[next]);
    let way = if to.0 > from.0 { ((middle - from.0) / (to.0 - from.0)).clamp(0.0, 1.0) } else { 1.0 };
    (from.1 + (to.1 - from.1) * way, part)
}

/// What a pixel becomes when `part` of it gets this color.
fn mixed(old: u32, color: Color, part: f32) -> u32 {
    let channel = |shift: u32| {
        let (old, new) = ((old >> shift & 0xff) as f32, (color >> shift & 0xff) as f32);
        ((old + (new - old) * part).round() as u32) << shift
    };
    channel(0) | channel(8) | channel(16)
}

/// Pixels beside each other are often the same. Then the last answer is good for the next one too.
fn repeated<T: Copy + PartialEq>(answer: impl Fn(T) -> u32) -> impl FnMut(T) -> u32 {
    let mut last = None;
    move |question| match last {
        Some((asked, answered)) if asked == question => answered,
        _ => {
            let answered = answer(question);
            last = Some((question, answered));
            answered
        }
    }
}
