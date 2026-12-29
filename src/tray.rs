//! The icon near the clock, with its tooltip and menu. A click on it opens the panel.

use crate::away::{self, Away};
use crate::display;
use crate::flyout::{self, Content};
use crate::glide::Glide;
use crate::history::Clock;
use crate::menu::{Action, Item, Menu, Update};
use crate::model::DeviceId;
use crate::panel::{self, Colors, Measure, Screen, View};
use crate::settings::{Change, Settings, TrayIcon};
use crate::startup::Autostart;
use crate::updater::Report;
use crate::{hid, issue, log, motion, self_update, tray_icon};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const NAME: PCWSTR = w!("Battery HUD");
/// build.rs puts the icons into the program under these numbers.
pub const ICON: PCWSTR = PCWSTR(1 as _);
pub const ICON_LOW: PCWSTR = PCWSTR(2 as _);
/// Tells the icons of a program apart. This one has a single icon.
const ICON_NUMBER: u32 = 1;
const ICON_CLICKED: u32 = WM_APP;
const CHANGED: u32 = WM_APP + 1;
/// Opens the panel. The answer is 1, so that whoever asks knows that it worked.
const OPEN: u32 = WM_APP + 2;
/// How long the running copy may take to answer, or to get its window.
const PATIENCE: Duration = Duration::from_secs(3);
/// Windows does not wait much longer before the PC sleeps.
const BEFORE_SLEEP: Duration = Duration::from_secs(1);

/// What the tray calls.
pub struct Handlers {
    /// For the Refresh button, and whenever a device is plugged in or removed.
    pub refresh: Box<dyn Fn() + Send + Sync>,
    /// Gets the mouse in use, about once a second.
    pub mouse_used: Box<dyn Fn(DeviceId) + Send + Sync>,
    /// Nobody is there (true), or someone came back. What it returns ends when the keyboard screen is off or on.
    pub away: Box<dyn Fn(bool) -> Receiver<()> + Send + Sync>,
    /// The user wants the version that `set_update` offers.
    pub update: Box<dyn Fn() + Send + Sync>,
    /// The user wants to know whether there is an update. The answer comes with `set_update`.
    pub check: Box<dyn Fn() + Send + Sync>,
    /// The user chose something that has to be saved. Returns the settings with it.
    pub change: Box<dyn Fn(&Change) -> Changed + Send + Sync>,
}

type Changed = std::result::Result<Settings, String>;

/// The window procedure is a plain function, so what it needs is kept here.
struct State {
    handlers: Handlers,
    autostart: Autostart,
    menu: Mutex<Menu>,
    /// Empty until the devices were read for the first time.
    report: Mutex<Report>,
    /// Whether the panel was open when a click on the icon began, which closes it.
    was_open: AtomicBool,
    /// Whether the facts for GitHub were asked for since the panel shows their page.
    collecting: AtomicBool,
    away: Mutex<Away>,
    /// What `handlers.away` was told last.
    is_away: AtomicBool,
    /// Whether the user chose Exit.
    exit_chosen: AtomicBool,
    logo: isize,
    logo_low: isize,
    /// How many pixels wide and high the icon is.
    icon_size: usize,
    /// The last icon with a battery level.
    drawn: Mutex<Option<Drawn>>,
    taskbar_created: u32,
}

struct Drawn {
    /// What it shows: the percent, and whether that is low.
    look: (TrayIcon, u8, bool),
    icon: isize,
}

impl State {
    fn logo(&self) -> HICON {
        let low = self.report.lock().unwrap().low;
        HICON(if low { self.logo_low } else { self.logo } as _)
    }

    /// Only for the thread of the window, because the icon from before is gone after this.
    fn current_icon(&self) -> HICON {
        let look = {
            let (menu, report) = (self.menu.lock().unwrap(), self.report.lock().unwrap());
            let percent = tray_icon::level(&report, &menu.settings).and_then(|level| level.percent);
            percent.map(|percent| (menu.settings.tray_icon, percent, report.low))
        };
        let Some(look) = look else { return self.logo() };
        let mut drawn = self.drawn.lock().unwrap();
        if let Some(drawn) = drawn.as_ref().filter(|drawn| drawn.look == look) {
            return HICON(drawn.icon as _);
        }
        let (style, percent, low) = look;
        let Ok(icon) = tray_icon::icon(style, percent, low, self.icon_size) else { return self.logo() };
        if let Some(old) = drawn.replace(Drawn { look, icon: icon.0 as isize }) {
            let _ = unsafe { DestroyIcon(HICON(old.icon as _)) }; // the taskbar has its own copy
        }
        icon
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
                menu: Mutex::new(Menu { settings, devices: Vec::new(), update: Update::None, facts: None }),
                report: Mutex::default(),
                was_open: AtomicBool::new(false),
                collecting: AtomicBool::new(false),
                away: Mutex::default(),
                is_away: AtomicBool::new(false),
                exit_chosen: AtomicBool::new(false),
                logo: load(ICON)?.0 as isize,
                logo_low: load(ICON_LOW)?.0 as isize,
                icon_size: width.max(16) as usize,
                drawn: Mutex::default(),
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
            away::watch(window);
            look_who_is_there(window);
            Ok(Self(window))
        }
    }

    pub fn show(&self, report: Report) {
        if let Some(state) = STATE.get() {
            state.menu.lock().unwrap().devices = report.names.clone();
            *state.report.lock().unwrap() = report;
            self.changed();
        }
    }

    pub fn set_update(&self, update: Update) {
        if let Some(state) = STATE.get() {
            state.menu.lock().unwrap().update = update;
            self.changed();
        }
    }

    fn changed(&self) {
        let _ = unsafe { PostMessageW(Some(self.0), CHANGED, WPARAM(0), LPARAM(0)) };
    }

    /// Shows a notification. A click on it opens the panel.
    pub fn notify(&self, title: &str, text: &str) {
        let Some(state) = STATE.get() else { return };
        let mut icon = icon_data(self.0);
        icon.uFlags = NIF_INFO;
        icon.dwInfoFlags = NIIF_USER; // with this icon
        icon.hBalloonIcon = state.logo();
        copy(title, &mut icon.szInfoTitle);
        copy(text, &mut icon.szInfo);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) };
    }

    /// Opens the panel.
    pub fn open(&self) {
        let _ = unsafe { PostMessageW(Some(self.0), OPEN, WPARAM(0), LPARAM(0)) };
    }

    /// Ends `run`.
    pub fn close(&self) {
        let _ = unsafe { PostMessageW(Some(self.0), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    /// Handles clicks until the user chooses Exit. Returns false when something else ended it.
    pub fn run(self) -> bool {
        let mut message = MSG::default();
        unsafe {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
        STATE.get().is_some_and(|state| state.exit_chosen.load(Ordering::Relaxed))
    }
}

/// Opens the panel of the copy that is already running. Returns false when it does not answer. Beta 9 and older do not.
pub fn open_running() -> bool {
    let give_up = Instant::now() + PATIENCE;
    let window = loop {
        match unsafe { FindWindowW(NAME, NAME) } {
            Ok(window) => break window,
            Err(_) if Instant::now() > give_up => return false,
            Err(_) => std::thread::sleep(Duration::from_millis(50)), // it has just been started too
        }
    };
    let (mut process, mut answer) = (0, 0);
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut process));
        let _ = AllowSetForegroundWindow(process); // or the panel opens behind the other windows
        let (flags, time) = (SMTO_ABORTIFHUNG, PATIENCE.as_millis() as u32);
        SendMessageTimeoutW(window, OPEN, WPARAM(0), LPARAM(0), flags, time, Some(&mut answer));
    }
    answer == 1
}

pub fn show_error(text: &str) {
    log::write(text);
    unsafe { MessageBoxW(None, &HSTRING::from(text), NAME, MB_ICONERROR) };
}

unsafe extern "system" fn window_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let state = STATE.get().expect("set before the window is created");
    unsafe {
        match message {
            ICON_CLICKED => match l.0 as u32 {
                WM_LBUTTONDOWN => state.was_open.store(flyout::is_open(), Ordering::Relaxed),
                // The first of the two clicks opened the panel.
                WM_LBUTTONDBLCLK => state.was_open.store(false, Ordering::Relaxed),
                WM_LBUTTONUP if state.was_open.load(Ordering::Relaxed) => flyout::close(),
                WM_LBUTTONUP => {
                    let mut mouse = POINT::default();
                    let _ = GetCursorPos(&mut mouse);
                    open_panel(window, mouse, Screen::default());
                }
                NIN_BALLOONUSERCLICK => open_panel(window, place_of_icon(window), Screen::default()),
                WM_RBUTTONUP => {
                    if let Some(action) = choose_from_menu(window, state) {
                        if action == Action::Check {
                            open_panel(window, place_of_icon(window), Screen::Settings); // it shows the answer
                        }
                        act(window, action);
                    }
                }
                _ => {}
            },
            CHANGED => {
                show_icon(window, NIM_MODIFY);
                flyout::refresh();
            }
            OPEN => {
                open_panel(window, place_of_icon(window), Screen::default());
                return LRESULT(1);
            }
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
            WM_TIMER if w.0 == away::TIMER => _ = look_who_is_there(window),
            WM_WTSSESSION_CHANGE | WM_POWERBROADCAST => {
                let asleep = {
                    let mut away = state.away.lock().unwrap();
                    away.hear(message, w.0);
                    away.asleep
                };
                // The keyboard may keep its power, and then also the last picture it got.
                if look_who_is_there(window) && asleep {
                    let _ = (state.handlers.away)(true).recv_timeout(BEFORE_SLEEP);
                }
                return LRESULT(1);
            }
            // Windows ends the program right after this.
            WM_ENDSESSION if w.0 != 0 => log::closed("because Windows is shutting down or you signed out"),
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

fn open_panel(window: HWND, icon: POINT, screen: Screen) {
    let state = STATE.get().expect("set before the window is created");
    {
        let mut menu = state.menu.lock().unwrap();
        if menu.update.can_check() {
            menu.update = Update::None; // an answer from before may no longer be true
        }
    }
    if let Err(error) = flyout::open(window, Content { view, act }, icon, screen) {
        show_error(&format!("The panel does not open. Right-click the icon instead.\n\n{error}"));
    }
}

/// The arrow beside the clock when the icon is behind it.
fn place_of_icon(window: HWND) -> POINT {
    let icon = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: window,
        uID: ICON_NUMBER,
        ..Default::default()
    };
    unsafe {
        let place = Shell_NotifyIconGetRect(&icon).unwrap_or_else(|_| {
            // The corner where the clock usually is.
            let (right, bottom) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            RECT { left: right - 2, top: bottom - 2, right, bottom }
        });
        POINT { x: (place.left + place.right) / 2, y: (place.top + place.bottom) / 2 }
    }
}

/// Tells when the user left or came back. Returns whether nobody is there.
fn look_who_is_there(window: HWND) -> bool {
    let state = STATE.get().expect("set before the window is created");
    let limit = state.menu.lock().unwrap().settings.screen_off();
    let (away, idle) = (*state.away.lock().unwrap(), away::idle());
    away::look_again(window, away.next_look(idle, limit));
    let is_away = away.is(idle, limit);
    if state.is_away.swap(is_away, Ordering::Relaxed) != is_away {
        (state.handlers.away)(is_away);
    }
    is_away
}

/// What the panel shows.
fn view(window: HWND, screen: Screen, colors: &Colors, glide: &mut Glide, measure: Measure) -> View {
    let state = STATE.get().expect("set before the window is created");
    let missing = screen == Screen::Missing;
    if state.collecting.swap(missing, Ordering::Relaxed) != missing {
        state.menu.lock().unwrap().facts = None;
        if missing {
            collect_facts(Tray(window), state);
        }
    }
    let (menu, mut report) = (state.menu.lock().unwrap(), state.report.lock().unwrap());
    report.clock = Clock::now(); // the report can be older
    panel::view(screen, &menu, &report, state.autostart.is_on(), colors, glide, measure)
}

/// On another thread, because a device may take a moment to answer.
fn collect_facts(tray: Tray, state: &'static State) {
    std::thread::spawn(move || {
        let products = hid::products();
        let facts = issue::facts(&state.report.lock().unwrap(), &issue::windows_build(), &products);
        state.menu.lock().unwrap().facts = Some(facts);
        tray.changed();
    });
}

/// Does what the user chose in the panel or in the menu.
fn act(window: HWND, action: Action) {
    let state = STATE.get().expect("set before the window is created");
    match action {
        Action::Refresh => (state.handlers.refresh)(),
        Action::Update => (state.handlers.update)(),
        Action::Check => {
            let mut menu = state.menu.lock().unwrap();
            // The answer to an earlier look may have come while the user clicked.
            if menu.update.can_check() {
                menu.update = Update::Checking;
                (state.handlers.check)();
            }
        }
        Action::ReadMore => {
            let version = match &state.menu.lock().unwrap().update {
                Update::Available { version, .. } => version.clone(),
                _ => return,
            };
            let page = self_update::page(&version);
            if !issue::open(&page) {
                show_error(&format!("The browser does not open. You can go there yourself:\n\n{page}"));
            }
        }
        Action::Change(change) => match (state.handlers.change)(&change) {
            Ok(settings) => {
                state.menu.lock().unwrap().settings = settings;
                look_who_is_there(window);
            }
            Err(error) => show_error(&format!("This was not changed.\n\n{error}")),
        },
        Action::Autostart => {
            if let Err(error) = state.autostart.set(!state.autostart.is_on()) {
                show_error(&format!("Windows did not save this setting.\n\n{error}"));
            }
        }
        Action::OpenIssue => {
            let facts = state.menu.lock().unwrap().facts.clone().unwrap_or_default();
            if !issue::open(&issue::address(&facts)) {
                show_error(&format!("The browser does not open. You can go there yourself:\n\n{}", issue::ISSUES));
            }
        }
        Action::OpenLog => {
            let file = log::file().map(|file| file.display().to_string()).unwrap_or_default();
            if !issue::open(&file) {
                show_error(&format!("The problem log does not open. You find it here:\n\n{file}"));
            }
        }
        Action::Exit => {
            state.exit_chosen.store(true, Ordering::Relaxed);
            // The panel belongs to this window and goes with it.
            let _ = unsafe { DestroyWindow(window) };
        }
    }
    show_icon(window, NIM_MODIFY);
    flyout::refresh();
}

fn show_icon(window: HWND, action: NOTIFY_ICON_MESSAGE) {
    let Some(state) = STATE.get() else { return };
    let mut icon = icon_data(window);
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = ICON_CLICKED;
    icon.hIcon = state.current_icon();
    copy(&tooltip(&state.report.lock().unwrap()), &mut icon.szTip);
    // No lock may last until here: Windows can call the window procedure again while it waits for the taskbar.
    let _ = unsafe { Shell_NotifyIconW(action, &icon) };
}

fn tooltip(report: &Report) -> String {
    if report.all.is_empty() { "Battery HUD".into() } else { display::tooltip(&report.shown, report.reached) }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: ICON_NUMBER, ..Default::default() }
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
