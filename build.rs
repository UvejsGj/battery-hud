/// Puts the icon and the version details into the programs.
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/battery-hud.ico");
    println!("cargo:rerun-if-changed=assets/battery-hud-low.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/battery-hud.ico") // number 1, which Windows also shows for the file
        .set_icon_with_id("assets/battery-hud-low.ico", "2")
        .set("ProductName", "Battery HUD")
        .set("FileDescription", "Battery HUD")
        .set("CompanyName", "UvejsGj")
        .set("LegalCopyright", "Copyright (c) 2026 UvejsGj, MIT license")
        .compile()
}
