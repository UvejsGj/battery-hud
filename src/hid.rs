//! Talks to receivers, wired mice and the keyboard screen through the Windows HID files.

use crate::hidpp::{LONG_REPORT, SHORT_REPORT};
use crate::keyboard::{self, Format};
use crate::logitech::{self, OnReport, Transport};
use crate::motion::BLUETOOTH;
use crate::{bluetooth, razer, sony, steelseries};
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_LastArrivalDate, DEVPROP_TYPE_FILETIME};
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

/// The connected ones of these products, to listen to them.
pub fn controllers(maker: u16, products: &[u16]) -> Vec<Box<dyn sony::Controller>> {
    devices(maker)
        .filter(|device| products.contains(&device.product))
        .map(|device| Box::new(HidController(device)) as Box<dyn sony::Controller>)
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
    found.then(|| until_zero(&name))
}

fn until_zero(text: &[u16]) -> String {
    let length = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..length])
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

struct HidController(Device);

impl HidController {
    fn open(&self) -> Option<File> {
        // Without the right to write, so that nothing can go wrong in a game.
        OpenOptions::new().read(true).share_mode(SHARE_READ_WRITE).open(&self.0.path).ok()
    }

    /// Asks for a report with facts about it.
    fn feature(&self, id: u8, length: usize) -> Option<Vec<u8>> {
        let mut report = vec![0u8; self.0.feature.max(length)];
        report[0] = id;
        let size = report.len() as u32;
        let file = self.open()?;
        let handle = HANDLE(file.as_raw_handle());
        let found = unsafe { HidD_GetFeature(handle, report.as_mut_ptr().cast::<c_void>(), size) != 0 };
        found.then_some(report)
    }
}

impl sony::Controller for HidController {
    fn product(&self) -> u16 {
        self.0.product
    }

    fn bluetooth(&self) -> bool {
        self.0.path.to_ascii_lowercase().contains(OLDER_BLUETOOTH)
    }

    fn hear(&self, is_wanted: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>> {
        let (sender, reports) = channel();
        let mut reader = Reader::start(Arc::new(self.open()?), self.0.input, sender, Listener::default());
        let report = wait_for(&reports, is_wanted, timeout);
        reader.stop();
        report
    }

    fn address(&self) -> Option<u64> {
        if self.bluetooth() {
            let file = self.open()?;
            let handle = HANDLE(file.as_raw_handle());
            let mut text = [0u16; 127];
            let size = size_of_val(&text) as u32;
            let found = unsafe { HidD_GetSerialNumberString(handle, text.as_mut_ptr().cast::<c_void>(), size) != 0 };
            return u64::from_str_radix(&until_zero(&text), 16).ok().filter(|_| found);
        }
        const ADDRESS: u8 = 0x12;
        let report = self.feature(ADDRESS, 7)?;
        Some(report[1..7].iter().rev().fold(0, |address, byte| address << 8 | u64::from(*byte)))
    }

    fn connected_for(&self) -> Option<Duration> {
        /// From the year 1601, where Windows starts to count, to 1970.
        const TO_1970: Duration = Duration::from_secs(11_644_473_600);
        // `\\?\hid#vid_054c&pid_09cc&mi_03#7&f693eef&0&0000#{...}` is `HID\VID_054C&PID_09CC&MI_03\7&F693EEF&0&0000`.
        let id = self.0.path.strip_prefix(r"\\?\")?.rsplit_once('#')?.0.replace('#', r"\");
        let bytes = bluetooth::property(&id, &DEVPKEY_Device_LastArrivalDate, DEVPROP_TYPE_FILETIME)?;
        let connected = Duration::from_nanos(u64::from_le_bytes(bytes.try_into().ok()?).checked_mul(100)?);
        (SystemTime::now().duration_since(UNIX_EPOCH).ok()? + TO_1970).checked_sub(connected)
    }

    fn ask_for_long_reports(&self) {
        /// How its motion sensors are set. The answer does not matter, the question alone switches it.
        const MOTION: u8 = 0x02;
        self.feature(MOTION, 37);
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
        let start = |device: &Device, sender| {
            Some(Reader::start(Arc::new(device.open().ok()?), device.input, sender, listener.clone()))
        };
        let mut readers = vec![start(main, sender.clone())?];
        readers.extend(short.and_then(|short| start(short, sender)));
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

        wait_for(&self.reports, is_reply, timeout)
    }

    fn listen(&self, on_report: OnReport) {
        *self.listener.lock().unwrap() = Some(on_report);
    }
}

fn wait_for(reports: &Receiver<Vec<u8>>, is_wanted: &dyn Fn(&[u8]) -> bool, timeout: Duration) -> Option<Vec<u8>> {
    let deadline = Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let report = reports.recv_timeout(left).ok()?;
        if is_wanted(&report) {
            return Some(report);
        }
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
    /// `length` is how long the longest report is.
    fn start(file: Arc<File>, length: usize, reports: Sender<Vec<u8>>, listener: Listener) -> Self {
        let stopping = Arc::new(AtomicBool::new(false));
        let (input, stop, mut buffer) = (file.clone(), stopping.clone(), vec![0; length]);
        let thread = std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let Ok(length) = (&*input).read(&mut buffer) else { return };
                if let Some(listener) = &*listener.lock().unwrap() {
                    listener(&buffer[..length]);
                }
                let _ = reports.send(buffer[..length].to_vec());
            }
        });
        Self { file, stopping, thread }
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
