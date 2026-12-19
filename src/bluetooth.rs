//! The battery of Bluetooth headsets, as far as Windows knows it.

use crate::model::{DeviceStatus, Level};
use crate::others::known;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, HSTRING, w};

/// Windows has no names for these two. The battery is a percentage, kept with the hands-free service.
const BATTERY: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const CONNECTED: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

/// The connected headsets that tell Windows their battery level.
pub fn headsets() -> Vec<DeviceStatus> {
    let ids = device_ids();
    let headset = |id: &String| {
        let address = headset_address(id)?;
        let device = ids.iter().find(|id| id.starts_with(&format!(r"BTHENUM\DEV_{address}")))?;
        if property(device, &CONNECTED, DEVPROP_TYPE_BOOLEAN)? == [0] {
            return None; // Windows keeps the last level of a headset that is switched off
        }
        let percent = property(id, &BATTERY, DEVPROP_TYPE_BYTE)?.first().copied().filter(|p| *p <= 100);
        let name = property(device, &DEVPKEY_Device_FriendlyName, DEVPROP_TYPE_STRING)
            .and_then(|bytes| screen_name(&utf16(&bytes)));
        known(DeviceStatus { level: Level { percent, charging: false }, name }, "HEADSET")
    };
    ids.iter().filter_map(headset).collect()
}

/// The Bluetooth address in the id of a hands-free service (111E). None for anything else, and for Apple,
/// whose AirPods have a line of their own.
pub fn headset_address(id: &str) -> Option<&str> {
    let service = id.strip_prefix(r"BTHENUM\{0000111E-")?;
    if service.contains("_VID&0001004C_") || service.contains("_VID&000205AC_") {
        return None;
    }
    let (_, end) = service.rsplit_once('&')?;
    let (address, _) = end.split_once('_')?;
    (address.len() == 12).then_some(address)
}

/// The keyboard screen only has plain letters.
pub fn screen_name(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| matches!(c, ' '..='~')).collect();
    Some(name.trim().to_string()).filter(|name| !name.is_empty())
}

/// The ids of everything Bluetooth that is present.
fn device_ids() -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    let mut buffer = Vec::new();
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut length, w!("BTHENUM"), flags) != CR_SUCCESS {
            return Vec::new(); // Bluetooth is switched off
        }
        buffer.resize(length as usize + 1024, 0);
        if CM_Get_Device_ID_ListW(w!("BTHENUM"), &mut buffer, flags) != CR_SUCCESS {
            return Vec::new();
        }
    }
    buffer.split(|c| *c == 0).take_while(|id| !id.is_empty()).map(String::from_utf16_lossy).collect()
}

fn property(id: &str, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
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
    String::from_utf16_lossy(&units)
}
