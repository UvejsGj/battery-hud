use battery_hud::motion::product;

#[test]
fn product_comes_from_the_path_of_logitech_mice_only() {
    let mouse = |id: &str| product(&format!(r"\\?\HID#{id}&MI_00#8&2c3a7d5&0&0000#{{378de44c-56ef-11d1-bc8c-00a0c91405dd}}"));
    assert_eq!(mouse("VID_046D&PID_C54D"), Some(0xC54D));
    assert_eq!(mouse("vid_046d&pid_c547"), Some(0xC547));
    assert_eq!(mouse("VID_1532&PID_00B4"), None);
    assert_eq!(product(r"\\?\Root#RDP_MOU#0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}"), None);
    assert_eq!(product("VID_046D&PID_"), None);
}
