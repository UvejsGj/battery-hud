//! What is in the panel that opens near the clock. `flyout` shows it and passes on the clicks.

use crate::battery_life::{self, Life};
use crate::display::{self, Entry};
use crate::glide::{Device, Glide, Thing};
use crate::history::{Clock, DAYS};
use crate::menu::{Action, LOW_BATTERY, Menu, PAGE_SECONDS, SCREEN_OFF, TRAY_ICONS, Update, numbers, percent};
use crate::model::{Kind, Level};
use crate::paint::Icon;
use crate::picture::{self, Picture};
use crate::settings::{Change, TrayIcon};
use crate::updater::Report;
use std::time::Duration;

/// All sizes are for a screen without scaling.
pub const WIDTH: f32 = 360.0;
const LEFT: f32 = 16.0;
const INNER: f32 = WIDTH - 2.0 * LEFT;
const GAP: f32 = 12.0;

/// Where the text and the bar of a device begin and end.
const TEXT: f32 = LEFT + 46.0;
const TEXT_END: f32 = LEFT + 278.0;

/// The height of a device, and of one with parts or hours below the bar.
const ROW: f32 = 56.0;
const HIGH_ROW: f32 = 74.0;

/// Where everything on the page of a device begins, and how wide it is.
const PAGE_LEFT: f32 = LEFT + 13.0;
const PAGE_WIDTH: f32 = INNER - 2.0 * 13.0;

/// How long most things take to get to their new place.
pub const QUICK: Duration = Duration::from_millis(200);
const BAR_TIME: Duration = Duration::from_millis(450);

/// The pages of the panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Devices,
    Device(Device),
    Settings,
    /// For telling GitHub what is missing.
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    pub fn overlaps(&self, other: &Area) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area { x, y, width, height }
}

/// Red, green and blue in the lower bytes. The highest one is 0xff unless something shines through.
pub type Color = u32;

/// Lets less of a color be seen.
pub fn faded(color: Color, part: f32) -> Color {
    let strength = (color >> 24) as f32 * part;
    (strength.round() as u32) << 24 | color & 0xff_ffff
}

/// Goes from one color (0) to another one (1).
fn between(from: Color, to: Color, part: f32) -> Color {
    let channel = |shift: u32| {
        let (from, to) = ((from >> shift & 0xff) as f32, (to >> shift & 0xff) as f32);
        ((from + (to - from) * part).round() as u32) << shift
    };
    channel(24) | channel(16) | channel(8) | channel(0)
}

#[derive(Debug, PartialEq)]
pub struct Colors {
    pub panel: Color,
    pub card: Color,
    pub border: Color,
    pub line: Color,
    pub control: Color,
    pub text: Color,
    /// For text that matters less.
    pub text2: Color,
    /// The empty part of a battery.
    pub track: Color,
    pub ok: Color,
    pub ok_soft: Color,
    pub low: Color,
    /// For text on `ok`.
    pub on_accent: Color,
    /// Goes over a button that the mouse points at.
    pub hover: Color,
}

impl Colors {
    pub const LIGHT: Colors = Colors {
        panel: 0xfff3_f3f3,
        card: 0xffff_ffff,
        border: 0x0f00_0000,
        line: 0xffe5_e5e5,
        control: 0xfffb_fbfb,
        text: 0xff1a_1a1a,
        text2: 0xff5c_5c5c,
        track: 0xffe1_e6e4,
        ok: 0xff0e_7458,
        ok_soft: 0xffdd_efe9,
        low: 0xffc4_2b1c,
        on_accent: 0xffff_ffff,
        hover: 0x0f00_0000,
    };
    pub const DARK: Colors = Colors {
        panel: 0xff20_2020,
        card: 0xff2d_2d2d,
        border: 0x12ff_ffff,
        line: 0xff1a_1a1a,
        control: 0xff37_3737,
        text: 0xffff_ffff,
        text2: 0xffc7_c7c7,
        track: 0xff45_4b49,
        ok: 0xff4c_c29c,
        ok_soft: 0xff1c_3a31,
        low: 0xffff_8a7a,
        on_accent: 0xff06_251c,
        hover: 0x14ff_ffff,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Font {
    Title,
    Strong,
    Normal,
    Small,
    /// For the level on the page of a device.
    Big,
}

impl Font {
    pub fn size(self) -> f32 {
        match self {
            Font::Title => 14.0,
            Font::Strong | Font::Normal => 13.0,
            Font::Small => 11.5,
            Font::Big => 26.0,
        }
    }

    pub fn is_bold(self) -> bool {
        matches!(self, Font::Title | Font::Strong | Font::Big)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, PartialEq)]
pub enum Shape {
    Fill { area: Area, radius: f32, color: Color },
    /// The edge of a box.
    Border { area: Area, radius: f32, color: Color },
    Line { x: f32, y: f32, width: f32, color: Color },
    /// Whole turns look the same as none.
    Icon { icon: Icon, area: Area, color: Color, turn: f32 },
    Picture { area: Area, picture: Box<Picture>, color: Color },
    /// The points go from 0 at the left to 1 at the right, and from 0 at the bottom to 1 at the top. Nobody knows what
    /// was between two lines.
    Chart { area: Area, lines: Vec<Vec<(f32, f32)>>, color: Color },
    /// Runs along the full part of a battery, from 0 to 1.
    Light { area: Area, at: f32 },
    /// `low` makes it red.
    Logo { area: Area, low: bool },
    /// In the middle of `area` from top to bottom, or from its top on if it can `wrap`.
    Text { text: String, area: Area, font: Font, color: Color, align: Align, wrap: bool },
}

/// What a click in the panel does.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    Open(Screen),
    Do(Action),
}

#[derive(Debug, PartialEq)]
pub struct Button {
    pub area: Area,
    pub radius: f32,
    pub click: Click,
}

#[derive(Debug, PartialEq)]
pub struct View {
    pub height: f32,
    /// From the lowest to the highest one.
    pub shapes: Vec<Shape>,
    /// From top to bottom.
    pub buttons: Vec<Button>,
    /// The full parts of the batteries that charge. A light runs along them.
    pub lights: Vec<Area>,
}

impl View {
    pub fn button(&self, click: &Click) -> Option<&Button> {
        self.buttons.iter().find(|button| button.click == *click)
    }

    /// What a click at this place does.
    pub fn click_at(&self, x: f32, y: f32) -> Option<&Click> {
        self.buttons.iter().find(|button| button.area.contains(x, y)).map(|button| &button.click)
    }

    /// The button after or before this one. After the last one comes the first one.
    pub fn next(&self, click: Option<&Click>, forward: bool) -> Option<&Click> {
        let count = self.buttons.len();
        let at = click.and_then(|click| self.buttons.iter().position(|button| button.click == *click));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, true) => 0,
            (None, false) => count.saturating_sub(1),
        };
        self.buttons.get(next).map(|button| &button.click)
    }
}

/// Tells how wide a text is.
pub type Measure<'a> = &'a dyn Fn(&str, Font) -> f32;

pub fn view(
    screen: Screen,
    menu: &Menu,
    report: &Report,
    autostart: bool,
    colors: &Colors,
    glide: &mut Glide,
    measure: Measure,
) -> View {
    let (shapes, buttons, lights) = (Vec::new(), Vec::new(), Vec::new());
    let mut view = Builder { colors, glide, measure, y: GAP, shapes, buttons, lights };
    match screen {
        Screen::Devices => view.devices(menu, report),
        Screen::Device(device) => view.page(device, menu, report),
        Screen::Settings => view.settings(menu, autostart),
        Screen::Missing => view.missing(menu.facts.as_deref()),
    }
    View { height: view.y - GAP + LEFT, shapes: view.shapes, buttons: view.buttons, lights: view.lights }
}

/// A device in the panel.
struct Row<'a> {
    entry: &'a Entry,
    device: Device,
    hidden: bool,
    hours: Option<String>,
    height: f32,
    /// How much of it can be seen, from 0 for a hidden device to 1.
    shown: f32,
}

/// Everything goes below what is there already. Every block leaves a gap after itself.
struct Builder<'a> {
    colors: &'a Colors,
    glide: &'a mut Glide,
    measure: Measure<'a>,
    y: f32,
    shapes: Vec<Shape>,
    buttons: Vec<Button>,
    lights: Vec<Area>,
}

impl Builder<'_> {
    fn devices(&mut self, menu: &Menu, report: &Report) {
        let y = self.y;
        self.shapes.push(Shape::Logo { area: area(LEFT, y + 6.0, 20.0, 20.0), low: report.low });
        self.text("Battery HUD", area(LEFT + 26.0, y, 220.0, 32.0), Font::Title, self.colors.text, Align::Left);
        self.icon_button(Icon::Refresh, LEFT + 258.0, y, self.colors.text, Click::Do(Action::Refresh));
        if let Some(Shape::Icon { turn, .. }) = self.shapes.last_mut() {
            *turn = self.glide.part(&Thing::Refresh);
        }
        self.icon_button(Icon::Settings, LEFT + 296.0, y, self.colors.text, Click::Open(Screen::Settings));
        self.y += 32.0 + GAP;

        self.offer(&menu.update);

        if report.all.iter().all(|entry| entry.name.is_none()) {
            let help = "Switch your mouse on, or check that its receiver is plugged in.";
            self.message("No devices found yet", help, 2);
        } else {
            if report.reached {
                self.keyboard(report);
            } else {
                let help = "You still see your batteries here. Plug the keyboard in to see them there too.";
                self.message("No keyboard with a screen found", help, 2);
            }
            self.device_card(menu, report);
        }

        const LINK: &str = "Something missing?";
        let width = (self.measure)(LINK, Font::Small) + 24.0;
        let link = area(LEFT + (INNER - width) / 2.0, self.y - 4.0, width, 28.0);
        self.text(LINK, link, Font::Small, self.colors.text2, Align::Center);
        self.button(link, 4.0, Click::Open(Screen::Missing));
        self.y += 24.0 + GAP;
    }

    fn device_card(&mut self, menu: &Menu, report: &Report) {
        let mut rows: Vec<Row> = Vec::new();
        for entry in &report.all {
            let same = rows.iter().filter(|row| row.entry.name() == entry.name()).count();
            let device = (entry.name().to_string(), same);
            let hidden = menu.settings.hidden_devices.iter().any(|name| name == entry.name());
            let hours = report.life.get(entry.name()).and_then(|life| life.left).map(battery_life::text);
            let height = if !hidden && (entry.parts.is_some() || hours.is_some()) { HIGH_ROW } else { ROW };
            let shown = if hidden { 0.0 } else { 1.0 };
            rows.push(Row {
                height: self.glide.to(Thing::Row(device.clone()), height, height, QUICK),
                shown: self.glide.to(Thing::Shown(device.clone()), shown, shown, QUICK),
                entry,
                device,
                hidden,
                hours,
            });
        }
        self.card(&rows.iter().map(|row| row.height).collect::<Vec<_>>());
        for row in rows {
            self.device(row, menu.settings.low_battery_percent);
        }
        self.y += GAP;
    }

    /// Returns whether there is an update.
    fn offer(&mut self, update: &Update) -> bool {
        match update {
            Update::Available { version, news } => self.update(&ready(version), news, true),
            Update::Installing => self.update("Updating...", &[], false),
            _ => return false,
        }
        true
    }

    fn update(&mut self, text: &str, news: &[String], can_be_chosen: bool) {
        const LINE: f32 = 16.0;
        const NEWS: f32 = LEFT + 53.0;
        const NEWS_WIDTH: f32 = INNER - 53.0 - 12.0;
        let (y, colors) = (self.y, self.colors);
        let news = self.beginning(news, NEWS_WIDTH - 1.0);
        let below: f32 = news.iter().map(|lines| lines.len() as f32 * LINE + 4.0).sum();
        let height = if news.is_empty() { 46.0 } else { 42.0 + below + 30.0 };
        self.fill(area(LEFT, y, INNER, height), 8.0, colors.ok_soft);
        self.icon(Icon::Download, area(LEFT + 12.0, y + 13.0, 20.0, 20.0), colors.ok);
        self.text(text, area(LEFT + 42.0, y + 8.0, 190.0, 30.0), Font::Strong, colors.text, Align::Left);
        if can_be_chosen {
            let button = area(LEFT + 245.0, y + 8.0, 75.0, 30.0);
            self.fill(button, 4.0, colors.ok);
            self.text("Update", button, Font::Strong, colors.on_accent, Align::Center);
            self.button(button, 4.0, Click::Do(Action::Update));
        }

        let mut at = y + 42.0;
        for lines in &news {
            self.fill(area(LEFT + 42.0, at + 6.0, 4.0, 4.0), 2.0, colors.text2);
            for line in lines {
                self.text(line, area(NEWS, at, NEWS_WIDTH, LINE), Font::Small, colors.text2, Align::Left);
                at += LINE;
            }
            at += 4.0;
        }
        if !news.is_empty() {
            const MORE: &str = "Read more";
            let more = area(LEFT + 34.0, at, (self.measure)(MORE, Font::Small) + 16.0, 24.0);
            self.text(MORE, more, Font::Small, colors.ok, Align::Center);
            self.button(more, 4.0, Click::Do(Action::ReadMore));
        }
        self.y += height + GAP;
    }

    /// The first lines of the first points, each at most this wide.
    fn beginning(&self, points: &[String], width: f32) -> Vec<Vec<String>> {
        const POINTS: usize = 3;
        const LINES: usize = 2;
        let is_wide = |line: &str| (self.measure)(line, Font::Small) > width;
        let mut points: Vec<_> = points.iter().take(POINTS).map(|point| self.lines(point, Font::Small, width)).collect();
        for lines in points.iter_mut().filter(|lines| lines.len() > LINES) {
            lines.truncate(LINES);
            let mut words: Vec<&str> = lines[LINES - 1].split(' ').collect();
            while words.len() > 1 && is_wide(&(words.join(" ") + "...")) {
                words.pop();
            }
            lines[LINES - 1] = words.join(" ").trim_end_matches(['.', ',', ':']).to_string() + "...";
        }
        points
    }

    /// Where people can look for an update right now.
    fn check(&mut self, update: &Update) {
        let text = match update {
            Update::Checking => "Checking...",
            Update::Newest => "You're up to date",
            Update::Unreachable => "GitHub did not answer",
            _ => "New version?",
        };
        self.card(&[40.0]);
        let place = area(LEFT + 13.0, self.y + 10.0, 173.0, 20.0);
        self.text(text, place, Font::Strong, self.colors.text, Align::Left);
        if update.can_check() {
            self.small_button("Check for updates", area(LEFT + 194.0, self.y + 6.0, 122.0, 28.0), Action::Check);
        }
        self.y += 41.0 + GAP;
    }

    /// The part of the keyboard with the screen, and below what is on it.
    fn keyboard(&mut self, report: &Report) {
        const KEYS: Color = 0xff33_3837;
        let y = self.y;
        self.fill(area(LEFT, y, INNER, 104.0), 8.0, 0xff13_1615);
        self.fill(area(LEFT + 8.0, y + 8.0, 268.0, 88.0), 5.0, 0xff05_080a);
        let picture = Box::new(picture::draw(&report.page));
        let place = area(LEFT + 14.0, y + 12.0, 256.0, 80.0);
        self.shapes.push(Shape::Picture { area: place, picture, color: 0xffdc_ebf2 });
        self.fill(area(LEFT + 292.0, y + 10.0, 20.0, 52.0), 5.0, KEYS);
        for ridge in 0..7 {
            self.fill(area(LEFT + 295.0, y + 15.0 + 6.5 * ridge as f32, 14.0, 2.0), 1.0, 0xff5c_6361);
        }
        self.fill(area(LEFT + 292.0, y + 74.0, 20.0, 20.0), 6.0, KEYS);

        let page = &report.page;
        let caption = if report.shown.is_empty() {
            "All devices are hidden".into()
        } else if page.count > 1 {
            let next: Vec<&str> = display::page(&report.shown, page.number + 1).iter().map(Entry::name).collect();
            format!("On your keyboard now. Next: {}", next.join(", "))
        } else {
            "On your keyboard now".into()
        };
        self.text(&caption, area(LEFT, y + 110.0, INNER, 16.0), Font::Small, self.colors.text2, Align::Left);
        self.y += 126.0 + GAP;
    }

    fn message(&mut self, title: &str, help: &str, lines: u8) {
        let help_height = 19.0 * f32::from(lines);
        self.card(&[54.0 + help_height]);
        let y = self.y;
        self.text(title, area(LEFT + 17.0, y + 16.0, 294.0, 18.0), Font::Strong, self.colors.text, Align::Left);
        self.shapes.push(Shape::Text {
            text: help.into(),
            area: area(LEFT + 17.0, y + 38.0, 294.0, help_height),
            font: Font::Normal,
            color: self.colors.text2,
            align: Align::Left,
            wrap: true,
        });
        self.y += 55.0 + help_height + GAP;
    }

    fn device(&mut self, row: Row, low_battery: u8) {
        let Row { entry, device, hidden, hours, height, shown } = row;
        let (y, colors) = (self.y, self.colors);
        // Up to the eye, without the edge of the card.
        self.button(area(LEFT + 1.0, y, 287.0, height), 7.0, Click::Open(Screen::Device(device.clone())));
        let icon = match entry.kind {
            Kind::Mouse => Icon::Mouse,
            Kind::Keyboard => Icon::Keyboard,
            Kind::Headset => Icon::Headset,
            Kind::Controller => Icon::Controller,
            Kind::Earbuds => Icon::Earbuds,
        };
        let color = between(colors.text2, colors.text, shown);
        self.icon(icon, area(LEFT + 12.0, y + height / 2.0 - 11.0, 22.0, 22.0), color);
        let eye = if hidden { Icon::EyeOff } else { Icon::Eye };
        let click = Click::Do(Action::Change(Change::ShowDevice(entry.name().into())));
        self.icon_button(eye, LEFT + 290.0, y + height / 2.0 - 16.0, colors.text2, click);

        let mut end = TEXT_END;
        let mut line = area(TEXT, y + 18.0 - 7.0 * shown, 0.0, 20.0);
        if shown > 0.0 {
            // What is below the bar comes and goes with the room for it.
            let below = shown * ((height - ROW) / (HIGH_ROW - ROW)).clamp(0.0, 1.0);
            end = self.levels(entry, device, hours, (shown, below), low_battery);
        }
        if shown < 1.0 {
            let color = faded(colors.text2, 1.0 - shown);
            end = end.min(self.text_before(TEXT_END, y + 18.0, "Not on the keyboard", Font::Small, color));
        }
        line.width = end - 8.0 - TEXT;
        self.text(entry.name(), line, Font::Strong, color, Align::Left);
        self.y += height + 1.0;
    }

    /// The bars and what they stand for. Returns where the room for the name ends. `shown` tells how much can be seen,
    /// and how much of what is below the bars.
    fn levels(
        &mut self,
        entry: &Entry,
        device: Device,
        hours: Option<String>,
        (shown, below): (f32, f32),
        low_battery: u8,
    ) -> f32 {
        let (y, colors) = (self.y, self.colors);
        let (text2, ok) = (faded(colors.text2, shown), faded(colors.ok, shown));
        let number = |low| if low { colors.low } else { colors.text };
        let mut end = TEXT_END;
        let line = y + 11.0;
        if let Some([left, right, case]) = entry.parts {
            const WIDTH: f32 = (TEXT_END - TEXT - 2.0 * 12.0) / 3.0;
            if let Some(hours) = hours {
                end = self.text_before(end, line, &hours, Font::Small, text2);
            }
            // The keyboard does not warn about the case either.
            let limits = [low_battery, low_battery, 0];
            for (index, (name, level)) in [("Left", left), ("Right", right), ("Case", case)].into_iter().enumerate() {
                let x = TEXT + index as f32 * (WIDTH + 12.0);
                let low = level.is_low(limits[index]);
                self.bar(area(x, y + 36.0, WIDTH, 6.0), level, low, Thing::Bar(device.clone(), index), shown);
                let color = faded(number(low), below);
                let mut start = self.text_before(x + WIDTH, y + 45.0, &text(level), Font::Small, color);
                if level.charging {
                    start -= 11.0;
                    self.icon(Icon::Bolt, area(start, y + 50.0, 10.0, 10.0), faded(colors.ok, below));
                }
                let place = area(x, y + 45.0, start - x, 20.0);
                self.text(name, place, Font::Small, faded(colors.text2, below), Align::Left);
            }
            return end;
        }
        let low = entry.level.is_low(low_battery);
        self.bar(area(TEXT, y + 38.0, TEXT_END - TEXT, 6.0), entry.level, low, Thing::Bar(device, 0), shown);
        end = self.text_before(end, line, &text(entry.level), Font::Title, faded(number(low), shown)) - 6.0;
        if low {
            end = self.text_before(end, line, "Low", Font::Small, faded(colors.low, shown));
        } else if entry.level.charging {
            end = self.text_before(end, line, "Charging", Font::Small, text2) - 20.0;
            self.icon(Icon::Bolt, area(end, line + 3.0, 14.0, 14.0), ok);
        }
        if let Some(hours) = hours {
            let place = area(TEXT, y + 47.0, TEXT_END - TEXT, 20.0);
            self.text(&hours, place, Font::Small, faded(colors.text2, below), Align::Left);
        }
        end
    }

    fn bar(&mut self, place: Area, level: Level, low: bool, bar: Thing, shown: f32) {
        self.fill(place, 3.0, faded(self.colors.track, shown));
        if let Some(percent) = level.percent {
            let percent = self.glide.to(bar, 0.0, percent.min(100).into(), BAR_TIME);
            // Never shorter than its round ends.
            let full = Area { width: (place.width * percent / 100.0).max(place.height), ..place };
            self.fill(full, 3.0, faded(if low { self.colors.low } else { self.colors.ok }, shown));
            if level.charging && shown == 1.0 {
                self.lights.push(full);
            }
        }
    }

    /// The page of one device.
    fn page(&mut self, device: Device, menu: &Menu, report: &Report) {
        let (name, settings) = (device.0.clone(), &menu.settings);
        self.back(&name);
        let Some(entry) = report.all.iter().filter(|entry| entry.name() == name).nth(device.1) else {
            return self.message("Not here right now", "Switch it on, or bring it closer.", 1);
        };
        let nothing = Life::default();
        let life = report.life.get(&name).unwrap_or(&nothing);
        self.level(entry, device, settings.low_battery_percent);
        self.chart(life, entry.level, report.clock);
        self.facts(life, entry.level, report.clock);

        let is_hidden = settings.hidden_devices.contains(&name);
        if settings.tray_icon != TrayIcon::Logo && !is_hidden {
            self.card(&[55.0]);
            let is_chosen = settings.tray_device.as_ref() == Some(&name);
            let choose = Action::Change(Change::TrayDevice(name));
            self.switch("Show in the tray icon", Some("Unless another battery is low"), is_chosen, choose);
            self.y += GAP;
        }
    }

    /// How full the battery is, or all three of them.
    fn level(&mut self, entry: &Entry, device: Device, low_battery: u8) {
        let colors = self.colors;
        let number = |low| if low { colors.low } else { colors.text };
        let height = if entry.parts.is_some() { 88.0 } else { 74.0 };
        self.card(&[height]);
        let y = self.y;
        if let Some([left, right, case]) = entry.parts {
            const WIDTH: f32 = (PAGE_WIDTH - 2.0 * 16.0) / 3.0;
            let limits = [low_battery, low_battery, 0]; // as in `levels`
            for (index, (name, level)) in [("Left", left), ("Right", right), ("Case", case)].into_iter().enumerate() {
                let x = PAGE_LEFT + index as f32 * (WIDTH + 16.0);
                let low = level.is_low(limits[index]);
                let width = (self.measure)(&text(level), Font::Big);
                self.text(&text(level), area(x, y + 10.0, WIDTH, 34.0), Font::Big, number(low), Align::Left);
                if level.charging {
                    self.icon(Icon::Bolt, area(x + width + 3.0, y + 20.0, 14.0, 14.0), colors.ok);
                }
                self.bar(area(x, y + 50.0, WIDTH, 6.0), level, low, Thing::Bar(device.clone(), index), 1.0);
                self.text(name, area(x, y + 61.0, WIDTH, 18.0), Font::Small, colors.text2, Align::Left);
            }
        } else {
            let (level, low) = (entry.level, entry.level.is_low(low_battery));
            self.text(&text(level), area(PAGE_LEFT, y + 10.0, 120.0, 34.0), Font::Big, number(low), Align::Left);
            let end = PAGE_LEFT + PAGE_WIDTH;
            if level.percent.is_none() {
                self.text_before(end, y + 17.0, "Asleep or switched off", Font::Normal, colors.text2);
            } else if level.charging {
                let start = self.text_before(end, y + 17.0, "Charging", Font::Normal, colors.text2);
                self.icon(Icon::Bolt, area(start - 20.0, y + 20.0, 14.0, 14.0), colors.ok);
            } else if low {
                self.text_before(end, y + 17.0, "Low", Font::Normal, colors.low);
            }
            self.bar(area(PAGE_LEFT, y + 52.0, PAGE_WIDTH, 6.0), level, low, Thing::Bar(device, 0), 1.0);
        }
        self.y += height + 1.0 + GAP;
    }

    /// How full the battery was over the last days.
    fn chart(&mut self, life: &Life, level: Level, clock: Clock) {
        const HEIGHT: f32 = 96.0;
        const DAY: f32 = 38.0;
        let colors = self.colors;
        let days = DAYS as f32;
        let found = life.history.lines(clock);
        // Without this a new chart looks as if something is broken.
        let is_new = found.iter().flatten().all(|(at, _)| *at >= days - 1.0);
        let top = if is_new { 60.0 } else { 42.0 };
        let height = top + HEIGHT + 34.0;
        self.card(&[height]);
        let y = self.y;
        self.text("Last 7 days", area(PAGE_LEFT, y + 12.0, PAGE_WIDTH, 18.0), Font::Strong, colors.text, Align::Left);
        if is_new {
            let help = "Starts today and fills up while the app runs";
            self.text(help, area(PAGE_LEFT, y + 31.0, PAGE_WIDTH, 16.0), Font::Small, colors.text2, Align::Left);
        }

        let place = area(PAGE_LEFT, y + top, DAY * days, HEIGHT);
        for (part, name) in [(0.0, "100%"), (0.5, "50%"), (1.0, "0%")] {
            let at = place.y + place.height * part;
            self.shapes.push(Shape::Line { x: place.x, y: at, width: place.width, color: colors.line });
            let end = PAGE_LEFT + PAGE_WIDTH;
            let start = place.x + place.width + 4.0;
            self.text(name, area(start, at - 8.0, end - start, 16.0), Font::Small, colors.text2, Align::Right);
        }
        for (index, name) in clock.days().into_iter().enumerate() {
            let day = area(place.x + DAY * index as f32, place.y + HEIGHT + 7.0, DAY, 16.0);
            self.text(name, day, Font::Small, colors.text2, Align::Center);
        }

        let part = |(at, percent): &(f32, u8)| (at / days, f32::from(*percent) / 100.0);
        let lines: Vec<Vec<(f32, f32)>> = found.iter().map(|line| line.iter().map(part).collect()).collect();
        let last = lines.last().and_then(|line| line.last()).copied();
        self.shapes.push(Shape::Chart { area: place, lines, color: colors.ok });
        if let Some((x, up)) = last.filter(|_| level.percent.is_some()) {
            let (x, y) = (place.x + x * place.width, place.y + (1.0 - up) * place.height);
            self.fill(area(x - 6.0, y - 6.0, 12.0, 12.0), 6.0, colors.card); // keeps it apart from the line
            self.fill(area(x - 4.0, y - 4.0, 8.0, 8.0), 4.0, colors.ok);
        }
        self.y += height + 1.0 + GAP;
    }

    fn facts(&mut self, life: &Life, level: Level, clock: Clock) {
        const FULL: &str = "A full charge lasts";
        let charged = match life.charged {
            _ if level.charging => "Charging now".into(),
            Some(time) => clock.ago(time),
            None => "Not seen yet".into(),
        };
        let mut rows: Vec<(&str, String, Option<&str>)> = Vec::new();
        rows.extend(life.left.map(|hours| ("Time left", battery_life::rounded(hours), None)));
        rows.push(match life.full {
            Some(hours) => (FULL, battery_life::rounded(hours), Some("Only counts while your PC is on")),
            None => (FULL, "Not known yet".into(), Some("The app learns this while you use it")),
        });
        rows.push(("Last charged", charged, None));

        let heights: Vec<f32> = rows.iter().map(|(_, _, help)| if help.is_some() { 55.0 } else { 40.0 }).collect();
        self.card(&heights);
        let colors = self.colors;
        for ((title, value, help), height) in rows.into_iter().zip(heights) {
            let y = self.y;
            let start = self.text_before(PAGE_LEFT + PAGE_WIDTH, y + 10.0, &value, Font::Normal, colors.text);
            let place = area(PAGE_LEFT, y + 11.0, start - 8.0 - PAGE_LEFT, 18.0);
            self.text(title, place, Font::Strong, colors.text, Align::Left);
            if let Some(help) = help {
                self.text(help, area(PAGE_LEFT, y + 30.0, PAGE_WIDTH, 16.0), Font::Small, colors.text2, Align::Left);
            }
            self.y += height + 1.0;
        }
        self.y += GAP;
    }

    /// The top of the pages that the first one leads to.
    fn back(&mut self, title: &str) {
        self.icon_button(Icon::Back, LEFT, self.y, self.colors.text, Click::Open(Screen::Devices));
        self.text(title, area(LEFT + 40.0, self.y, 280.0, 32.0), Font::Title, self.colors.text, Align::Left);
        self.y += 32.0 + GAP;
    }

    fn missing(&mut self, facts: Option<&[String]>) {
        const LINE: f32 = 16.0;
        let colors = self.colors;
        self.back("Something missing?");
        let help = "Your browser opens with the text below. Add what is missing, then send it there. \
                    You need a GitHub account.";
        self.message("Report it on GitHub", help, 3);

        let lines: Vec<String> = match facts {
            Some(facts) => facts.iter().flat_map(|fact| self.lines(fact, Font::Small, 294.0)).collect(),
            None => vec!["Looking for your devices...".into()],
        };
        let height = 24.0 + LINE * lines.len() as f32;
        self.card(&[height]);
        for (index, line) in lines.iter().enumerate() {
            let place = area(LEFT + 17.0, self.y + 12.0 + LINE * index as f32, 294.0, LINE);
            self.text(line, place, Font::Small, colors.text, Align::Left);
        }
        self.y += height + 1.0 + GAP;

        if facts.is_some() {
            let button = area(LEFT, self.y, INNER, 36.0);
            self.fill(button, 4.0, colors.ok);
            self.text("Open GitHub", button, Font::Strong, colors.on_accent, Align::Center);
            self.button(button, 4.0, Click::Do(Action::OpenIssue));
            self.y += 36.0 + GAP;
        }
    }

    /// Breaks a text between words, so that every line is at most this wide.
    fn lines(&self, text: &str, font: Font, width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            let longer = lines.last().map(|line| format!("{line} {word}"));
            match longer.filter(|line| (self.measure)(line, font) <= width) {
                Some(longer) => *lines.last_mut().expect("there is one to make longer") = longer,
                None => lines.push(word.into()),
            }
        }
        lines
    }

    fn settings(&mut self, menu: &Menu, autostart: bool) {
        let (settings, colors) = (&menu.settings, self.colors);
        self.back("Settings");
        if !self.offer(&menu.update) {
            self.check(&menu.update);
        }

        self.card(&[105.0; 4]);
        self.choices(
            ("Switch devices every", "If you have more than two"),
            numbers(PAGE_SECONDS, settings.page_seconds),
            settings.page_seconds,
            |seconds| format!("{seconds} s"),
            Change::PageSeconds,
        );
        self.choices(
            ("Low battery warning", "Notifies you once, and turns the icon red"),
            numbers(LOW_BATTERY, settings.low_battery_percent),
            settings.low_battery_percent,
            percent,
            Change::LowBattery,
        );
        self.choices(
            ("Turn the keyboard screen off", "When you are away, and while the PC is locked"),
            numbers(SCREEN_OFF, settings.screen_off_minutes),
            settings.screen_off_minutes,
            |minutes| if minutes == 0 { "Never".into() } else { format!("{minutes} min") },
            Change::ScreenOff,
        );
        let in_tray = settings.tray_device.as_ref().filter(|name| !settings.hidden_devices.contains(name));
        let shows = match (settings.tray_icon, in_tray) {
            (TrayIcon::Logo, _) => "Turns red when a battery is low".into(),
            (_, Some(name)) => format!("Shows {name}, unless another battery is low"),
            (_, None) => "Shows the battery that is the emptiest".into(),
        };
        let icons = TRAY_ICONS.to_vec();
        self.choices(("Tray icon", &shows), icons, settings.tray_icon, |icon| format!("{icon:?}"), Change::TrayIcon);
        self.y += GAP;

        self.card(&[40.0, 55.0, 40.0, 55.0]);
        let tell = Action::Change(Change::NotifyWhenFull);
        self.switch("Tell when a battery is full", None, settings.notify_when_full, tell);
        let help = Some("Some old games won't see the controller");
        let ask = Action::Change(Change::ControllerBattery);
        self.switch("PS4 battery over Bluetooth", help, settings.controller_battery_over_bluetooth, ask);
        self.switch("Start with Windows", None, autostart, Action::Autostart);
        let look = Action::Change(Change::CheckForUpdates);
        self.switch("Look for updates", Some("Asks GitHub once a day"), settings.check_for_updates, look);
        self.y += GAP;

        let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
        self.text(version, area(LEFT, self.y, 160.0, 32.0), Font::Small, colors.text2, Align::Left);
        self.small_button("Problem log", area(LEFT + INNER - 156.0, self.y, 96.0, 32.0), Action::OpenLog);
        self.small_button("Exit", area(LEFT + INNER - 52.0, self.y, 52.0, 32.0), Action::Exit);
        self.y += 32.0 + GAP;
    }

    fn choices<N: Copy + PartialEq>(
        &mut self,
        (title, help): (&'static str, &str),
        choices: Vec<N>,
        chosen: N,
        text: fn(N) -> String,
        change: fn(N) -> Change,
    ) {
        let (y, colors) = (self.y, self.colors);
        self.text(title, area(LEFT + 13.0, y + 12.0, 302.0, 18.0), Font::Strong, colors.text, Align::Left);
        self.text(help, area(LEFT + 13.0, y + 31.0, 302.0, 16.0), Font::Small, colors.text2, Align::Left);
        let group = area(LEFT + 12.0, y + 57.0, 304.0, 36.0);
        self.fill(group, 6.0, colors.panel);
        self.shapes.push(Shape::Border { area: group, radius: 6.0, color: colors.border });
        let width = (group.width - 6.0) / choices.len() as f32;
        let place = |index: f32| area(group.x + 3.0 + index * width, group.y + 3.0, width, 30.0);
        let at = choices.iter().position(|choice| *choice == chosen).unwrap_or(0) as f32;
        let at = self.glide.to(Thing::Choice(title), at, at, QUICK);
        self.fill(place(at), 4.0, colors.ok);
        for (index, choice) in choices.into_iter().enumerate() {
            let place = place(index as f32);
            let font = if choice == chosen { Font::Strong } else { Font::Normal };
            let covered = 1.0 - (index as f32 - at).abs().min(1.0);
            let color = between(colors.text, colors.on_accent, covered);
            self.text(&text(choice), place, font, color, Align::Center);
            self.button(place, 4.0, Click::Do(Action::Change(change(choice))));
        }
        self.y += 106.0;
    }

    fn switch(&mut self, title: &'static str, help: Option<&str>, on: bool, action: Action) {
        let (y, colors) = (self.y, self.colors);
        let height = if help.is_some() { 55.0 } else { 40.0 };
        self.text(title, area(LEFT + 13.0, y + 11.0, 250.0, 18.0), Font::Strong, colors.text, Align::Left);
        if let Some(help) = help {
            self.text(help, area(LEFT + 13.0, y + 30.0, 250.0, 16.0), Font::Small, colors.text2, Align::Left);
        }
        let place = area(LEFT + 276.0, y + height / 2.0 - 10.0, 40.0, 20.0);
        let on = if on { 1.0 } else { 0.0 };
        let on = self.glide.to(Thing::Switch(title), on, on, QUICK);
        self.fill(place, 10.0, between(colors.control, colors.ok, on));
        if on < 1.0 {
            self.shapes.push(Shape::Border { area: place, radius: 10.0, color: faded(colors.text2, 1.0 - on) });
        }
        let knob = area(place.x + 4.0 + 20.0 * on, place.y + 4.0, 12.0, 12.0);
        self.fill(knob, 6.0, between(colors.text2, colors.on_accent, on));
        // The whole row can be clicked, without the edge of the card.
        self.button(area(LEFT + 1.0, y, INNER - 2.0, height), 7.0, Click::Do(action));
        self.y += height + 1.0;
    }

    /// A box for rows of these heights, with lines between them. The next row goes to `self.y`.
    fn card(&mut self, rows: &[f32]) {
        let card = area(LEFT, self.y, INNER, rows.iter().map(|row| row + 1.0).sum::<f32>() + 1.0);
        self.fill(card, 8.0, self.colors.card);
        self.shapes.push(Shape::Border { area: card, radius: 8.0, color: self.colors.border });
        self.y += 1.0;
        let mut y = self.y;
        for row in &rows[..rows.len() - 1] {
            y += row + 1.0;
            let line = Shape::Line { x: LEFT + 1.0, y: y - 1.0, width: INNER - 2.0, color: self.colors.line };
            self.shapes.push(line);
        }
    }

    fn small_button(&mut self, text: &str, place: Area, action: Action) {
        self.fill(place, 4.0, self.colors.control);
        self.shapes.push(Shape::Border { area: place, radius: 4.0, color: self.colors.border });
        self.text(text, place, Font::Normal, self.colors.text, Align::Center);
        self.button(place, 4.0, Click::Do(action));
    }

    fn icon_button(&mut self, icon: Icon, x: f32, y: f32, color: Color, click: Click) {
        self.icon(icon, area(x + 7.0, y + 7.0, 18.0, 18.0), color);
        self.button(area(x, y, 32.0, 32.0), 4.0, click);
    }

    fn button(&mut self, area: Area, radius: f32, click: Click) {
        self.buttons.push(Button { area, radius, click });
    }

    fn icon(&mut self, icon: Icon, area: Area, color: Color) {
        self.shapes.push(Shape::Icon { icon, area, color, turn: 0.0 });
    }

    fn fill(&mut self, area: Area, radius: f32, color: Color) {
        self.shapes.push(Shape::Fill { area, radius, color });
    }

    fn text(&mut self, text: &str, area: Area, font: Font, color: Color, align: Align) {
        self.shapes.push(Shape::Text { text: text.into(), area, font, color, align, wrap: false });
    }

    /// Ends at `end` and is 20 high. Returns where the text starts.
    fn text_before(&mut self, end: f32, y: f32, text: &str, font: Font, color: Color) -> f32 {
        let width = (self.measure)(text, font);
        self.text(text, area(end - width, y, width, 20.0), font, color, Align::Right);
        end - width
    }
}

fn text(level: Level) -> String {
    level.percent.map_or("--".into(), |percent| format!("{percent}%"))
}

/// Beta versions differ only in the last number.
fn ready(version: &str) -> String {
    match version.rsplit_once("-beta.") {
        Some((_, beta)) => format!("Beta {beta} is ready"),
        None => format!("Version {version} is ready"),
    }
}

/// How far down a panel is that comes from the nearest edge of the screen while it opens. It ends up at `y`.
pub fn rise(work: [i32; 4], y: i32, height: i32, part: f32, distance: i32) -> i32 {
    let is_below = y + height / 2 > (work[1] + work[3]) / 2;
    let way = ((1.0 - part) * distance as f32).round() as i32;
    if is_below { y + way } else { y - way }
}

/// Where a window of this size goes: into the corner of the work area (left, top, right, bottom) that is nearest to
/// the tray icon, some distance from its edges.
pub fn place(work: [i32; 4], icon: (i32, i32), (width, height): (i32, i32), distance: i32) -> (i32, i32) {
    let near = |start: i32, end: i32, icon: i32, size: i32| {
        let at = if icon > (start + end) / 2 { end - distance - size } else { start + distance };
        at.clamp(start, (end - size).max(start))
    };
    (near(work[0], work[2], icon.0, width), near(work[1], work[3], icon.1, height))
}
