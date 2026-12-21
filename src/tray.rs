//! The icon near the clock, with its tooltip and menu.

use crate::menu::{Action, Item, Menu, Update};
use crate::model::DeviceId;
use crate::motion;
use crate::settings::{Change, Settings};
use crate::startup::Autostart;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const NAME: PCWSTR = w!("Battery HUD");
/// build.rs puts the icons into the program under these numbers.
const ICON: PCWSTR = PCWSTR(1 as _);
const ICON_LOW: PCWSTR = PCWSTR(2 as _);
const ICON_CLICKED: u32 = WM_APP;
const ICON_CHANGED: u32 = WM_APP + 1;

/// What the tray calls.
pub struct Handlers {
    /// For the Refresh menu item, and whenever a device is plugged in or removed.
    pub refresh: Box<dyn Fn() + Send + Sync>,
    /// Gets the mouse in use, about once a second.
    pub mouse_used: Box<dyn Fn(DeviceId) + Send + Sync>,
    /// The user wants the version that `set_update` offers.
    pub update: Box<dyn Fn() + Send + Sync>,
    /// The user chose something in the menu that has to be saved. Returns the settings with it.
    pub change: Box<dyn Fn(&Change) -> Changed + Send + Sync>,
}

type Changed = std::result::Result<Settings, String>;

/// The window procedure is a plain function, so what it needs is kept here.
struct State {
    handlers: Handlers,
    autostart: Autostart,
    menu: Mutex<Menu>,
    /// The tooltip, and whether a battery is low.
    shown: Mutex<(String, bool)>,
    icon: isize,
    icon_low: isize,
    taskbar_created: u32,
}

impl State {
    fn current_icon(&self) -> HICON {
        let low = self.shown.lock().unwrap().1;
        HICON(if low { self.icon_low } else { self.icon } as _)
    }
}

static STATE: OnceLock<State> = OnceLock::new();

#[derive(Clone, Copy)]
pub struct Tray(HWND);

// SAFETY: other threads only post messages to the window, which Windows allows from any thread.
unsafe impl Send for Tray {}

impl Tray {
    pub fn new(handlers: Handlers, settings: Settings, autostart: Autostart) -> Result<Self> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance: HINSTANCE = GetModuleHandleW(PCWSTR::null())?.into();
            let (width, height) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let load = |icon| LoadImageW(Some(instance), icon, IMAGE_ICON, width, height, LR_DEFAULTCOLOR);
            let state = State {
                handlers,
                autostart,
                menu: Mutex::new(Menu { settings, devices: Vec::new(), update: Update::None }),
                shown: Mutex::new(("Battery HUD".into(), false)),
                icon: load(ICON)?.0 as isize,
                icon_low: load(ICON_LOW)?.0 as isize,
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

    /// `low` turns the icon red. The menu lists the `devices`.
    pub fn show(&self, tooltip: String, low: bool, devices: Vec<String>) {
        if let Some(state) = STATE.get() {
            state.menu.lock().unwrap().devices = devices;
            *state.shown.lock().unwrap() = (tooltip, low);
            let _ = unsafe { PostMessageW(Some(self.0), ICON_CHANGED, WPARAM(0), LPARAM(0)) };
        }
    }

    pub fn set_update(&self, update: Update) {
        if let Some(state) = STATE.get() {
            state.menu.lock().unwrap().update = update;
        }
    }

    /// Shows a notification. A click on it opens the menu.
    pub fn notify(&self, title: &str, text: &str) {
        let Some(state) = STATE.get() else { return };
        let mut icon = icon_data(self.0);
        icon.uFlags = NIF_INFO | NIF_ICON;
        icon.dwInfoFlags = NIIF_USER; // with the icon of the app
        icon.hIcon = state.current_icon();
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
                None => {}
                Some(Action::Refresh) => (state.handlers.refresh)(),
                Some(Action::Update) => (state.handlers.update)(),
                Some(Action::Change(change)) => match (state.handlers.change)(&change) {
                    Ok(settings) => state.menu.lock().unwrap().settings = settings,
                    Err(error) => show_error(&format!("This was not changed.\n\n{error}")),
                },
                Some(Action::Autostart) => {
                    if let Err(error) = state.autostart.set(!state.autostart.is_on()) {
                        show_error(&format!("Windows did not save this setting.\n\n{error}"));
                    }
                }
                Some(Action::Exit) => _ = DestroyWindow(window),
            },
            ICON_CHANGED => show_icon(window, NIM_MODIFY),
            WM_DEVICECHANGE => {
                (state.handlers.refresh)();
                return LRESULT(1);
            }
            WM_INPUT => {
                if let Some(mouse) = motion::used_mouse(window, l) {
                    (state.handlers.mouse_used)(mouse);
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
    icon.hIcon = state.current_icon();
    copy(&state.shown.lock().unwrap().0, &mut icon.szTip);
    // No lock may last until here: Windows can call the window procedure again while it waits for the taskbar.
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

/// None when the menu was closed.
unsafe fn choose_from_menu(window: HWND, state: &State) -> Option<Action> {
    // The lock must not last while the menu is open, because the icon goes on changing.
    let items = state.menu.lock().unwrap().items(state.autostart.is_on());
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let mut actions = Vec::new();
        add(menu, items, &mut actions);
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let _ = SetForegroundWindow(window); // without this the menu stays open when clicking elsewhere
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, mouse.x, mouse.y, None, window, None);
        let _ = DestroyMenu(menu); // and the groups in it
        let number = usize::try_from(chosen.0).ok()?.checked_sub(1)?; // 0 means closed
        (number < actions.len()).then(|| actions.swap_remove(number))
    }
}

/// Collects the actions of the items. The first one gets number 1 in the menu.
unsafe fn add(menu: HMENU, items: Vec<Item>, actions: &mut Vec<Action>) {
    let label = |text: String| HSTRING::from(text.replace('&', "&&")); // a single one underlines the next letter
    for item in items {
        let _ = unsafe {
            match item {
                Item::Line => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Item::Text(text) => AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &label(text)),
                Item::Choice { text, ticked, action } => {
                    actions.push(action);
                    let tick = if ticked { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, MF_STRING | tick, actions.len(), &label(text))
                }
                Item::Group { text, items } => CreatePopupMenu().and_then(|group| {
                    add(group, items, actions);
                    AppendMenuW(menu, MF_POPUP, group.0 as usize, &label(text))
                }),
            }
        };
    }
}
