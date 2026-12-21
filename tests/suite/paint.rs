use battery_hud::paint::{Canvas, Icon};
use battery_hud::panel::{Area, Shape};

const PAPER: u32 = 0x00ff_ffff;
const INK: u32 = 0xff00_0000;

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area { x, y, width, height }
}

/// Draws black on white, `scale` pixels for every dot. Returns how black each pixel is, from 0 to 255.
fn drawn(size: usize, scale: f32, shape: &Shape) -> Vec<Vec<u8>> {
    let mut pixels = vec![PAPER; size * size];
    Canvas::new(&mut pixels, size, scale).draw(shape);
    pixels.chunks(size).map(|row| row.iter().map(|pixel| 255 - (pixel & 0xff) as u8).collect()).collect()
}

fn ink(pixels: &[Vec<u8>]) -> f32 {
    pixels.iter().flatten().map(|&p| p as f32 / 255.0).sum()
}

fn fill(area: Area, radius: f32) -> Shape {
    Shape::Fill { area, radius, color: INK }
}

#[test]
fn boxes_have_sharp_edges() {
    for (scale, first, last) in [(1.0, 2, 7), (1.25, 3, 9), (1.5, 3, 11), (2.0, 4, 15)] {
        let pixels = drawn(20, scale, &fill(area(2.0, 2.0, 6.0, 6.0), 0.0));
        for (y, row) in pixels.iter().enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                let inside = (first..=last).contains(&x) && (first..=last).contains(&y);
                assert_eq!(pixel, if inside { 255 } else { 0 }, "{x}, {y} at {scale}");
            }
        }
    }
}

#[test]
fn corners_are_round_and_smooth() {
    let pixels = drawn(20, 1.0, &fill(area(0.0, 0.0, 20.0, 20.0), 10.0));
    let circle = std::f32::consts::PI * 100.0;
    assert!((ink(&pixels) - circle).abs() < 3.0, "{} instead of {circle}", ink(&pixels));
    assert_eq!((pixels[0][0], pixels[10][10], pixels[0][10]), (0, 255, pixels[10][0]));
    assert!(pixels.iter().flatten().any(|&p| p > 0 && p < 255));
    for (y, row) in pixels.iter().enumerate() {
        for (x, &pixel) in row.iter().enumerate() {
            assert_eq!(pixel, pixels[19 - y][x], "the same from below");
            assert_eq!(pixel, pixels[x][y], "the same from the side");
        }
    }
}

#[test]
fn see_through_colors_mix_with_what_is_below() {
    let pixels = drawn(4, 1.0, &Shape::Fill { area: area(0.0, 0.0, 4.0, 4.0), radius: 0.0, color: 0x8000_0000 });
    assert_eq!(pixels[1][1], 128);
}

/// Thinner lines disappear, thicker ones look heavy.
#[test]
fn borders_and_lines_are_a_whole_pixel() {
    for (scale, thick) in [(1.0, 1), (1.25, 1), (1.5, 1), (2.0, 2)] {
        let border = drawn(24, scale, &Shape::Border { area: area(0.0, 0.0, 8.0, 8.0), radius: 0.0, color: INK });
        let filled: Vec<bool> = border[5].iter().map(|&p| p == 255).collect();
        assert_eq!(filled.iter().filter(|&&f| f).count(), 2 * thick, "border at {scale}");
        assert_eq!((border[5][0], border[5][thick]), (255, 0), "border at {scale}");
        let line = drawn(24, scale, &Shape::Line { x: 0.0, y: 3.0, width: 8.0, color: INK });
        assert_eq!(line.iter().filter(|row| row[4] == 255).count(), thick, "line at {scale}");
        assert_eq!(line.iter().filter(|row| row[4] > 0).count(), thick, "line at {scale}");
    }
}

#[test]
fn every_icon_can_be_drawn_and_looks_different() {
    let icons = [
        Icon::Mouse,
        Icon::Keyboard,
        Icon::Headset,
        Icon::Earbuds,
        Icon::Refresh,
        Icon::Settings,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Back,
        Icon::Bolt,
        Icon::Download,
    ];
    let all = icons.map(|icon| drawn(26, 1.0, &Shape::Icon { icon, area: area(1.0, 1.0, 24.0, 24.0), color: INK }));
    for (index, icon) in all.iter().enumerate() {
        assert!((20.0..200.0).contains(&ink(icon)), "{:?} has {}", icons[index], ink(icon));
        assert!(icon.iter().all(|row| row[0] == 0 && row[25] == 0), "{:?} is cut off", icons[index]);
        assert!(all[..index].iter().all(|other| other != icon), "{:?}", icons[index]);
    }
}

/// A stroke is 1.7 wide in a drawing of 24 dots.
#[test]
fn strokes_have_the_right_width_and_the_bolt_is_filled() {
    let mouse = drawn(24, 1.0, &Shape::Icon { icon: Icon::Mouse, area: area(0.0, 0.0, 24.0, 24.0), color: INK });
    let across: f32 = mouse[12][..12].iter().map(|&p| p as f32 / 255.0).sum();
    assert!((across - 1.7).abs() < 0.15, "{across}");
    let bolt = drawn(24, 1.0, &Shape::Icon { icon: Icon::Bolt, area: area(0.0, 0.0, 24.0, 24.0), color: INK });
    assert_eq!((bolt[12][12], bolt[3][3], bolt[20][20]), (255, 0, 0));
}

#[test]
fn the_picture_keeps_every_dot() {
    let mut picture = [0; 640];
    (picture[0], picture[639], picture[16]) = (0x80, 1, 0x40); // both corners, and one dot down and right
    let picture = Box::new(picture);
    for (scale, dot, left, top) in [(1.0, 2, 0, 0), (1.5, 3, 0, 0), (2.0, 4, 0, 0), (1.25, 2, 32, 10)] {
        let size = (256.0 * scale) as usize;
        let place = area(0.0, 0.0, 256.0, 80.0);
        let pixels = drawn(size, scale, &Shape::Picture { area: place, picture: picture.clone(), color: INK });
        assert_eq!(ink(&pixels), (3 * dot * dot) as f32, "at {scale}");
        assert_eq!(pixels[top][left], 255, "at {scale}");
        assert_eq!(pixels[top + dot][left + dot], 255, "at {scale}");
        assert_eq!(pixels[top + 40 * dot - 1][left + 128 * dot - 1], 255, "at {scale}");
    }
}

/// The window can be smaller than the panel when the screen is small.
#[test]
fn nothing_happens_outside() {
    for at in [area(-5.0, -5.0, 8.0, 8.0), area(14.0, 14.0, 40.0, 40.0), area(50.0, -90.0, 5.0, 5.0)] {
        for shape in [
            fill(at, 3.0),
            Shape::Border { area: at, radius: 3.0, color: INK },
            Shape::Icon { icon: Icon::Eye, area: at, color: INK },
            Shape::Line { x: at.x, y: at.y, width: 80.0, color: INK },
            Shape::Picture { area: at, picture: Box::new([255; 640]), color: INK },
        ] {
            drawn(16, 1.0, &shape);
        }
    }
}
