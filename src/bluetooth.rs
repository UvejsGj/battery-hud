//! The battery of Bluetooth headsets, mice and keyboards of any maker, as far as Windows knows it.

use crate::model::{DeviceId, DeviceStatus, Found, Kind, Level};
use crate::motion;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, HSTRING, PCWSTR, w};

/// Windows has no names for these two. The battery is a percentage.
const BATTERY: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const CONNECTED: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

/// Windows lists a Bluetooth device as several of these: one for the device and one for each service.
pub struct Node {
    pub id: String,
    pub battery: Option<u8>,
    pub connected: Option<bool>,
    pub name: Option<String>,
}

/// The two kinds of Bluetooth: how their devices start, and the service that tells what they are.
const CLASSIC: (&str, &str) = (r"BTHENUM\DEV_", r"BTHENUM\{0000111E-"); // hands-free, so a headset
const LOW_ENERGY: (&str, &str) = (r"BTHLE\DEV_", r"BTHLEDEVICE\{00001812-"); // mice and keyboards

/// The connected devices on this PC that tell Windows their battery level.
pub fn connected() -> Vec<Found> {
    let lists = [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDEVICE")];
    let nodes: Vec<Node> = lists.into_iter().flat_map(device_ids).map(read_node).collect();
    find(&nodes, &motion::connected_mice())
}

/// `mice` are all devices that can move the pointer.
pub fn find(nodes: &[Node], mice: &[DeviceId]) -> Vec<Found> {
    let device = |node: &Node| {
        let kinds = [(Kind::Headset, CLASSIC), (Kind::Keyboard, LOW_ENERGY)];
        let (kind, service, address) = kinds.into_iter().find_map(|(kind, (device, service))| {
            Some((kind, service, node.id.strip_prefix(device)?.get(..12)?))
        })?;
        let is_its_service = |n: &&Node| n.id.starts_with(service) && service_address(&n.id) == Some(address);
        let service = nodes.iter().find(is_its_service)?;
        if node.connected == Some(false) || (kind == Kind::Headset && is_apple(&service.id)) {
            return None; // Windows keeps the last level of a device that is away
        }

        let percent = node.battery.or(service.battery).filter(|percent| *percent <= 100)?;
        let status = DeviceStatus {
            level: Level { percent: Some(percent), charging: false },
            name: node.name.as_deref().and_then(screen_name),
        };
        let id = DeviceId::Bluetooth(u64::from_str_radix(address, 16).ok()?);
        let kind = if kind == Kind::Keyboard && mice.contains(&id) { Kind::Mouse } else { kind };
        Some(Found { id, kind, status })
    };
    nodes.iter().filter_map(device).collect()
}

/// `BTHENUM\{...}_VID&..._PID&...\7&...&0&<address>_C00000000` or `BTHLEDEVICE\{...}_..._<address>\8&...`
fn service_address(id: &str) -> Option<&str> {
    let (service, instance) = id.split_once('\\')?.1.split_once('\\')?;
    let address = match instance.rsplit_once('&')?.1.split_once('_') {
        Some((address, _)) => address,
        None => service.rsplit_once('_')?.1,
    };
    (address.len() == 12).then_some(address)
}

/// AirPods have a line of their own.
fn is_apple(service: &str) -> bool {
    service.contains("_VID&0001004C_") || service.contains("_VID&000205AC_")
}

/// The keyboard screen only has plain letters.
pub fn screen_name(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| matches!(c, ' '..='~')).collect();
    Some(name.trim().to_string()).filter(|name| !name.is_empty())
}

/// The ids of everything present in one of Windows' lists, in capitals.
fn device_ids(list: PCWSTR) -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    let mut buffer = Vec::new();
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut length, list, flags) != CR_SUCCESS {
            return Vec::new(); // Bluetooth is switched off
        }
        buffer.resize(length as usize + 1024, 0); // spare room for a device that connects right now
        if CM_Get_Device_ID_ListW(list, &mut buffer, flags) != CR_SUCCESS {
            return Vec::new();
        }
    }
    let ids = buffer.split(|c| *c == 0).take_while(|id| !id.is_empty());
    ids.map(|id| String::from_utf16_lossy(id).to_ascii_uppercase()).collect()
}

fn read_node(id: String) -> Node {
    let first = |key, kind| property(&id, key, kind).and_then(|bytes| bytes.first().copied());
    Node {
        battery: first(&BATTERY, DEVPROP_TYPE_BYTE),
        connected: first(&CONNECTED, DEVPROP_TYPE_BOOLEAN).map(|value| value != 0),
        name: property(&id, &DEVPKEY_Device_FriendlyName, DEVPROP_TYPE_STRING).map(|bytes| utf16(&bytes)),
        id,
    }
}

/// What Windows knows about a device.
pub fn property(id: &str, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
    let mut node = 0;
    let mut kind = DEVPROPTYPE::default();
    let mut buffer = [0; 512];
    let mut size = buffer.len() as u32;
    unsafe {
        if CM_Locate_DevNodeW(&mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return None;
        }
        let result = CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(buffer.as_mut_ptr()), &mut size, 0);
        (result == CR_SUCCESS && kind == expected).then(|| buffer[..size as usize].to_vec())
    }
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').into()
}
