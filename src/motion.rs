//! Finds out which mouse is being used, so that the screen can show that one.
//!
//! Windows sends a message for every movement, up to thousands a second. One is enough, so the messages are
//! switched off after the first and on again a second later.

use crate::model::DeviceId;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

/// The window gets WM_TIMER with this number when it is time to call `resume`.
pub const TIMER: usize = 1;
const PAUSE_MS: u32 = 1000;

/// In the (lowercase) path of every mouse and keyboard that is connected with Bluetooth Low Energy.
pub const BLUETOOTH: &str = "{00001812-";

/// Makes Windows send WM_INPUT to the window when any mouse is used, also while other programs are in front.
pub fn resume(window: HWND) {
    let _ = unsafe { KillTimer(Some(window), TIMER) };
    register(RIDEV_INPUTSINK, window);
}

/// Handles WM_INPUT. Returns the mouse that was used.
pub fn used_mouse(window: HWND, message: LPARAM) -> Option<DeviceId> {
    let device = device(HRAWINPUT(message.0 as _))?;
    register(RIDEV_REMOVE, HWND::default()); // Windows wants no window here
    unsafe { SetTimer(Some(window), TIMER, PAUSE_MS, None) };
    device_id(&path(device)?)
}

/// Every mouse that Windows knows at the moment, also those that are not used.
pub fn connected_mice() -> Vec<DeviceId> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0;
    unsafe { GetRawInputDeviceList(None, &mut count, size) };
    let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize + 16]; // some may be added right now
    count = devices.len() as u32;
    let copied = unsafe { GetRawInputDeviceList(Some(devices.as_mut_ptr()), &mut count, size) };
    devices.truncate(if copied == u32::MAX { 0 } else { copied as usize });
    let mice = devices.iter().filter(|device| device.dwType == RIM_TYPEMOUSE);
    mice.filter_map(|mouse| device_id(&path(mouse.hDevice)?)).collect()
}

/// `\\?\HID#VID_046D&PID_C54D&MI_00#...` has the maker and product. With Bluetooth, the address is there too:
/// `\\?\HID#{00001812-...}_Dev_VID&02046d_PID&b034_REV&0007_f1a2b3c4d5e6&Col01#...`
pub fn device_id(path: &str) -> Option<DeviceId> {
    let path = path.to_ascii_lowercase();
    if path.contains(BLUETOOTH) {
        let is_address = |part: &&str| part.len() == 12 && part.bytes().all(|b| b.is_ascii_hexdigit());
        let address = path.split(['#', '&', '_']).find(is_address)?;
        return Some(DeviceId::Bluetooth(u64::from_str_radix(address, 16).ok()?));
    }
    let number = |text: &str| u16::from_str_radix(text.get(..4)?, 16).ok();
    let (_, maker) = path.split_once("vid_")?;
    let (_, product) = maker.split_once("&pid_")?;
    Some(DeviceId::Usb { maker: number(maker)?, product: number(product)? })
}

fn register(flags: RAWINPUTDEVICE_FLAGS, window: HWND) {
    // Usage 2 on page 1 means mice. Nothing is asked for from keyboards.
    let mice = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: window };
    let _ = unsafe { RegisterRawInputDevices(&[mice], size_of::<RAWINPUTDEVICE>() as u32) };
}

/// The mouse that was moved or clicked, or None when nothing really happened.
fn device(input: HRAWINPUT) -> Option<HANDLE> {
    let mut data = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    unsafe {
        let to = Some(&mut data as *mut _ as *mut _);
        let copied = GetRawInputData(input, RID_INPUT, to, &mut size, size_of::<RAWINPUTHEADER>() as u32);
        if copied == u32::MAX || data.header.dwType != RIM_TYPEMOUSE.0 {
            return None;
        }
        let mouse = data.data.mouse;
        let used = mouse.lLastX != 0 || mouse.lLastY != 0 || mouse.Anonymous.Anonymous.usButtonFlags != 0;
        used.then_some(data.header.hDevice)
    }
}

fn path(device: HANDLE) -> Option<String> {
    let mut buffer = [0u16; 512];
    let mut length = buffer.len() as u32;
    let to = Some(buffer.as_mut_ptr() as *mut _);
    let copied = unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, to, &mut length) };
    let text = buffer.get(..copied as usize)?; // an error is a huge number
    Some(String::from_utf16_lossy(text))
}
