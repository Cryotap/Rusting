//! Tells Rusting users what other Rusting users are wearing.
//!
//! Ownership of a name is proven the same way a game server does it: the client
//! "joins" a random server id with Mojang, and we ask Mojang whether it did.
//! No access token ever reaches this process.
//!
//! Speaks plain HTTP on localhost. Put a TLS reverse proxy in front of it.

mod shop;

use rusting_core::cosmetics::FREE;
use rusting_core::json::Json;
use shop::Shop;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CHALLENGE_TTL: Duration = Duration::from_secs(30);
const ENTRY_TTL: Duration = Duration::from_secs(3600);
const MAX_ENTRIES: usize = 100_000;
const MAX_CONNECTIONS: usize = 128;
const MAX_WEBHOOK: usize = 64 * 1024;

#[derive(Default)]
struct Store {
    challenges: HashMap<String, (String, Instant)>,
    worn: HashMap<String, (u16, Instant)>,
    shop: Shop,
}

fn valid_name(s: &str) -> bool {
    (1..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn valid_uuid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn random_hex() -> std::io::Result<String> {
    let mut bytes = [0u8; 20];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn ask_mojang(name: &str, server_id: &str) -> Option<String> {
    // both values are validated hex or [A-Za-z0-9_] before they get here
    let url = format!(
        "https://sessionserver.mojang.com/session/minecraft/hasJoined?username={name}&serverId={server_id}"
    );
    let out = Command::new("curl")
        .args(["--silent", "--fail", "--proto", "=https", "--max-time", "8", "--", &url])
        .output()
        .ok()?;
    let body = Json::parse(std::str::from_utf8(&out.stdout).ok()?)?;
    let id = body.get("id")?.str()?;
    valid_uuid(id).then(|| id.to_ascii_lowercase())
}

fn route(method: &str, target: &str, store: &Mutex<Store>, verify: fn(&str, &str) -> Option<String>) -> (u16, String) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let q: HashMap<&str, &str> = query.split('&').filter_map(|kv| kv.split_once('=')).collect();
    let lock = || store.lock().unwrap_or_else(|e| e.into_inner());
    match (method, path) {
        ("GET", "/challenge") => {
            let Some(name) = q.get("name").filter(|n| valid_name(n)) else {
                return (400, "bad name".into());
            };
            let Ok(id) = random_hex() else {
                return (500, "no randomness".into());
            };
            let mut s = lock();
            s.challenges.retain(|_, (_, t)| t.elapsed() < CHALLENGE_TTL);
            if s.challenges.len() >= MAX_ENTRIES {
                return (503, "busy".into());
            }
            s.challenges.insert(id.clone(), (name.to_string(), Instant::now()));
            (200, id)
        }
        ("POST", "/publish") => {
            let mask = q.get("mask").and_then(|m| m.parse::<u16>().ok());
            let id = q.get("id").copied().unwrap_or("");
            // one use per challenge, and never hold the lock while asking Mojang
            let pending = lock().challenges.remove(id);
            let (Some(mask), Some((name, at))) = (mask, pending) else {
                return (400, "bad request".into());
            };
            if at.elapsed() >= CHALLENGE_TTL {
                return (403, "expired".into());
            }
            let Some(uuid) = verify(&name, id) else {
                return (403, "not verified".into());
            };
            let mut s = lock();
            s.worn.retain(|_, (_, t)| t.elapsed() < ENTRY_TTL);
            if s.worn.len() >= MAX_ENTRIES {
                return (503, "full".into());
            }
            s.worn.insert(uuid, (mask & 0x7fff, Instant::now()));
            (200, "ok".into())
        }
        ("GET", "/lookup") => {
            let s = lock();
            let found: String = q
                .get("ids")
                .copied()
                .unwrap_or("")
                .split(',')
                .take(64)
                .filter_map(|id| {
                    let (mask, at) = s.worn.get(id)?;
                    // checked on every read, so a refund takes effect at once
                    let mask = mask & (FREE | s.shop.owned_mask(id));
                    (at.elapsed() < ENTRY_TTL).then(|| format!("{id}:{mask}\n"))
                })
                .collect();
            (200, found)
        }
        ("GET", "/shop") => (200, lock().shop.listing()),
        ("GET", "/owned") => {
            let Some(id) = q.get("id").filter(|i| valid_uuid(i)) else {
                return (400, "bad id".into());
            };
            (200, lock().shop.owned_mask(&id.to_ascii_lowercase()).to_string())
        }
        _ => (404, "not found".into()),
    }
}

fn serve(mut stream: TcpStream, store: &Mutex<Store>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let started = Instant::now();
    let mut head = Vec::new();
    let mut chunk = [0u8; 512];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk)?;
        if n == 0 || head.len() + n > 8192 || started.elapsed() > Duration::from_secs(10) {
            return Ok(());
        }
        head.extend_from_slice(&chunk[..n]);
    }
    let end = head.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0) + 4;
    let mut rest = head.split_off(end);
    let text = String::from_utf8_lossy(&head);
    let mut words = text.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (status, body) = if method == "POST" && target == "/stripe" {
        let header = |name: &str| {
            text.lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim())
        };
        let length = header("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        if length > MAX_WEBHOOK {
            (413, "too large".into())
        } else {
            while rest.len() < length {
                let n = stream.read(&mut chunk)?;
                if n == 0 || started.elapsed() > Duration::from_secs(10) {
                    return Ok(());
                }
                rest.extend_from_slice(&chunk[..n]);
            }
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let signature = header("stripe-signature").unwrap_or("");
            let status = match std::str::from_utf8(&rest[..length]) {
                Ok(json) => store.lock().unwrap_or_else(|e| e.into_inner()).shop.webhook(signature, json, now),
                Err(_) => 400,
            };
            (status, String::new())
        }
    } else {
        route(method, target, store, ask_mojang)
    };
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn main() -> std::io::Result<()> {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8787".into());
    let listener = TcpListener::bind(&addr)?;
    println!("listening on {addr}");
    // shop.txt and owned.log live next to wherever the server is started
    let listing = std::fs::read_to_string("shop.txt").unwrap_or_default();
    let secret = std::env::var("RUSTING_STRIPE_SECRET").unwrap_or_default();
    if listing.is_empty() || secret.is_empty() {
        println!("shop is closed: it needs RUSTING_STRIPE_SECRET and a shop.txt like:\n{}", shop::example());
    }
    let shop = Shop::new(&listing, secret.trim(), Some("owned.log".into()));
    let store = Arc::new(Mutex::new(Store { shop, ..Store::default() }));
    let live = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming().flatten() {
        if live.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            continue;
        }
        live.fetch_add(1, Ordering::Relaxed);
        let (store, live) = (store.clone(), live.clone());
        std::thread::spawn(move || {
            let _ = serve(stream, &store);
            live.fetch_sub(1, Ordering::Relaxed);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yes(_: &str, _: &str) -> Option<String> {
        Some("0".repeat(32))
    }

    // needs /dev/urandom
    #[cfg(unix)]
    #[test]
    fn publish_needs_a_fresh_challenge() {
        let store = Mutex::new(Store::default());
        let (_, id) = route("GET", "/challenge?name=Steve", &store, yes);
        let publish = format!("/publish?id={id}&mask=5");
        assert_eq!(route("POST", &publish, &store, yes).0, 200);
        assert_eq!(route("POST", &publish, &store, yes).0, 400);
        let uuid = "0".repeat(32);
        let (_, found) = route("GET", &format!("/lookup?ids={uuid}"), &store, yes);
        assert_eq!(found, format!("{uuid}:5\n"));
    }

    #[test]
    fn rejects_injection_in_names() {
        let store = Mutex::new(Store::default());
        assert_eq!(route("GET", "/challenge?name=a%26b", &store, yes).0, 400);
    }
}
