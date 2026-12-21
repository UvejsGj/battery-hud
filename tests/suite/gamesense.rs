use crate::level;
use battery_hud::display::{self, Page};
use battery_hud::gamesense::{self, GameSense};
use battery_hud::model::{DeviceStatus, Kind};
use battery_hud::picture::draw;
use battery_hud::updater::Display;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, mpsc};

#[test]
fn payloads_match_the_gamesense_format() {
    assert_eq!(
        gamesense::metadata(),
        json!({"game":"OLED_BATTERY","game_display_name":"Battery HUD","developer":"UvejsGj","deinitialize_timer_length_ms":60000})
    );
    assert_eq!(
        gamesense::bind_event(),
        json!({"game":"OLED_BATTERY","event":"PICTURE","min_value":0,"max_value":100,"icon_id":0,"value_optional":true,
            "handlers":[{"device-type":"screened-128x40","mode":"screen","zone":"one",
                "datas":[{"has-text":false,"image-data":vec![0; 640]}]}]})
    );
    let mut picture = [0; 640];
    (picture[0], picture[639]) = (0x80, 1);
    let mut numbers = vec![0; 640];
    (numbers[0], numbers[639]) = (128, 1);
    assert_eq!(
        gamesense::event(&picture, 1),
        json!({"game":"OLED_BATTERY","event":"PICTURE","data":{"value":1,"frame":{"image-data-128x40":numbers}}})
    );
}

#[test]
fn reads_the_address_from_core_props() {
    assert_eq!(
        gamesense::parse_address(r#"{"address":"127.0.0.1:51234","encrypted_address":"x"}"#).unwrap(),
        "127.0.0.1:51234"
    );
    assert!(gamesense::parse_address("{}").is_err());
}

fn page() -> Page {
    let mouse = display::entry(Kind::Mouse, &DeviceStatus { level: level(82), name: None });
    Page { entries: vec![mouse], count: 1, ..Page::default() }
}

/// A small local web server in the place of SteelSeries GG.
struct FakeGg {
    address: String,
    requests: mpsc::Receiver<(String, Value)>,
}

impl FakeGg {
    fn start(status: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let (sender, requests) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut reader = BufReader::new(stream.unwrap());
                let mut head = Vec::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() { break; }
                    head.push(line.trim().to_lowercase());
                }
                assert!(head.contains(&"content-type: application/json".to_string()));
                let length = head.iter().find_map(|h| h.strip_prefix("content-length: ")).unwrap().parse().unwrap();
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let path = head[0].split(' ').nth(1).unwrap().to_string();
                if sender.send((path, serde_json::from_slice(&body).unwrap())).is_err() { return; }
                write!(reader.get_mut(), "HTTP/1.1 {status}\r\nContent-Length: 2\r\n\r\n{{}}").unwrap();
            }
        });
        Self { address, requests }
    }

    fn paths(&self) -> Vec<String> {
        self.requests.try_iter().map(|r| r.0).collect()
    }
}

/// A client whose address can be changed, as GG does when it restarts.
fn client(address: &str) -> (Arc<Mutex<String>>, impl Display + use<>) {
    let address = Arc::new(Mutex::new(address.to_string()));
    let current = address.clone();
    (address, GameSense::new(move || Ok(current.lock().unwrap().clone())))
}

const REGISTRATION: [&str; 3] = ["/game_metadata", "/bind_game_event", "/game_event"];

#[test]
fn registers_once_then_sends_only_events_with_alternating_values() {
    let gg = FakeGg::start("200 OK");
    let (_, mut client) = client(&gg.address);
    for _ in 0..3 {
        assert!(client.show(&page()));
    }

    let requests: Vec<_> = gg.requests.try_iter().collect();
    let paths: Vec<_> = requests.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(paths, [&REGISTRATION[..], &["/game_event", "/game_event"]].concat());
    let values: Vec<_> = requests[2..].iter().map(|r| r.1["data"]["value"].as_i64().unwrap()).collect();
    assert_eq!(values, [1, 2, 1]);
    assert_eq!(requests[2].1["data"]["frame"]["image-data-128x40"], json!(draw(&page()).as_slice()));
}

#[test]
fn finds_gg_again_after_it_restarts_on_another_port() {
    let gg = FakeGg::start("200 OK");
    let (address, mut client) = client(&gg.address);
    assert!(client.show(&page()));

    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let broken = FakeGg::start("500 Internal Server Error");
    *address.lock().unwrap() = closed;
    drop(gg); // the old server stops answering
    while client.show(&page()) {}
    assert!(!client.show(&page()));

    *address.lock().unwrap() = broken.address.clone();
    assert!(!client.show(&page()));

    let restarted = FakeGg::start("200 OK");
    *address.lock().unwrap() = restarted.address.clone();
    assert!(client.show(&page()));
    assert_eq!(restarted.paths(), REGISTRATION);
}

#[test]
fn missing_gg_installation_is_not_fatal() {
    let mut client = GameSense::new(|| Err(std::io::ErrorKind::NotFound.into()));
    assert!(!client.show(&page()));
}
