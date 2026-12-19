use crate::level;
use battery_hud::mice::{Listed, Mice, Moved, Source};
use battery_hud::model::{DeviceId, DeviceStatus, Found, Kind, Level};
use battery_hud::updater::Mouse;
use std::sync::{Arc, Mutex};

const RAZER: u16 = 0x1532;
const VIPER: DeviceId = DeviceId::Usb { maker: RAZER, product: 0xA6 };
const COBRA: DeviceId = DeviceId::Usb { maker: RAZER, product: 0xB0 };
const AEROX: DeviceId = DeviceId::Usb { maker: 0x1038, product: 0x1838 };
const WIRED: DeviceId = DeviceId::Usb { maker: 0x046D, product: 0xC07D };

/// The devices of one maker that are awake, and how often they were asked.
#[derive(Clone, Default)]
struct Maker(Arc<Mutex<(Vec<Found>, usize)>>);

impl Maker {
    fn with(devices: &[(DeviceId, &str, u8)]) -> Self {
        let maker = Self::default();
        maker.set(devices);
        maker
    }

    fn set(&self, devices: &[(DeviceId, &str, u8)]) {
        let found = |&(id, name, percent): &(DeviceId, &str, u8)| Found { id, kind: Kind::Mouse, status: status(name, percent) };
        self.0.lock().unwrap().0 = devices.iter().map(found).collect();
    }

    fn asked(&self) -> usize { std::mem::take(&mut self.0.lock().unwrap().1) }

    fn source(&self, maker: u16) -> Listed {
        let shared = self.0.clone();
        let mine = move |id| matches!(id, DeviceId::Usb { maker: m, .. } if m == maker);
        Listed::new(mine, move || {
            let mut shared = shared.lock().unwrap();
            shared.1 += 1;
            shared.0.clone()
        })
    }
}

fn status(name: &str, percent: u8) -> DeviceStatus {
    DeviceStatus { level: level(percent), name: Some(name.into()) }
}

fn two_makers() -> (Maker, Maker, Mice) {
    let razer = Maker::with(&[(VIPER, "VIPER", 70), (COBRA, "COBRA", 30)]);
    let steelseries = Maker::with(&[(AEROX, "AEROX 3", 50)]);
    let mice = Mice::new(vec![Box::new(razer.source(RAZER)), Box::new(steelseries.source(0x1038))]);
    (razer, steelseries, mice)
}

#[test]
fn the_mouse_in_use_is_shown_whoever_made_it() {
    let (_, _, mut mice) = two_makers();
    assert_eq!(mice.read(), status("VIPER", 70));
    assert!(mice.moved(AEROX));
    assert_eq!(mice.read(), status("AEROX 3", 50));
    assert!(mice.moved(COBRA));
    assert_eq!(mice.read(), status("COBRA", 30));
    assert!(mice.moved(AEROX), "its maker did not change, but the screen does");
    assert_eq!(mice.read(), status("AEROX 3", 50));
}

#[test]
fn using_the_shown_mouse_asks_nothing() {
    let (razer, steelseries, mut mice) = two_makers();
    mice.moved(AEROX);
    mice.read();
    razer.asked();
    steelseries.asked();
    assert!(!mice.moved(AEROX));
    assert_eq!((razer.asked(), steelseries.asked()), (0, 0));
}

/// Such as a cheap wired mouse. It must not be asked again every time it moves.
#[test]
fn mouse_without_battery_keeps_the_shown_one_and_is_asked_once_per_read() {
    let (razer, _, mut mice) = two_makers();
    mice.read();
    razer.set(&[(VIPER, "VIPER", 70)]);
    razer.asked();
    assert!(!mice.moved(COBRA) && !mice.moved(COBRA) && !mice.moved(WIRED));
    assert_eq!(razer.asked(), 1);
    assert_eq!(mice.read(), status("VIPER", 70));
    razer.set(&[(COBRA, "COBRA", 30)]); // it was only slow to wake up
    assert!(mice.moved(COBRA));
}

#[test]
fn when_the_shown_mouse_is_switched_off_another_one_is_shown() {
    let (razer, steelseries, mut mice) = two_makers();
    mice.moved(AEROX);
    mice.read();
    steelseries.set(&[]);
    assert_eq!(mice.read(), status("VIPER", 70));
    razer.set(&[]);
    assert_eq!(mice.read(), DeviceStatus { level: Level::UNKNOWN, name: Some("VIPER".into()) });
    razer.set(&[(VIPER, "VIPER", 69)]);
    assert!(mice.moved(VIPER), "it woke up");
    assert_eq!(mice.read(), status("VIPER", 69));
}

#[test]
fn a_source_leaves_the_mice_of_other_makers_alone() {
    let razer = Maker::with(&[(VIPER, "VIPER", 70)]);
    let mut source = razer.source(RAZER);
    assert_eq!(source.moved(AEROX), Moved::Unknown);
    assert_eq!(razer.asked(), 0);
    assert_eq!(source.moved(VIPER), Moved::Changed);
    source.read();
    assert_eq!(source.moved(VIPER), Moved::Same);
}
