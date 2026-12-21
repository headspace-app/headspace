//! A small local server that answers like a hosting service's API.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use serde_json::json;

pub type Route = (u16, String);
/// A request as received: `METHOD path`, its Authorization (or GitLab's PRIVATE-TOKEN)
/// header and its body.
pub type Seen = Arc<Mutex<Vec<(String, Option<String>, String)>>>;

/// Answers `METHOD path?query` from `routes` (a route may hold several answers, used in turn;
/// the last one repeats). Every request is recorded with its auth header and body.
pub struct Server {
    pub url: String,
    pub seen: Seen,
}

pub fn serve(routes: Vec<(&str, Vec<Route>)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let routes: Arc<Mutex<HashMap<String, Vec<Route>>>> = Arc::new(Mutex::new(
        routes.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
    ));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.is_empty() {
                continue;
            }
            let mut parts = line.split_whitespace();
            let key = format!("{} {}", parts.next().unwrap(), parts.next().unwrap());
            let (mut auth, mut length) = (None, 0usize);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                let h = h.trim_end();
                if h.is_empty() {
                    break;
                }
                let (name, value) = h.split_once(':').unwrap();
                match name.to_ascii_lowercase().as_str() {
                    "authorization" | "private-token" => auth = Some(value.trim().to_owned()),
                    "content-length" => length = value.trim().parse().unwrap(),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            log.lock()
                .unwrap()
                .push((key.clone(), auth, String::from_utf8(body).unwrap()));
            let (status, text) = {
                let mut r = routes.lock().unwrap();
                match r.get_mut(&key) {
                    Some(list) if list.len() > 1 => list.remove(0),
                    Some(list) => list[0].clone(),
                    None => (404, json!({"message": "Not Found"}).to_string()),
                }
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    Server { url, seen }
}

pub fn ok(v: serde_json::Value) -> Vec<Route> {
    vec![(200, v.to_string())]
}
