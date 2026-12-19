/// Puts the icon and the version details into the programs.
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/battery-hud.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/battery-hud.ico")
        .set("ProductName", "Battery HUD")
        .set("FileDescription", "Battery HUD")
        .set("CompanyName", "UvejsGj")
        .set("LegalCopyright", "Copyright (c) 2026 UvejsGj, MIT license")
        .compile()
}
