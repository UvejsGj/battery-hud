use battery_hud::model::DeviceId;
use battery_hud::motion::device_id;

const MOUSE: &str = "#8&2c3a7d5&0&0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}";

#[test]
fn usb_mice_are_known_by_maker_and_product() {
    let id = |id: &str| device_id(&format!(r"\\?\HID#{id}&MI_00{MOUSE}"));
    assert_eq!(id("VID_046D&PID_C54D"), Some(DeviceId::Usb { maker: 0x046D, product: 0xC54D }));
    assert_eq!(id("vid_1532&pid_00b4"), Some(DeviceId::Usb { maker: 0x1532, product: 0x00B4 }));
}

#[test]
fn bluetooth_mice_are_known_by_their_address() {
    let path = r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&02046d_PID&b034_REV&0007_f1a2b3c4d5e6&Col01";
    assert_eq!(device_id(&format!("{path}{MOUSE}")), Some(DeviceId::Bluetooth(0xF1A2B3C4D5E6)));
}

#[test]
fn other_mice_have_no_id() {
    assert_eq!(device_id(r"\\?\Root#RDP_MOU#0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}"), None);
    assert_eq!(device_id("VID_046D&PID_"), None);
}
