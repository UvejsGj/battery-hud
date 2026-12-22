//! Talks to receivers, wired mice and the keyboard screen through the Windows HID files.

use crate::hidpp::{LONG_REPORT, SHORT_REPORT};
use crate::keyboard::{self, Format};
use crate::logitech::{self, OnReport, Transport};
use crate::motion::BLUETOOTH;
use crate::{razer, steelseries};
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

/// Pages from here on are for the maker's own messages.
const VENDOR_PAGE: u16 = 0xFF00;
const SHARE_READ_WRITE: u32 = 3;
/// Like `BLUETOOTH`, for devices without Low Energy.
const OLDER_BLUETOOTH: &str = "{00001124-";

type Listener = Arc<Mutex<Option<OnReport>>>;

/// One receiver or wired device. Windows splits the HID++ interface of Logitech into a short-report and a
/// long-report file. Either kind of request can be answered on the other one, so both are read.
struct HidTransport {
    product: u16,
    outputs: Vec<(usize, File)>,
    reports: Receiver<Vec<u8>>,
    readers: Vec<Reader>,
    listener: Listener,
}

/// Opens every connected Logitech HID++ interface that can be opened.
pub fn open_all() -> Vec<Box<dyn Transport>> {
    // Windows knows the battery of Bluetooth devices, so they are left to `bluetooth`.
    let devices: Vec<Device> =
        devices(logitech::MAKER).filter(|d| !d.path.to_ascii_lowercase().contains(BLUETOOTH)).collect();
    let is = |device: &Device, length| device.input == length && device.output == length;
    devices
        .iter()
        .filter(|device| is(device, LONG_REPORT))
        .filter_map(|long| {
            let short = devices.iter().find(|d| d.interface() == long.interface() && is(d, SHORT_REPORT));
            HidTransport::open(long, short)
        })
        .collect()
}

/// Opens the connected ones of these products for the maker's own messages. The second number is the USB
/// interface to use.
pub fn open_interfaces(maker: u16, wanted: &[(u16, u8)]) -> Vec<Box<dyn Transport>> {
    let is_wanted = |device: &Device| {
        let path = device.path.to_ascii_lowercase();
        let on_interface = |number| path.contains(&format!("&mi_{number:02x}"));
        device.page >= VENDOR_PAGE
            && device.input > 0
            && device.output > 0
            && wanted.iter().any(|(product, interface)| *product == device.product && on_interface(*interface))
    };
    devices(maker).filter(is_wanted).filter_map(|device| HidTransport::open(&device, None)).collect()
}

/// Opens everything of this maker that has feature reports of this length.
pub fn open_features(maker: u16, length: usize) -> Vec<Box<dyn razer::Port>> {
    devices(maker)
        .filter(|device| device.feature == length)
        .filter_map(|device| {
            // Windows keeps mice and keyboards to itself, but feature reports need no access.
            let file = open_without_access(&device.path).ok()?;
            Some(Box::new(FeaturePort { product: device.product, file }) as Box<dyn razer::Port>)
        })
        .collect()
}

/// A model that is connected, as someone needs to know it who wants to read its battery.
#[derive(Clone, Debug)]
pub struct Product {
    pub maker: u16,
    pub product: u16,
    pub bluetooth: bool,
    /// None with Bluetooth, because that name can be the user's own.
    pub name: Option<String>,
    /// The ways for the maker's own messages: the USB interface, the page, and how long the messages are.
    pub channels: Vec<String>,
}

/// Everything on USB and Bluetooth, also from makers that this app does not know.
pub fn products() -> Vec<Product> {
    let mut products: Vec<Product> = Vec::new();
    for device in device_paths().into_iter().filter_map(Device::query) {
        let path = device.path.to_ascii_lowercase();
        let bluetooth = path.contains(BLUETOOTH) || path.contains(OLDER_BLUETOOTH);
        if !bluetooth && !path.contains("#vid_") {
            continue; // a part of the PC, such as its touchpad
        }
        let same = |p: &Product| (p.maker, p.product, p.bluetooth) == (device.maker, device.product, bluetooth);
        let index = products.iter().position(same).unwrap_or_else(|| {
            let (maker, product) = (device.maker, device.product);
            products.push(Product { maker, product, bluetooth, name: None, channels: Vec::new() });
            products.len() - 1
        });
        let product = &mut products[index];
        if product.name.is_none() && !bluetooth {
            product.name = open_without_access(&device.path).ok().and_then(|file| name(&file));
        }
        if device.page >= VENDOR_PAGE {
            let interface = path.split_once("&mi_").and_then(|(_, rest)| rest.get(..2)).unwrap_or("--");
            let Device { page, input, output, feature, .. } = device;
            product.channels.push(format!("{interface} {page:04x} {input}/{output}/{feature}"));
        }
    }
    products
}

/// What the maker calls it.
fn name(file: &File) -> Option<String> {
    let mut name = [0u16; 127]; // the longest one that USB allows
    let handle = HANDLE(file.as_raw_handle());
    let size = size_of_val(&name) as u32;
    let found = unsafe { HidD_GetProductString(handle, name.as_mut_ptr().cast::<c_void>(), size) != 0 };
    let length = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    found.then(|| String::from_utf16_lossy(&name[..length]))
}

struct FeaturePort {
    product: u16,
    file: File,
}

impl razer::Port for FeaturePort {
    fn product(&self) -> u16 {
        self.product
    }

    fn name(&self) -> Option<String> {
        name(&self.file)
    }

    fn set(&self, report: &[u8]) -> bool {
        set_feature(&self.file, report)
    }

    fn get(&self, report: &mut [u8]) -> bool {
        let handle = HANDLE(self.file.as_raw_handle());
        unsafe { HidD_GetFeature(handle, report.as_mut_ptr().cast::<c_void>(), report.len() as u32) != 0 }
    }
}

/// Opens the screen of a connected SteelSeries keyboard that `keyboard` can draw on.
pub fn open_screen() -> Option<(File, &'static Format)> {
    devices(steelseries::MAKER).find_map(|device| {
        let format = keyboard::format(&device.path).filter(|format| device.feature == format.length)?;
        Some((device.open().ok()?, format))
    })
}

pub fn set_feature(file: &File, report: &[u8]) -> bool {
    let handle = HANDLE(file.as_raw_handle());
    unsafe { HidD_SetFeature(handle, report.as_ptr().cast::<c_void>(), report.len() as u32) != 0 }
}

impl HidTransport {
    fn open(main: &Device, short: Option<&Device>) -> Option<Box<dyn Transport>> {
        // Windows runs the calls on one file handle one after another, so a waiting read would block
        // writes. Reading therefore uses handles of its own.
        let mut outputs = vec![(main.output, main.open().ok()?)];
        outputs.extend(short.and_then(|short| Some((short.output, short.open().ok()?))));
        let (sender, reports) = channel();
        let listener = Listener::default();
        let mut readers = vec![Reader::start(main, sender.clone(), listener.clone())?];
        readers.extend(short.and_then(|short| Reader::start(short, sender, listener.clone())));
        Some(Box::new(Self { product: main.product, outputs, reports, readers, listener }))
    }
}

impl Transport for HidTransport {
    fn product(&self) -> u16 {
        self.product
    }

    fn request(&self, report: &[u8], is_reply: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>> {
        while self.reports.try_recv().is_ok() {} // forget late answers to earlier requests

        // Windows only accepts whole reports, and Logitech's two kinds have their own length.
        let same_length = self.outputs.iter().find(|(length, _)| *length == report.len());
        let (length, output) = same_length.unwrap_or(&self.outputs[0]);
        let mut whole = report.to_vec();
        whole.resize(*length, 0);
        (&*output).write_all(&whole).ok()?;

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
    maker: u16,
    product: u16,
    page: u16,
    input: usize,
    output: usize,
    feature: usize,
}

impl Device {
    fn query(path: String) -> Option<Self> {
        let file = open_without_access(&path).ok()?;
        let handle = HANDLE(file.as_raw_handle());
        let mut attributes =
            HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut caps = HIDP_CAPS::default();
        unsafe {
            if HidD_GetAttributes(handle, &mut attributes) == 0 {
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
            maker: attributes.VendorID,
            product: attributes.ProductID,
            page: caps.UsagePage,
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

/// This works even for devices that another program holds.
fn open_without_access(path: &str) -> std::io::Result<File> {
    OpenOptions::new().access_mode(0).share_mode(SHARE_READ_WRITE).open(path)
}

fn devices(maker: u16) -> impl Iterator<Item = Device> {
    device_paths().into_iter().filter_map(Device::query).filter(move |device| device.maker == maker)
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
