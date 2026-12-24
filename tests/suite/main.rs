mod airpods;
mod away;
mod battery_life;
mod bluetooth;
mod display;
mod flyout;
mod full_battery;
mod gamesense;
mod glide;
mod hidpp;
mod history;
mod issue;
mod keyboard;
mod log;
mod logitech;
mod low_battery;
mod menu;
mod mice;
mod motion;
mod others;
mod paint;
mod panel;
mod picture;
mod razer;
mod self_update;
mod settings;
mod sony;
mod startup;
mod steelseries;
mod tray_icon;
mod updater;
mod web;

use battery_hud::model::Level;

fn level(percent: u8) -> Level {
    Level { percent: Some(percent), charging: false }
}

fn charging(percent: u8) -> Level {
    Level { percent: Some(percent), charging: true }
}

/// Parses "11 01 05" into bytes.
fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}
