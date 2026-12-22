//! The window of the panel that opens near the clock. `panel` says what is in it.

use crate::menu::Action;
use crate::paint::{Canvas, thin};
use crate::panel::{Align, Area, Click, Colors, Font, Measure, Screen, Shape, View, WIDTH, place};
use crate::tray::{ICON, ICON_LOW};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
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
use windows::core::{HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("Battery HUD panel");

/// How far the panel stays away from the edges of the screen.
const DISTANCE: f32 = 12.0;

/// Clicking the tray icon takes the focus from the panel, which closes it before the click arrives.
const JUST_CLOSED: Duration = Duration::from_millis(500);

/// Who fills the panel, and does what the user chooses in it.
#[derive(Clone, Copy)]
pub struct Content {
    /// Both get the window that owns the panel.
    pub view: fn(HWND, Screen, &Colors, Measure) -> View,
    /// Has to call `refresh` if something changed.
    pub act: fn(HWND, Action),
}

struct Panel {
    window: HWND,
    owner: HWND,
    content: Content,
    look: Look,
    screen: Screen,
    view: View,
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

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Windows can call the window procedure again from most of its functions, so none of those may be used in `f`.
/// Drawing is fine.
fn with<T>(f: impl FnOnce(&mut Panel) -> T) -> Option<T> {
    PANEL.with_borrow_mut(|panel| panel.as_mut().map(f))
}

/// Opens the panel in the corner of the screen where the mouse is, which is where the tray icon is.
pub fn open(owner: HWND, content: Content) -> Result<()> {
    if let Some(window) = with(|panel| panel.window) {
        let _ = unsafe { SetForegroundWindow(window) };
        return Ok(());
    }
    unsafe {
        let mut icon = POINT::default();
        let _ = GetCursorPos(&mut icon);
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
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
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

        PANEL.set(Some(Panel {
            window,
            owner,
            content,
            look: Look::new(dpi as f32 / 96.0, dark),
            screen: Screen::default(),
            view: View { height: 0.0, shapes: Vec::new(), buttons: Vec::new() },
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
    let place = with(|panel| {
        let Panel { content, look, .. } = panel;
        let measure = |text: &str, font| look.measure(text, font);
        panel.view = (content.view)(panel.owner, panel.screen, look.colors, &measure);
        let distance = look.pixels(DISTANCE);
        let (width, full) = look.size(&panel.view);
        let height = full.min(panel.work[3] - panel.work[1] - 2 * distance);
        panel.scrolled = panel.scrolled.clamp(0, full - height);
        let (x, y) = place(panel.work, panel.icon, (width, height), distance);
        (panel.window, x, y, width, height)
    });
    if let Some((window, x, y, width, height)) = place {
        let _ = unsafe { SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
        redraw(window);
        let _ = unsafe { UpdateWindow(window) }; // at once, or the old picture shows at the new place
    }
}

fn redraw(window: HWND) {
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
            with(|panel| (panel.screen, panel.scrolled) = (screen, 0));
            refresh();
            // Who uses the keyboard goes on from the first button.
            with(|panel| panel.focused = panel.focused.take().and_then(|_| panel.view.next(None, true).cloned()));
            redraw(window);
        }
        Click::Do(action) => {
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
                panel.focused = panel.view.next(panel.focused.as_ref(), forward).cloned();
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
        let drawing = panel.look.draw(&panel.view, panel.hovered.as_ref(), panel.focused.as_ref());
        let (width, height) = (drawing.width as i32, drawing.height as i32);
        let _ = unsafe { BitBlt(target, 0, 0, width, height, Some(drawing.dc), 0, panel.scrolled, SRCCOPY) };
    });
    let _ = unsafe { EndPaint(window, &paint) };
}

impl Panel {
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
    fonts: [HFONT; 4],
}

impl Look {
    pub fn new(scale: f32, dark: bool) -> Self {
        let fonts = [Font::Title, Font::Strong, Font::Normal, Font::Small].map(|font| create(font, scale));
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
        let letters = Drawing::new(width, height);
        unsafe { SetTextColor(letters.dc, COLORREF(0xff_ffff)) };
        for shape in &view.shapes {
            match shape {
                Shape::Logo { area, low } => self.logo(drawing.dc, area, *low),
                Shape::Text { text, area, font, align, wrap, .. } => unsafe {
                    SelectObject(letters.dc, self.fonts[*font as usize].into());
                    let mut text: Vec<u16> = text.encode_utf16().collect();
                    let mut format = DT_NOPREFIX;
                    format |= if *wrap { DT_WORDBREAK } else { DT_SINGLELINE | DT_VCENTER };
                    format |= match align {
                        Align::Left => DT_LEFT | DT_END_ELLIPSIS,
                        // These always fit, but maybe not to the pixel. `stamp` takes one dot more on both sides.
                        Align::Center => DT_CENTER | DT_NOCLIP,
                        Align::Right => DT_RIGHT | DT_NOCLIP,
                    };
                    DrawTextW(letters.dc, &mut text, &mut self.rect(area), format);
                },
                _ => {}
            }
        }
        let _ = unsafe { GdiFlush() }; // before anyone looks at the pixels
        let mut canvas = Canvas::new(drawing.pixels_mut(), width as usize, self.scale);
        for shape in &view.shapes {
            if let Shape::Text { area, color, .. } = shape {
                let area = Area { x: area.x - 1.0, width: area.width + 2.0, ..*area };
                canvas.stamp(&area, letters.pixels(), *color);
            }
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

fn create(font: Font, scale: f32) -> HFONT {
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
