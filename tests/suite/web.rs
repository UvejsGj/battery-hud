use battery_hud::web::get;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const SOON: Duration = Duration::from_secs(5);

/// A server that gives one answer. Returns its address and the request it will get.
fn server(answer: Vec<u8>) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (sender, request) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = [0; 4096];
        let length = stream.read(&mut buffer).unwrap();
        let _ = sender.send(String::from_utf8_lossy(&buffer[..length]).into_owned());
        let _ = stream.write_all(&answer);
    });
    (address, request)
}

fn answer(status: &str, body: &[u8]) -> Vec<u8> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    [head.as_bytes(), body].concat()
}

#[test]
fn downloads_everything() {
    let body: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
    let (address, request) = server(answer("200 OK", &body));
    assert!(get(&(address + "/some/file.zip?a=b")).unwrap() == body);
    assert!(request.recv_timeout(SOON).unwrap().starts_with("GET /some/file.zip?a=b HTTP/1.1\r\n"));
}

/// GitHub refuses requests without a name. It should be the name of the app and nothing else about this PC.
#[test]
fn only_the_name_of_the_app_is_sent() {
    let (address, request) = server(answer("200 OK", b""));
    get(&address).unwrap();
    let request = request.recv_timeout(SOON).unwrap();
    let mut names: Vec<&str> = request.lines().skip(1).filter_map(|line| Some(line.split_once(": ")?.0)).collect();
    names.sort();
    assert_eq!(names, ["Connection", "Host", "User-Agent"]);
    assert!(request.contains("User-Agent: battery-hud\r\n"));
}

#[test]
fn an_error_page_is_not_a_download() {
    let (address, _request) = server(answer("404 Not Found", b"nothing here"));
    assert!(get(&address).unwrap_err().to_string().contains("404"));
}

#[test]
fn a_download_that_stops_halfway_is_an_error() {
    let mut half = answer("200 OK", &[7; 1000]);
    half.truncate(half.len() - 500);
    let (address, _request) = server(half);
    assert!(get(&address).is_err());
}

#[test]
fn no_connection_is_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let taken = client.local_addr().unwrap(); // nobody listens there, and nobody else can start to
    let error = get(&format!("http://{taken}")).unwrap_err().to_string();
    assert!(error.ends_with("could not be downloaded (error 12029)."), "{error}"); // Windows has no text for it
    assert!(get("not an address").is_err());
}
