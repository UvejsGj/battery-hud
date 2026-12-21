//! The icon near the clock, with its tooltip and menu.

use crate::model::DeviceId;
use crate::motion;
use crate::startup::Autostart;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const NAME: PCWSTR = w!("Battery HUD");
/// build.rs puts the icon into the program under number 1.
const ICON_RESOURCE: PCWSTR = PCWSTR(1 as _);
const ICON_CLICKED: u32 = WM_APP;
const TOOLTIP_CHANGED: u32 = WM_APP + 1;
const REFRESH: usize = 1;
const EXIT: usize = 2;
const AUTOSTART: usize = 3;
const UPDATE: usize = 4;

/// What the menu says about a newer version of the app.
#[derive(Clone)]
pub enum Update {
    None,
    /// The name of the version.
    Available(String),
    Installing,
}

/// The window procedure is a plain function, so what it needs is kept here.
struct State {
    on_refresh: Box<dyn Fn() + Send + Sync>,
    on_mouse_used: Box<dyn Fn(DeviceId) + Send + Sync>,
    on_update: Box<dyn Fn() + Send + Sync>,
    autostart: Autostart,
    update: Mutex<Update>,
    tooltip: Mutex<String>,
    icon: isize,
    taskbar_created: u32,
}

static STATE: OnceLock<State> = OnceLock::new();

#[derive(Clone, Copy)]
pub struct Tray(HWND);

// SAFETY: other threads only post messages to the window, which Windows allows from any thread.
unsafe impl Send for Tray {}

impl Tray {
    /// `on_refresh` is called for the Refresh menu item and whenever a device is plugged in or removed.
    /// `on_mouse_used` gets the mouse in use, about once a second. `on_update` is called when the user wants the
    /// version that `set_update` offers.
    pub fn new(
        on_refresh: impl Fn() + Send + Sync + 'static,
        on_mouse_used: impl Fn(DeviceId) + Send + Sync + 'static,
        on_update: impl Fn() + Send + Sync + 'static,
        autostart: Autostart,
    ) -> Result<Self> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance: HINSTANCE = GetModuleHandleW(PCWSTR::null())?.into();
            let (width, height) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let icon = LoadImageW(Some(instance), ICON_RESOURCE, IMAGE_ICON, width, height, LR_DEFAULTCOLOR)?;
            let state = State {
                on_refresh: Box::new(on_refresh),
                on_mouse_used: Box::new(on_mouse_used),
                on_update: Box::new(on_update),
                autostart,
                update: Mutex::new(Update::None),
                icon: icon.0 as isize,
                tooltip: Mutex::new("Battery HUD".into()),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            };
            let _ = STATE.set(state);

            let class = WNDCLASSW {
                lpfnWndProc: Some(window_procedure),
                hInstance: instance,
                lpszClassName: NAME,
                ..Default::default()
            };
            RegisterClassW(&class);
            // Never shown. It is a normal window because Windows announces new devices only to those.
            let window = CreateWindowExW(
                Default::default(), NAME, NAME, WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(instance), None,
            )?;
            show_icon(window, NIM_ADD);
            motion::resume(window);
            Ok(Self(window))
        }
    }

    pub fn set_tooltip(&self, text: String) {
        if let Some(state) = STATE.get() {
            *state.tooltip.lock().unwrap() = text;
            let _ = unsafe { PostMessageW(Some(self.0), TOOLTIP_CHANGED, WPARAM(0), LPARAM(0)) };
        }
    }

    pub fn set_update(&self, update: Update) {
        if let Some(state) = STATE.get() {
            *state.update.lock().unwrap() = update;
        }
    }

    /// Shows a notification. A click on it opens the menu.
    pub fn notify(&self, title: &str, text: &str) {
        let mut icon = icon_data(self.0);
        icon.uFlags = NIF_INFO;
        icon.dwInfoFlags = NIIF_USER; // with the icon of the app
        copy(title, &mut icon.szInfoTitle);
        copy(text, &mut icon.szInfo);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) };
    }

    /// Does the same as Exit in the menu.
    pub fn close(&self) {
        let _ = unsafe { PostMessageW(Some(self.0), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    /// Handles clicks until the user chooses Exit.
    pub fn run(self) {
        let mut message = MSG::default();
        unsafe {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
    }
}

pub fn show_error(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), NAME, MB_ICONERROR) };
}

unsafe extern "system" fn window_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let state = STATE.get().expect("set before the window is created");
    unsafe {
        match message {
            ICON_CLICKED if !matches!(l.0 as u32, WM_RBUTTONUP | NIN_BALLOONUSERCLICK) => {}
            ICON_CLICKED => match choose_from_menu(window, state) {
                REFRESH => (state.on_refresh)(),
                UPDATE => (state.on_update)(),
                AUTOSTART => {
                    if let Err(error) = state.autostart.set(!state.autostart.is_on()) {
                        show_error(&format!("Windows did not save this setting.\n\n{error}"));
                    }
                }
                EXIT => _ = DestroyWindow(window),
                _ => {}
            },
            TOOLTIP_CHANGED => show_icon(window, NIM_MODIFY),
            WM_DEVICECHANGE => {
                (state.on_refresh)();
                return LRESULT(1);
            }
            WM_INPUT => {
                if let Some(mouse) = motion::used_mouse(window, l) {
                    (state.on_mouse_used)(mouse);
                }
                return DefWindowProcW(window, message, w, l); // frees the input data
            }
            WM_TIMER if w.0 == motion::TIMER => motion::resume(window),
            WM_DESTROY => {
                show_icon(window, NIM_DELETE);
                PostQuitMessage(0);
            }
            // Windows Explorer restarted and lost all icons.
            _ if message == state.taskbar_created => show_icon(window, NIM_ADD),
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    LRESULT(0)
}

fn show_icon(window: HWND, action: NOTIFY_ICON_MESSAGE) {
    let Some(state) = STATE.get() else { return };
    let mut icon = icon_data(window);
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = ICON_CLICKED;
    icon.hIcon = HICON(state.icon as _);
    copy(&state.tooltip.lock().unwrap(), &mut icon.szTip);
    let _ = unsafe { Shell_NotifyIconW(action, &icon) };
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: 1, ..Default::default() }
}

fn copy(text: &str, to: &mut [u16]) {
    let room = to.len() - 1; // the last character stays zero
    for (to, from) in to[..room].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

/// Returns the chosen item, or 0 when the menu was closed.
unsafe fn choose_from_menu(window: HWND, state: &State) -> usize {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return 0 };
        let checked = if state.autostart.is_on() { MF_CHECKED } else { MF_UNCHECKED };
        let title = HSTRING::from(concat!("Battery HUD ", env!("CARGO_PKG_VERSION")));
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &title);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let update = state.update.lock().unwrap().clone();
        let _ = match update {
            Update::None => Ok(()),
            Update::Available(version) => {
                AppendMenuW(menu, MF_STRING, UPDATE, &HSTRING::from(format!("Update to {version}")))
            }
            Update::Installing => AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("Updating...")),
        };
        let _ = AppendMenuW(menu, MF_STRING, REFRESH, w!("Refresh"));
        let _ = AppendMenuW(menu, MF_STRING | checked, AUTOSTART, w!("Start with Windows"));
        let _ = AppendMenuW(menu, MF_STRING, EXIT, w!("Exit"));
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let _ = SetForegroundWindow(window); // without this the menu stays open when clicking elsewhere
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, mouse.x, mouse.y, None, window, None);
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    }
}
