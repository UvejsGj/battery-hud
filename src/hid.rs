//! Talks to Logitech receivers, wired mice and the keyboard screen through the Windows HID files.

use crate::hidpp::{LONG_REPORT, SHORT_REPORT};
use crate::keyboard;
use crate::logitech::{OnReport, Transport};
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::IO::CancelIoEx;
use windows::core::PCWSTR;

const LOGITECH: u16 = 0x046D;
const STEELSERIES: u16 = 0x1038;
const SHARE_READ_WRITE: u32 = 3;

type Listener = Arc<Mutex<Option<OnReport>>>;

/// One receiver or wired mouse. Windows splits its HID++ interface into a short-report and a long-report
/// file. Requests go out on the long one, but a receiver says "no such device" on the short one, so both
/// are read.
struct HidTransport {
    product: u16,
    output: File,
    reports: Receiver<Vec<u8>>,
    readers: Vec<Reader>,
    listener: Listener,
}

/// Opens every connected Logitech HID++ interface that can be opened.
pub fn open_all() -> Vec<Box<dyn Transport>> {
    let devices: Vec<Device> = 
        device_paths().into_iter().filter_map(|path| Device::query(path, LOGITECH)).collect();
    let is = |device: &Device, length| device.input == length && device.output == length;
    devices
        .iter()
        .filter(|device| is(device, LONG_REPORT))
        .filter_map(|long| {
            let short = devices.iter().find(|d| d.interface() == long.interface() && is(d, SHORT_REPORT));
            HidTransport::open(long, short)
        })
        .map(|transport| Box::new(transport) as Box<dyn Transport>)
        .collect()
}

/// Opens the screen of a connected SteelSeries keyboard that `keyboard` can draw on.
pub fn open_screen() -> Option<File> {
    device_paths()
        .into_iter()
        .filter(|path| keyboard::is_screen(path))
        .filter_map(|path| Device::query(path, STEELSERIES))
        .find(|device| device.feature == keyboard::REPORT)?
        .open()
        .ok()
}

pub fn set_feature(file: &File, report: &[u8]) -> bool {
    let handle = HANDLE(file.as_raw_handle());
    unsafe { HidD_SetFeature(handle, report.as_ptr().cast::<c_void>(), report.len() as u32) != 0 }
}

impl HidTransport {
    fn open(long: &Device, short: Option<&Device>) -> Option<Self> {
        // Windows runs the calls on one file handle one after another, so a waiting read would block
        // writes. Reading therefore uses handles of its own.
        let output = long.open().ok()?;
        let (sender, reports) = channel();
        let listener = Listener::default();
        let mut readers = vec![Reader::start(long, sender.clone(), listener.clone())?];
        readers.extend(short.and_then(|short| Reader::start(short, sender, listener.clone())));
        Some(Self { product: long.product, output, reports, readers, listener })
    }
}

impl Transport for HidTransport {
    fn product(&self) -> u16 {
        self.product
    }

    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>> {
        while self.reports.try_recv().is_ok() {} // forget late answers to earlier requests

        (&self.output).write_all(report).ok()?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let report = self.reports.recv_timeout(left).ok()?;
            if is_reply(&report) {
                return Some(report);
            }
        }
    }

    fn listen(&self, on_report: OnReport) {
        *self.listener.lock().unwrap() = Some(on_report);
    }
}

impl Drop for HidTransport {
    fn drop(&mut self) {
        self.readers.iter_mut().for_each(Reader::stop);
    }
}

/// A thread that waits for input reports until it is stopped or the device is unplugged.
struct Reader {
    file: Arc<File>,
    stopping: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Reader {
    fn start(device: &Device, reports: Sender<Vec<u8>>, listener: Listener) -> Option<Self> {
        let file = Arc::new(device.open().ok()?);
        let stopping = Arc::new(AtomicBool::new(false));
        let (input, stop, mut buffer) = (file.clone(), stopping.clone(), vec![0; device.input]);
        let thread = std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let Ok(length) = (&*input).read(&mut buffer) else { return };
                if let Some(listener) = &*listener.lock().unwrap() {
                    listener(&buffer[..length]);
                }
                let _ = reports.send(buffer[..length].to_vec());
            }
        });
        Some(Self { file, stopping, thread })
    }

    fn stop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        // Cancelling only works while the thread is waiting, so repeat until it has ended. Give up after a
        // second rather than hang: a thread left behind ends with the next report.
        for _ in 0..1000 {
            if self.thread.is_finished() {
                return;
            }
            let _ = unsafe { CancelIoEx(HANDLE(self.file.as_raw_handle()), None) };
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

struct Device {
    path: String,
    product: u16,
    input: usize,
    output: usize,
    feature: usize,
}

impl Device {
    /// Returns None for devices of other makers.
    fn query(path: String, maker: u16) -> Option<Self> {
        // Asking for no access works even for devices that another program holds.
        let file = OpenOptions::new().access_mode(0).share_mode(SHARE_READ_WRITE).open(&path).ok()?;
        let handle = HANDLE(file.as_raw_handle());
        let mut attributes =
            HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut caps = HIDP_CAPS::default();
        unsafe {
            if HidD_GetAttributes(handle, &mut attributes) == 0 || attributes.VendorID != maker {
                return None;
            }
            let mut description = PHIDP_PREPARSED_DATA::default();
            if HidD_GetPreparsedData(handle, &mut description) == 0 {
                return None;
            }
            let status = HidP_GetCaps(description, &mut caps);
            let _ = HidD_FreePreparsedData(description);
            if status != HIDP_STATUS_SUCCESS {
                return None;
            }
        }
        Some(Self {
            path,
            product: attributes.ProductID,
            input: caps.InputReportByteLength.into(),
            output: caps.OutputReportByteLength.into(),
            feature: caps.FeatureReportByteLength.into(),
        })
    }

    fn open(&self) -> std::io::Result<File> {
        OpenOptions::new().read(true).write(true).share_mode(SHARE_READ_WRITE).open(&self.path)
    }

    /// `\\?\hid#vid_046d&pid_c547&mi_02&col02#...` up to `&col`, which both files of an interface share.
    fn interface(&self) -> &str {
        let end = self.path.to_ascii_lowercase().find("&col");
        &self.path[..end.unwrap_or(self.path.len())]
    }
}

/// The paths of all connected HID devices.
fn device_paths() -> Vec<String> {
    let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    let mut buffer = Vec::new();
    unsafe {
        let mut length = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut length, &GUID_DEVINTERFACE_HID, PCWSTR::null(), present)
            != CR_SUCCESS
        {
            return Vec::new();
        }
        buffer.resize(length as usize + 1024, 0); // spare room for a device that is plugged in right now
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_HID, PCWSTR::null(), &mut buffer, present)
            != CR_SUCCESS
        {
            return Vec::new();
        }
    }
    buffer.split(|c| *c == 0).take_while(|path| !path.is_empty()).map(String::from_utf16_lossy).collect()
}
