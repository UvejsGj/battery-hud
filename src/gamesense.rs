//! Shows the picture through the local web API of SteelSeries GG.

use crate::display::Page;
use crate::picture::{self, Picture};
use crate::updater::Display;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const GAME: &str = "OLED_BATTERY";
/// Older versions sent text with the event BATTERY, and GG remembers what belongs to an event.
const EVENT: &str = "PICTURE";

pub fn metadata() -> Value {
    json!({
        "game": GAME,
        "game_display_name": "Battery HUD",
        "developer": "UvejsGj",
        "deinitialize_timer_length_ms": 60000,
    })
}

pub fn bind_event() -> Value {
    let blank = vec![0; size_of::<Picture>()]; // until the first event
    json!({
        "game": GAME,
        "event": EVENT,
        "min_value": 0,
        "max_value": 100,
        "icon_id": 0,
        "value_optional": true,
        "handlers": [{
            "device-type": "screened-128x40",
            "mode": "screen",
            "zone": "one",
            "datas": [{ "has-text": false, "image-data": blank }],
        }],
    })
}

pub fn event(picture: &Picture, value: u8) -> Value {
    json!({
        "game": GAME,
        "event": EVENT,
        "data": { "value": value, "frame": { "image-data-128x40": picture.as_slice() } },
    })
}

/// Where GG writes the address of its API.
pub fn core_props_path() -> PathBuf {
    let data = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    PathBuf::from(data).join(r"SteelSeries\SteelSeries Engine 3\coreProps.json")
}

pub fn parse_address(core_props: &str) -> io::Result<String> {
    let json: Value = serde_json::from_str(core_props)?;
    json["address"].as_str().map(String::from).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// GG picks a new port each time it starts, so after any failure the address is looked up again and the
/// app registers again.
pub struct GameSense<R> {
    resolve: R,
    address: Option<String>,
    value: u8,
}

impl<R: FnMut() -> io::Result<String>> GameSense<R> {
    pub fn new(resolve: R) -> Self {
        Self { resolve, address: None, value: 2 }
    }

    fn push(&mut self, picture: &Picture) -> io::Result<()> {
        let address = match self.address.take() {
            Some(address) => address,
            None => {
                let address = (self.resolve)()?;
                post(&address, "/game_metadata", &metadata())?;
                post(&address, "/bind_game_event", &bind_event())?;
                address
            }
        };
        post(&address, "/game_event", &event(picture, self.value))?;
        self.address = Some(address); // only kept when all went well
        Ok(())
    }
}

impl<R: FnMut() -> io::Result<String>> Display for GameSense<R> {
    fn show(&mut self, page: &Page) -> bool {
        // GG can skip an event whose value is unchanged, so the value alternates.
        self.value = if self.value == 1 { 2 } else { 1 };
        self.push(&picture::draw(page)).is_ok()
    }
}

/// A minimal HTTP request, which is all that a server on this PC needs.
fn post(address: &str, path: &str, payload: &Value) -> io::Result<()> {
    let target: SocketAddr = address.parse().map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(1))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    let body = payload.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes())?;

    let mut reader = BufReader::new(stream.take(64 * 1024));
    let mut status = String::new();
    reader.read_line(&mut status)?;
    match status.split(' ').nth(1) {
        Some(code) if code.starts_with('2') => Ok(()),
        _ => Err(io::Error::other(status)),
    }
}
