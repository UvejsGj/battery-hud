use crate::{charging, level};
use battery_hud::display::Entry;
use battery_hud::hid::{self, Product};
use battery_hud::issue::{LONGEST, address, facts, windows_build};
use battery_hud::model::{Kind, Level};
use battery_hud::updater::Report;

fn entry(kind: Kind, name: &str, level: Level) -> Entry {
    Entry { kind, name: Some(name.into()), level, parts: None }
}

fn product(maker: u16, product: u16, name: &str, channels: &[&str]) -> Product {
    let channels = channels.iter().map(|channel| channel.to_string()).collect();
    Product { maker, product, bluetooth: false, name: Some(name.into()), channels }
}

/// What GitHub gets for this parameter.
fn parameter(address: &str, name: &str) -> String {
    let (_, parameters) = address.split_once('?').unwrap();
    let value = parameters.split('&').find_map(|parameter| parameter.strip_prefix(&format!("{name}="))).unwrap();
    let mut bytes = Vec::new();
    let mut rest = value.bytes();
    while let Some(byte) = rest.next() {
        let mut digit = || (rest.next().unwrap() as char).to_digit(16).unwrap() as u8;
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => digit() << 4 | digit(),
            byte => byte,
        });
    }
    String::from_utf8(bytes).unwrap()
}

#[test]
fn tells_what_the_app_found() {
    let all = vec![entry(Kind::Mouse, "G502", charging(82)), entry(Kind::Headset, "HEADSET", level(45))];
    let report = Report { all, reached: true, ..Report::default() };
    let products = [
        product(0x046D, 0xC547, "USB Receiver", &["2 ff00 7/7/0", "2 ff00 20/20/0"]),
        product(0x1038, 0x1628, "Apex Pro TKL", &[]),
    ];
    assert_eq!(facts(&report, "26300", &products), [
        concat!("Battery HUD ", env!("CARGO_PKG_VERSION"), ", Windows build 26300"),
        "Keyboard screen: found",
        "Batteries: mouse 82% charging, headset 45%",
        "046d:c547 USB Receiver (2 ff00 7/7/0, 2 ff00 20/20/0)",
        "1038:1628 Apex Pro TKL",
    ]);
}

#[test]
fn says_when_nothing_was_found() {
    let never_found = Entry { name: None, ..entry(Kind::Mouse, "", Level::UNKNOWN) };
    let report = Report { all: vec![never_found], ..Report::default() };
    assert_eq!(facts(&report, "19045", &[])[1..], ["Keyboard screen: not found", "Batteries: none", "No USB devices"]);
}

/// Bluetooth devices often have the name of a person.
#[test]
fn names_of_people_stay_on_the_pc() {
    let headset = entry(Kind::Headset, "Anna's headset", level(45));
    let all = vec![headset, entry(Kind::Mouse, "Anna's mouse", Level::UNKNOWN)];
    let keyboard = Product { bluetooth: true, ..product(0x046D, 0xB034, "Anna's keyboard", &[]) };
    let facts = facts(&Report { all, ..Report::default() }, "26300", &[keyboard]);
    assert_eq!(facts[2..], ["Batteries: headset 45%, mouse --", "046d:b034 over Bluetooth"]);
    assert!(!address(&facts).contains("Anna"));
}

#[test]
fn github_gets_the_same_text() {
    let lines = ["Batteries: mouse 82%".to_string(), "1234:0001 A&B #1+2 = 100% Größe?".to_string()];
    let address = address(&lines);
    assert!(address.starts_with("https://github.com/UvejsGj/battery-hud/issues/new?title="), "{address}");
    assert!(address.is_ascii() && !address.contains([' ', '"', '#', '<', '>']), "{address}");
    assert_eq!(parameter(&address, "title"), "Something is missing");
    let body = parameter(&address, "body");
    assert!(body.starts_with("What is missing, and how is it connected?\n\n"), "{body}");
    assert!(body.ends_with(&format!("```\n{}\n{}\n```\n", lines[0], lines[1])), "{body}");
}

/// Windows and browsers cut off long addresses. What the user sees is what goes into it.
#[test]
fn a_long_list_ends_early_but_known_makers_come_first() {
    let mut products: Vec<Product> =
        (0..100).map(|n| product(0x1B1C, n, "A keyboard & mouse with a long name", &["1 ffc0 64/64/0"])).collect();
    products.push(product(0x1038, 0x1866, "Aerox 9 Wireless", &["3 ffc0 64/64/0"]));
    products.push(product(0x054C, 0x0CE6, "Wireless Controller", &["3 1 64/48/64"]));
    let facts = facts(&Report::default(), "26300", &products);
    assert_eq!(facts[3], "1038:1866 Aerox 9 Wireless (3 ffc0 64/64/0)");
    assert_eq!(facts[4], "054c:0ce6 Wireless Controller (3 1 64/48/64)");
    assert!(facts.len() > 8, "{facts:?}");
    assert_eq!(facts.last().unwrap(), "and more");
    let length = address(&facts).len();
    assert!(length <= LONGEST && length > LONGEST - 200, "{length}");
}

#[test]
fn names_of_devices_cannot_break_the_text() {
    let name = "``` Evil\r\n# name\u{202e} ".repeat(9);
    let facts = facts(&Report::default(), "26300", &[product(1, 2, &name, &[])]);
    assert_eq!(facts[3], "0001:0002 Evil# name Evil# name Evil# name Evil# n");
}

/// On this PC, whatever is plugged in.
#[test]
fn every_model_is_listed_once() {
    let products = hid::products();
    let model = |product: &Product| (product.maker, product.product, product.bluetooth);
    for (index, product) in products.iter().enumerate() {
        assert_eq!(products.iter().position(|other| model(other) == model(product)), Some(index), "{product:?}");
        assert!(!product.bluetooth || product.name.is_none(), "{product:?}");
        assert_ne!(product.maker, 0, "a part of the PC itself: {product:?}");
    }
}

#[test]
fn windows_has_a_build_number() {
    let build = windows_build();
    assert!(build.parse::<u32>().is_ok_and(|build| build >= 10240), "{build}");
}
