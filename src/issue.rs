//! What someone can send to GitHub when a device or the keyboard screen is missing. The panel shows it first, and it
//! goes into a form in the browser, where the user decides whether to send it.

use crate::hid::Product;
use crate::model::Level;
use crate::updater::Report;
use crate::{logitech, razer, sony, steelseries};
use std::ffi::c_void;
use std::fmt::Write;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

pub const ISSUES: &str = "https://github.com/UvejsGj/battery-hud/issues";
/// Windows and browsers do not take much longer addresses.
pub const LONGEST: usize = 2000;
const LONGEST_NAME: usize = 40;

/// The lines for GitHub. They have no names of batteries, because people name Bluetooth devices after themselves, and
/// nothing else that belongs to a person or to one single device.
pub fn facts(report: &Report, windows_build: &str, products: &[Product]) -> Vec<String> {
    let batteries = report.all.iter().filter(|entry| entry.name.is_some());
    let batteries: Vec<String> =
        batteries.map(|entry| format!("{} {}", entry.kind.label().to_lowercase(), text(entry.level))).collect();
    let mut facts = vec![
        format!("Battery HUD {}, Windows build {windows_build}", env!("CARGO_PKG_VERSION")),
        format!("Keyboard screen: {}", if report.reached { "found" } else { "not found" }),
        format!("Batteries: {}", if batteries.is_empty() { "none".into() } else { batteries.join(", ") }),
    ];
    if products.is_empty() {
        facts.push("No USB devices".into());
    }

    let known = [logitech::MAKER, steelseries::MAKER, razer::MAKER, sony::MAKER];
    let mut products: Vec<&Product> = products.iter().collect();
    products.sort_by_key(|product| !known.contains(&product.maker));
    for product in products {
        facts.push(describe(product));
        facts.push("and more".into());
        if address(&facts).len() > LONGEST {
            facts.remove(facts.len() - 2);
            break;
        }
        facts.pop();
    }
    facts
}

fn text(level: Level) -> String {
    let percent = level.percent.map_or("--".into(), |percent| format!("{percent}%"));
    if level.charging { percent + " charging" } else { percent }
}

fn describe(product: &Product) -> String {
    let mut text = format!("{:04x}:{:04x}", product.maker, product.product);
    if product.bluetooth {
        text += " over Bluetooth";
    } else if let Some(name) = &product.name {
        let plain: String = name.chars().filter(|c| matches!(c, ' '..='~') && *c != '`').collect();
        let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        text.extend([" ", &plain[..plain.len().min(LONGEST_NAME)]]);
    }
    if !product.channels.is_empty() {
        text += &format!(" ({})", product.channels.join(", "));
    }
    text
}

/// The form for a new issue with these lines in it.
pub fn address(facts: &[String]) -> String {
    let body = format!("What is missing, and how is it connected?\n\n\n\n```\n{}\n```\n", facts.join("\n"));
    format!("{ISSUES}/new?title={}&body={}", encode("Something is missing"), encode(&body))
}

fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b' ' => encoded.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => encoded.push(byte.into()),
            _ => _ = write!(encoded, "%{byte:02X}"),
        }
    }
    encoded
}

/// Opens an address in the browser, or a file in the program for it. Returns false when that did not work.
pub fn open(address: &str) -> bool {
    let nothing = PCWSTR::null();
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(address), nothing, nothing, SW_SHOWNORMAL) };
    result.0 as usize > 32 // as Windows defines it
}

/// Tells one version of Windows from another.
pub fn windows_build() -> String {
    let key = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let (mut build, mut size) = ([0u16; 16], 32);
    let value = Some(build.as_mut_ptr() as *mut c_void);
    let name = w!("CurrentBuildNumber");
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, value, Some(&mut size)) };
    String::from_utf16_lossy(&build).trim_end_matches('\0').into()
}
