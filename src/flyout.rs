//! The window of the panel that opens near the clock. `panel` says what is in it.

use crate::glide::{Glide, Light, Thing, light};
use crate::menu::Action;
use crate::paint::{Canvas, thin};
use crate::panel::{Align, Area, Click, Color, Colors, Font, Measure, QUICK, Screen, Shape, View, WIDTH, place, rise};
use crate::tray::{ICON, ICON_LOW};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("Battery HUD panel");

/// How far the panel stays away from the edges of the screen.
const DISTANCE: f32 = 12.0;

/// How far a page moves while the next one comes.
const PAGE_WAY: f32 = 24.0;

const OPENING_TIME: Duration = Duration::from_millis(180);
const TURN_TIME: Duration = Duration::from_millis(600);

/// The screen is ready for the next picture of something that moves.
const NEXT_PICTURE: u32 = WM_APP;
/// The timer for the light on the batteries that charge.
const LIGHT: usize = 1;

/// Clicking the tray icon takes the focus from the panel, which closes it before the click arrives.
const JUST_CLOSED: Duration = Duration::from_millis(500);

/// Who fills the panel, and does what the user chooses in it.
#[derive(Clone, Copy)]
pub struct Content {
    /// Both get the window that owns the panel.
    pub view: fn(HWND, Screen, &Colors, &mut Glide, Measure) -> View,
    /// Has to call `refresh` if something changed.
    pub act: fn(HWND, Action),
}

struct Panel {
    window: HWND,
    owner: HWND,
    content: Content,
    look: Look,
    glide: Glide,
    opened: Instant,
    screen: Screen,
    view: View,
    /// The view as it was drawn last. None if something changed since then.
    picture: Option<Drawing>,
    /// The page before this one, while it goes away.
    leaving: Option<Leaving>,
    /// The height of the window in pixels.
    height: i32,
    /// How much of the window can be seen, up to 255. None until Windows was told.
    strength: Option<u8>,
    /// Asks for `NEXT_PICTURE`. None if nothing ever moves.
    screen_ready: Option<Sender<()>>,
    /// Whether that was asked for and did not come yet.
    asked: bool,
    /// The part of the screen that programs may use, and where the tray icon is.
    work: [i32; 4],
    icon: (i32, i32),
    /// How many pixels of a panel that is too high for the screen are above the window.
    scrolled: i32,
    hovered: Option<Click>,
    pressed: Option<Click>,
    /// What the keyboard chose. None while only the mouse is used.
    focused: Option<Click>,
}

struct Leaving {
    picture: Drawing,
    scrolled: i32,
    /// How high the window was.
    height: i32,
    /// Whether the next page comes from the right.
    forward: bool,
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Windows can call the window procedure again from most of its functions, so none of those may be used in `f`.
/// Drawing is fine.
fn with<T>(f: impl FnOnce(&mut Panel) -> T) -> Option<T> {
    PANEL.with_borrow_mut(|panel| panel.as_mut().map(f))
}

/// Opens the panel in the corner of the screen that is nearest to `icon`.
pub fn open(owner: HWND, content: Content, icon: POINT) -> Result<()> {
    if let Some(window) = with(|panel| panel.window) {
        let _ = unsafe { SetForegroundWindow(window) };
        return Ok(());
    }
    unsafe {
        let monitor = MonitorFromPoint(icon, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info).ok()?;
        let (mut dpi, mut same) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same)?;

        let instance: HINSTANCE = GetModuleHandleW(PCWSTR::null())?.into();
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class); // does nothing the second time
        let moves = animations_are_on();
        // Only a layered window can be see-through.
        let layered = if moves { WS_EX_LAYERED } else { WINDOW_EX_STYLE::default() };
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | layered,
            CLASS,
            w!("Battery HUD"),
            WS_POPUP,
            icon.x,
            icon.y,
            0,
            0,
            Some(owner),
            None,
            Some(instance),
            None,
        )?;
        let dark = uses_dark_theme();
        // Windows 10 knows neither of these.
        set(window, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
        set(window, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark));

        let now = Instant::now();
        let mut glide = Glide::new(moves, now);
        glide.again(Thing::Panel, now, OPENING_TIME);
        PANEL.set(Some(Panel {
            window,
            owner,
            content,
            look: Look::new(dpi as f32 / 96.0, dark),
            glide,
            opened: now,
            screen: Screen::default(),
            view: View { height: 0.0, shapes: Vec::new(), buttons: Vec::new(), lights: Vec::new() },
            picture: None,
            leaving: None,
            height: 0,
            strength: None,
            screen_ready: moves.then(|| wait_for_screen(window)),
            asked: false,
            work: [info.rcWork.left, info.rcWork.top, info.rcWork.right, info.rcWork.bottom],
            icon: (icon.x, icon.y),
            scrolled: 0,
            hovered: None,
            pressed: None,
            focused: None,
        }));
        refresh();
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let _ = UpdateWindow(window);
        // All of this took a while, and nobody saw anything move yet.
        with(|panel| {
            panel.opened = Instant::now();
            panel.glide.start_over(panel.opened);
        });
    }
    Ok(())
}

/// Also true for a moment after the panel was closed.
pub fn is_open() -> bool {
    PANEL.with_borrow(Option::is_some) || CLOSED.get().is_some_and(|closed| closed.elapsed() < JUST_CLOSED)
}

pub fn close() {
    if let Some(window) = with(|panel| panel.window) {
        let _ = unsafe { DestroyWindow(window) };
    }
}

/// Shows what changed. Does nothing while the panel is closed.
pub fn refresh() {
    let Some((window, (x, y, width, height), strength)) = with(|panel| panel.arrange(Instant::now())) else { return };
    unsafe {
        if let Some(strength) = strength {
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), strength, LWA_ALPHA);
        }
        let _ = SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS);
        let _ = InvalidateRect(Some(window), None, false);
        let _ = UpdateWindow(window); // at once, or the old picture shows at the new place
    }
    go_on(window);
}

/// Something moved in the meantime.
fn show_next(window: HWND) {
    if with(|panel| panel.glide.is_moving()) == Some(true) {
        refresh();
    } else {
        // Only a light moves, which is not in the view.
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
        let _ = unsafe { UpdateWindow(window) };
        go_on(window);
    }
}

/// Makes sure that the next picture comes if something still moves.
fn go_on(window: HWND) {
    let wait = with(|panel| {
        let wait = panel.next_picture(Instant::now());
        if wait == Some(Duration::ZERO) && !panel.asked {
            panel.asked = panel.screen_ready.as_ref().is_some_and(|ready| ready.send(()).is_ok());
        }
        wait
    });
    match wait.flatten() {
        Some(wait) if !wait.is_zero() => _ = unsafe { SetTimer(Some(window), LIGHT, wait.as_millis() as u32, None) },
        _ => _ = unsafe { KillTimer(Some(window), LIGHT) },
    }
}

/// Windows tells when the screen has shown a picture. If the next one is made right then, it is ready in time. Waiting
/// for that takes a while, so another thread does it. It ends with the panel.
fn wait_for_screen(window: HWND) -> Sender<()> {
    let (ask, asked) = channel();
    let window = window.0 as isize;
    thread::spawn(move || {
        while asked.recv().is_ok() {
            if unsafe { DwmFlush() }.is_err() {
                thread::sleep(Duration::from_millis(16));
            }
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), NEXT_PICTURE, WPARAM(0), LPARAM(0)) };
        }
    });
    ask
}

/// People can turn them off in Windows, under Accessibility.
fn animations_are_on() -> bool {
    let mut on = BOOL::from(true);
    let value = Some(&raw mut on as *mut c_void);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, value, Default::default()) };
    on.as_bool()
}

/// The view has to be drawn again, because the mouse or the keyboard points at something else.
fn redraw(window: HWND) {
    with(|panel| panel.picture = None);
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn set(window: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    let value = &raw const value as *const c_void;
    let _ = unsafe { DwmSetWindowAttribute(window, attribute, value, size_of::<i32>() as u32) };
}

/// The taskbar can have another theme than the programs. The panel belongs to the taskbar.
fn uses_dark_theme() -> bool {
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let (mut light, mut size) = (1u32, size_of::<u32>() as u32);
    let value = Some(&raw mut light as *mut c_void);
    let name = w!("SystemUsesLightTheme");
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, value, Some(&mut size)) };
    light == 0
}

unsafe extern "system" fn window_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    unsafe {
        match message {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => paint(window),
            WM_MOUSEMOVE => {
                hover(window, |panel| panel.click_at(x, y));
                let size = size_of::<TRACKMOUSEEVENT>() as u32;
                let mut leave = TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut leave);
            }
            WM_MOUSELEAVE => hover(window, |_| None),
            WM_LBUTTONDOWN => {
                with(|panel| (panel.pressed, panel.focused) = (panel.click_at(x, y), None));
                SetCapture(window); // or a release outside of the window does not arrive
                redraw(window);
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let click = with(|panel| {
                    let under = panel.click_at(x, y);
                    panel.pressed.take().filter(|pressed| Some(pressed) == under.as_ref())
                });
                if let Some(click) = click.flatten() {
                    run(window, click);
                }
            }
            WM_MOUSEWHEEL => {
                let notches = (w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
                with(|panel| panel.scrolled -= panel.look.pixels(48.0 * notches));
                refresh();
                hover(window, |_| None);
            }
            WM_KEYDOWN => key(window, VIRTUAL_KEY(w.0 as u16), l.0 >> 30 & 1 == 1),
            // The window cannot be destroyed right now, because Windows is still changing the focus.
            WM_ACTIVATE if w.0 as u32 & 0xffff == WA_INACTIVE => post_close(window),
            WM_DISPLAYCHANGE => post_close(window),
            NEXT_PICTURE => {
                with(|panel| panel.asked = false);
                show_next(window);
            }
            WM_TIMER if w.0 == LIGHT => show_next(window),
            // Also comes when the window opens on a screen with another scaling than the main one.
            WM_DPICHANGED if with(|panel| panel.look.scale) != Some((w.0 & 0xffff) as f32 / 96.0) => post_close(window),
            WM_DPICHANGED => {}
            WM_DESTROY => {
                drop(PANEL.take());
                CLOSED.set(Some(Instant::now()));
            }
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    LRESULT(0)
}

fn post_close(window: HWND) {
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

fn hover(window: HWND, find: impl FnOnce(&Panel) -> Option<Click>) {
    let changed = with(|panel| {
        let hovered = find(panel);
        let changed = hovered != panel.hovered;
        panel.hovered = hovered;
        changed
    });
    if changed == Some(true) {
        redraw(window);
    }
}

fn run(window: HWND, click: Click) {
    match click {
        Click::Open(screen) => {
            with(|panel| panel.turn_to(screen, Instant::now()));
            refresh();
            // Who uses the keyboard goes on from the first button.
            let uses_keyboard = with(|panel| {
                panel.focused = panel.focused.take().and_then(|_| panel.view.next(None, true).cloned());
                panel.focused.is_some()
            });
            if uses_keyboard == Some(true) {
                redraw(window);
            }
        }
        Click::Do(action) => {
            if action == Action::Refresh {
                with(|panel| panel.glide.again(Thing::Refresh, Instant::now(), TURN_TIME));
            }
            if let Some((act, owner)) = with(|panel| (panel.content.act, panel.owner)) {
                act(owner, action);
            }
        }
    }
}

fn key(window: HWND, key: VIRTUAL_KEY, repeated: bool) {
    let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
    match key {
        VK_ESCAPE => post_close(window),
        VK_RETURN | VK_SPACE if !repeated => {
            let click = with(|panel| panel.focused.clone().filter(|click| panel.view.button(click).is_some()));
            if let Some(click) = click.flatten() {
                run(window, click);
            }
        }
        VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
            let forward = matches!(key, VK_RIGHT | VK_DOWN) || key == VK_TAB && !shift;
            with(|panel| {
                (panel.focused, panel.picture) = (panel.view.next(panel.focused.as_ref(), forward).cloned(), None);
                panel.scroll_to_focus();
            });
            refresh();
        }
        _ => {}
    }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let target = unsafe { BeginPaint(window, &mut paint) };
    with(|panel| {
        let picture = panel.take_picture();
        let moving = panel.moving_picture(&picture, Instant::now());
        let (drawing, scrolled) = match &moving {
            Some((drawing, scrolled)) => (drawing, *scrolled),
            None => (&picture, panel.scrolled),
        };
        let (width, height) = (drawing.width as i32, drawing.height as i32);
        let _ = unsafe { BitBlt(target, 0, 0, width, height, Some(drawing.dc), 0, scrolled, SRCCOPY) };
        panel.picture = Some(picture);
    });
    let _ = unsafe { EndPaint(window, &paint) };
}

impl Panel {
    /// Makes the view for this moment. Returns the window, where it goes (left, top, width and height), and how much of
    /// it can be seen from now on if that changed.
    fn arrange(&mut self, now: Instant) -> (HWND, (i32, i32, i32, i32), Option<u8>) {
        let Panel { content, look, glide, .. } = self;
        glide.set_time(now);
        let measure = |text: &str, font| look.measure(text, font);
        let view = (content.view)(self.owner, self.screen.clone(), look.colors, glide, &measure);
        if view != self.view {
            (self.view, self.picture) = (view, None);
        }
        self.picture = Some(self.take_picture());

        let distance = self.look.pixels(DISTANCE);
        let (width, full) = self.look.size(&self.view);
        self.height = full.min(self.work[3] - self.work[1] - 2 * distance);
        self.scrolled = self.scrolled.clamp(0, full - self.height);
        let part = self.glide.part(&Thing::Page);
        self.leaving.take_if(|_| part == 1.0);
        if let Some(leaving) = &self.leaving {
            self.height = leaving.height + ((self.height - leaving.height) as f32 * part).round() as i32;
        }

        let part = self.glide.part(&Thing::Panel);
        let (x, y) = place(self.work, self.icon, (width, self.height), distance);
        let y = rise(self.work, y, self.height, part, distance);
        let strength = (part * 255.0) as u8;
        let changed = self.screen_ready.is_some() && self.strength != Some(strength);
        self.strength = Some(strength);
        (self.window, (x, y, width, self.height), changed.then_some(strength))
    }

    fn turn_to(&mut self, screen: Screen, now: Instant) {
        let picture = self.take_picture();
        let forward = screen != Screen::Devices;
        self.leaving = Some(Leaving { picture, scrolled: self.scrolled, height: self.height, forward });
        self.glide.again(Thing::Page, now, QUICK);
        (self.screen, self.scrolled) = (screen, 0);
    }

    /// Draws the view only if that was not done yet.
    fn take_picture(&mut self) -> Drawing {
        let picture = self.picture.take();
        picture.unwrap_or_else(|| self.look.draw(&self.view, self.hovered.as_ref(), self.focused.as_ref()))
    }

    /// What the window shows while a page turns or a light runs, and how many of its lines are above the window.
    fn moving_picture(&self, picture: &Drawing, now: Instant) -> Option<(Drawing, i32)> {
        if let Some(Leaving { picture: old, scrolled, forward, .. }) = &self.leaving {
            let (old, new) = ((old, *scrolled), (picture, self.scrolled));
            return Some((self.look.turn(old, new, self.height, *forward, self.glide.part(&Thing::Page)), 0));
        }
        match light(now.saturating_duration_since(self.opened)) {
            Light::At(at) if self.has_lights() => {
                Some((self.look.light_up(picture, &self.view.lights, at), self.scrolled))
            }
            _ => None,
        }
    }

    fn has_lights(&self) -> bool {
        self.screen_ready.is_some() && !self.view.lights.is_empty()
    }

    /// How long to wait for the next picture, or None if everything is at rest.
    fn next_picture(&self, now: Instant) -> Option<Duration> {
        if self.glide.is_moving() {
            return Some(Duration::ZERO);
        }
        self.has_lights().then(|| match light(now.saturating_duration_since(self.opened)) {
            Light::At(_) => Duration::ZERO,
            Light::In(wait) => wait,
        })
    }

    /// The position is in pixels of the window.
    fn click_at(&self, x: i32, y: i32) -> Option<Click> {
        let scale = self.look.scale;
        self.view.click_at(x as f32 / scale, (y + self.scrolled) as f32 / scale).cloned()
    }

    fn scroll_to_focus(&mut self) {
        let Some(button) = self.focused.as_ref().and_then(|click| self.view.button(click)) else { return };
        let height = self.work[3] - self.work[1] - 2 * self.look.pixels(DISTANCE);
        let (top, end) = (button.area.y - DISTANCE, button.area.y + button.area.height + DISTANCE);
        self.scrolled = self.scrolled.min(self.look.pixels(top)).max(self.look.pixels(end) - height);
    }
}

/// How the panel looks on one screen.
pub struct Look {
    /// How many pixels are one dot of the panel.
    scale: f32,
    pub colors: &'static Colors,
    /// In the order of `Font`.
    fonts: [HFONT; 5],
}

impl Look {
    pub fn new(scale: f32, dark: bool) -> Self {
        let fonts = [Font::Title, Font::Strong, Font::Normal, Font::Small, Font::Big].map(|font| create(font, scale));
        Self { scale, colors: if dark { &Colors::DARK } else { &Colors::LIGHT }, fonts }
    }

    /// How wide a text is, in dots.
    pub fn measure(&self, text: &str, font: Font) -> f32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let dc = CreateCompatibleDC(None);
            SelectObject(dc, self.fonts[font as usize].into());
            let _ = GetTextExtentPoint32W(dc, &text, &mut size);
            let _ = DeleteDC(dc);
        }
        size.cx as f32 / self.scale
    }

    fn pixels(&self, dots: f32) -> i32 {
        (dots * self.scale).round() as i32
    }

    /// In pixels.
    fn size(&self, view: &View) -> (i32, i32) {
        (self.pixels(WIDTH), self.pixels(view.height))
    }

    pub fn draw(&self, view: &View, hovered: Option<&Click>, focused: Option<&Click>) -> Drawing {
        let (width, height) = self.size(view);
        let mut drawing = Drawing::new(width, height);
        drawing.pixels_mut().fill(self.colors.panel & 0xff_ffff);

        let mut canvas = Canvas::new(drawing.pixels_mut(), width as usize, self.scale);
        for shape in &view.shapes {
            canvas.draw(shape);
        }
        if let Some(button) = hovered.and_then(|click| view.button(click)) {
            canvas.draw(&Shape::Fill { area: button.area, radius: button.radius, color: self.colors.hover });
        }
        if let Some(button) = focused.and_then(|click| view.button(click)) {
            // Two dots thick, made of borders that touch each other.
            let border = thin(self.scale);
            for pixel in (border..=self.pixels(2.0)).step_by(border as usize) {
                let grow = pixel as f32 / self.scale;
                let Area { x, y, width, height } = button.area;
                let area = Area { x: x - grow, y: y - grow, width: width + 2.0 * grow, height: height + 2.0 * grow };
                canvas.draw(&Shape::Border { area, radius: button.radius + grow, color: self.colors.text });
            }
        }

        // Windows makes dark letters on a light ground too thin. So it draws them in white on black, which tells
        // how much of a pixel they cover.
        let mut letters = Drawing::new(width, height);
        let mut waiting: Vec<(Area, Color)> = Vec::new();
        unsafe { SetTextColor(letters.dc, COLORREF(0xff_ffff)) };
        for shape in &view.shapes {
            match shape {
                Shape::Logo { area, low } => self.logo(drawing.dc, area, *low),
                Shape::Text { text, area, font, color, align, wrap } => unsafe {
                    let place = Area { x: area.x - 1.0, width: area.width + 2.0, ..*area };
                    if waiting.iter().any(|(other, _)| other.overlaps(&place)) {
                        self.color(&mut drawing, &mut letters, &mut waiting);
                    }
                    waiting.push((place, *color));
                    SelectObject(letters.dc, self.fonts[*font as usize].into());
                    let mut text: Vec<u16> = text.encode_utf16().collect();
                    let mut format = DT_NOPREFIX;
                    format |= if *wrap { DT_WORDBREAK } else { DT_SINGLELINE | DT_VCENTER };
                    format |= match align {
                        Align::Left => DT_LEFT | DT_END_ELLIPSIS,
                        // These always fit, but maybe not to the pixel. So their place is one dot wider on both sides.
                        Align::Center => DT_CENTER | DT_NOCLIP,
                        Align::Right => DT_RIGHT | DT_NOCLIP,
                    };
                    DrawTextW(letters.dc, &mut text, &mut self.rect(area), format);
                },
                _ => {}
            }
        }
        self.color(&mut drawing, &mut letters, &mut waiting);
        drawing
    }

    /// Puts the letters at these places into the picture, each place in its color. After that there are no letters.
    fn color(&self, drawing: &mut Drawing, letters: &mut Drawing, places: &mut Vec<(Area, Color)>) {
        let _ = unsafe { GdiFlush() }; // before anyone looks at the pixels
        let width = drawing.width;
        let mut canvas = Canvas::new(drawing.pixels_mut(), width, self.scale);
        for (place, color) in places.drain(..) {
            canvas.stamp(&place, letters.pixels(), color);
        }
        letters.pixels_mut().fill(0);
    }

    /// Between two pages, each with the number of its lines that are above the window. `part` goes from 0, which is
    /// only the old page, to 1, which is only the new one.
    pub fn turn(
        &self,
        (old, old_scrolled): (&Drawing, i32),
        (new, new_scrolled): (&Drawing, i32),
        height: i32,
        forward: bool,
        part: f32,
    ) -> Drawing {
        let ground = self.colors.panel & 0xff_ffff;
        let mut drawing = Drawing::new(new.width as i32, height);
        drawing.pixels_mut().fill(ground);
        let way = self.pixels(PAGE_WAY) as f32 * if forward { 1.0 } else { -1.0 };
        let (away, near) = ((-way * part).round() as i32, (way * (1.0 - part)).round() as i32);
        let below = |page: &Drawing, scrolled: i32| scrolled as usize * page.width;
        let mut canvas = Canvas::new(drawing.pixels_mut(), new.width, self.scale);
        canvas.lay(&old.pixels()[below(old, old_scrolled)..], away, 1.0 - part, ground);
        canvas.lay(&new.pixels()[below(new, new_scrolled)..], near, part, ground);
        drawing
    }

    /// The same picture with a light on each of these areas.
    fn light_up(&self, picture: &Drawing, lights: &[Area], at: f32) -> Drawing {
        let mut drawing = Drawing::new(picture.width as i32, picture.height as i32);
        drawing.pixels_mut().copy_from_slice(picture.pixels());
        let mut canvas = Canvas::new(drawing.pixels_mut(), picture.width, self.scale);
        for area in lights {
            canvas.draw(&Shape::Light { area: *area, at });
        }
        drawing
    }

    fn rect(&self, area: &Area) -> RECT {
        RECT {
            left: self.pixels(area.x),
            top: self.pixels(area.y),
            right: self.pixels(area.x + area.width),
            bottom: self.pixels(area.y + area.height),
        }
    }

    /// Takes a size that the icon file has, because a stretched icon is blurry.
    fn logo(&self, dc: HDC, area: &Area, low: bool) {
        let RECT { left, top, right, .. } = self.rect(area);
        let room = right - left;
        let size = [64, 48, 40, 32, 28, 24, 20].into_iter().find(|size| *size <= room).unwrap_or(room);
        let at = (room - size) / 2;
        unsafe {
            let program = GetModuleHandleW(PCWSTR::null()).ok().map(HINSTANCE::from);
            let icon = if low { ICON_LOW } else { ICON };
            if let Ok(icon) = LoadImageW(program, icon, IMAGE_ICON, size, size, LR_DEFAULTCOLOR) {
                let icon = HICON(icon.0);
                let _ = DrawIconEx(dc, left + at, top + at, icon, size, size, 0, None, DI_NORMAL);
                let _ = DestroyIcon(icon);
            }
        }
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        for font in self.fonts {
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }
}

pub fn create(font: Font, scale: f32) -> HFONT {
    // Windows 10 has only the second one.
    let (faces, weight) = if font.is_bold() {
        (["Segoe UI Variable Text Semibold", "Segoe UI Semibold"], FW_SEMIBOLD)
    } else {
        (["Segoe UI Variable Text", "Segoe UI"], FW_NORMAL)
    };
    let create = |face: &str| {
        let mut font = LOGFONTW {
            lfHeight: -(font.size() * scale).round() as i32,
            lfWeight: weight.0 as i32,
            lfQuality: ANTIALIASED_QUALITY,
            ..Default::default()
        };
        for (to, from) in font.lfFaceName.iter_mut().zip(face.encode_utf16()) {
            *to = from;
        }
        unsafe { CreateFontIndirectW(&font) }
    };
    let first = create(faces[0]);
    if is_there(first, faces[0]) {
        return first;
    }
    let _ = unsafe { DeleteObject(first.into()) };
    create(faces[1])
}

/// Windows takes another font when the one with this name is missing.
fn is_there(font: HFONT, face: &str) -> bool {
    let mut name = [0; 64];
    let length = unsafe {
        let dc = CreateCompatibleDC(None);
        SelectObject(dc, font.into());
        let length = GetTextFaceW(dc, Some(&mut name)); // with the zero at the end
        let _ = DeleteDC(dc);
        length
    };
    HSTRING::from(face)[..] == name[..(length as usize).saturating_sub(1)]
}

/// The finished picture of a panel.
pub struct Drawing {
    pub width: usize,
    pub height: usize,
    dc: HDC,
    bitmap: HBITMAP,
    pixels: *mut u32,
}

impl Drawing {
    fn new(width: i32, height: i32) -> Self {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // from top to bottom
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut pixels = std::ptr::null_mut();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0);
            let bitmap = bitmap.expect("there is enough memory for a small picture");
            SelectObject(dc, bitmap.into());
            SetBkMode(dc, TRANSPARENT);
            Self { width: width as usize, height: height as usize, dc, bitmap, pixels: pixels as *mut u32 }
        }
    }

    /// White letters on black, with some room around them. `height` is the one of the font in pixels.
    pub fn text(text: &str, font: HFONT, height: i32) -> Self {
        let mut drawing = Self::new(height * (text.len() as i32 + 1), height * 2);
        drawing.pixels_mut().fill(0);
        let mut place = RECT { right: drawing.width as i32, bottom: drawing.height as i32, ..Default::default() };
        let mut text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let before = SelectObject(drawing.dc, font.into());
            SetTextColor(drawing.dc, COLORREF(0xff_ffff));
            DrawTextW(drawing.dc, &mut text, &mut place, DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX);
            let _ = GdiFlush(); // before anyone looks at the pixels
            SelectObject(drawing.dc, before); // so that the font can be deleted
        }
        drawing
    }

    /// Line by line, with blue in the lowest byte. The highest one means nothing.
    pub fn pixels(&self) -> &[u32] {
        // SAFETY: Windows made it this big, and keeps it until the bitmap is deleted.
        unsafe { std::slice::from_raw_parts(self.pixels, self.width * self.height) }
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts_mut(self.pixels, self.width * self.height) }
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc); // first, because it uses the bitmap
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}
