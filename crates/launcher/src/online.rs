//! How many people are playing right now. There is no server to ask: each
//! running game marks one of 64 shared boxes on the public DHT (see Beacon.java)
//! and the fresh marks are counted here. It is an estimate, and since anyone can
//! write to a box it is only ever something to show, never to rely on.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TARGETS: &[u8; 64 * 20] = include_bytes!("online.keys");
const ENTRY: [&str; 3] = ["router.bittorrent.com:6881", "dht.transmissionbt.com:6881", "dht.libtorrent.org:25401"];
/// Games mark every five minutes; this allows one to go missing.
const FRESH: u64 = 12 * 60;

/// The number to show, or `None` if the network could not be reached.
pub fn count() -> Option<String> {
    let entry: Vec<SocketAddr> = ENTRY
        .iter()
        .filter_map(|name| name.to_socket_addrs().ok()?.find(SocketAddr::is_ipv4))
        .collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    count_from(&entry, now)
}

fn count_from(entry: &[SocketAddr], now: u64) -> Option<String> {
    let next = AtomicUsize::new(0);
    let (answered, marked) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return };
                while let Some(target) = TARGETS.chunks_exact(20).nth(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(fresh) = look(&socket, entry, target, now) {
                        answered.fetch_add(1, Ordering::Relaxed);
                        marked.fetch_add(usize::from(fresh), Ordering::Relaxed);
                    }
                }
            });
        }
    });
    estimate(answered.into_inner(), marked.into_inner())
}

/// Players share boxes, so there are somewhat more of them than marked boxes.
fn estimate(boxes: usize, marked: usize) -> Option<String> {
    if boxes < 48 {
        return None;
    }
    if marked >= boxes {
        return Some("250+ playing now".into());
    }
    let players = -64.0 * (1.0 - marked as f64 / boxes as f64).ln();
    Some(match players.round() as u32 {
        0 => "0 playing now".into(),
        1 => "1 playing now".into(),
        n if n < 10 => format!("{n} playing now"),
        n => format!("about {n} playing now"),
    })
}

/// Walks towards one box. `None` if nobody answered, else whether it holds a
/// fresh mark.
fn look(socket: &UdpSocket, entry: &[SocketAddr], target: &[u8], now: u64) -> Option<bool> {
    let distance = |id: &[u8]| -> Vec<u8> { id.iter().zip(target).map(|(a, b)| a ^ b).collect() };
    // our own id only has to look like one
    let own: Vec<u8> = target.iter().rev().copied().collect();
    let mut ahead: BTreeMap<Vec<u8>, SocketAddr> = BTreeMap::new();
    let mut near: Vec<Vec<u8>> = Vec::new();
    let mut asked = HashSet::new();
    let mut next = entry.to_vec();
    let mut heard = false;
    for round in 0u16..12 {
        let mut waiting = HashMap::new();
        for (i, address) in next.iter().enumerate() {
            if asked.insert(*address) {
                let id = (round << 8 | i as u16).to_be_bytes();
                if socket.send_to(&query(&own, target, id), address).is_ok() {
                    waiting.insert(id, *address);
                }
            }
        }
        if waiting.is_empty() {
            break;
        }
        let until = Instant::now() + Duration::from_millis(900);
        let mut buffer = [0u8; 2048];
        while !waiting.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
                break;
            }
            let Ok((length, from)) = socket.recv_from(&mut buffer) else { break };
            let Some(message) = decode(&buffer[..length]) else { continue };
            let Some(id) = message.get(b"t").and_then(Value::bytes) else { continue };
            // only from whom we asked
            let Ok(id) = <[u8; 2]>::try_from(id) else { continue };
            if waiting.get(&id) != Some(&from) {
                continue;
            }
            waiting.remove(&id);
            let Some(fields) = message.get(b"r") else { continue };
            heard = true;
            let stamp = fields.get(b"v").and_then(Value::bytes).and_then(|v| <[u8; 8]>::try_from(v).ok());
            if stamp.map(u64::from_be_bytes).is_some_and(|at| at >= now.saturating_sub(FRESH) && at <= now + 600) {
                return Some(true);
            }
            if let Some(id) = fields.get(b"id").and_then(Value::bytes).filter(|id| id.len() == 20) {
                near.push(distance(id));
            }
            for node in fields.get(b"nodes").and_then(Value::bytes).unwrap_or_default().chunks_exact(26) {
                let ip = Ipv4Addr::new(node[20], node[21], node[22], node[23]);
                let port = u16::from_be_bytes([node[24], node[25]]);
                // a stranger must not be able to aim us at things on the home network
                if port != 0 && (routable(ip) || matches!(from, SocketAddr::V4(f) if !routable(*f.ip()))) {
                    ahead.insert(distance(&node[..20]), SocketAddr::V4(SocketAddrV4::new(ip, port)));
                }
            }
        }
        near.sort();
        near.truncate(8);
        let edge = near.get(7);
        next = ahead
            .iter()
            .filter(|(d, a)| !asked.contains(*a) && edge.is_none_or(|edge| *d < edge))
            .take(8)
            .map(|(_, a)| *a)
            .collect();
    }
    heard.then_some(false)
}

fn routable(ip: Ipv4Addr) -> bool {
    !(ip.is_unspecified() || ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_multicast())
}

fn query(own: &[u8], target: &[u8], id: [u8; 2]) -> Vec<u8> {
    let mut out = b"d1:ad2:id20:".to_vec();
    out.extend_from_slice(own);
    out.extend_from_slice(b"6:target20:");
    out.extend_from_slice(target);
    out.extend_from_slice(b"e1:q3:get1:t2:");
    out.extend_from_slice(&id);
    out.extend_from_slice(b"1:y1:qe");
    out
}

/// Just enough of bencode to read a reply.
enum Value<'a> {
    Bytes(&'a [u8]),
    Map(HashMap<&'a [u8], Value<'a>>),
    Other,
}

impl<'a> Value<'a> {
    fn bytes(&self) -> Option<&'a [u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }

    fn get(&self, key: &[u8]) -> Option<&Value<'a>> {
        match self {
            Value::Map(m) => m.get(key),
            _ => None,
        }
    }
}

fn decode(data: &[u8]) -> Option<Value<'_>> {
    let mut at = 0;
    value(data, &mut at, 0)
}

fn value<'a>(data: &'a [u8], at: &mut usize, depth: u8) -> Option<Value<'a>> {
    if depth > 6 {
        return None;
    }
    match *data.get(*at)? {
        b'i' => {
            *at += data[*at..].iter().position(|&c| c == b'e')? + 1;
            Some(Value::Other)
        }
        b'l' => {
            *at += 1;
            while *data.get(*at)? != b'e' {
                value(data, at, depth + 1)?;
            }
            *at += 1;
            Some(Value::Other)
        }
        b'd' => {
            *at += 1;
            let mut map = HashMap::new();
            while *data.get(*at)? != b'e' {
                let key = value(data, at, depth + 1)?.bytes()?;
                map.insert(key, value(data, at, depth + 1)?);
            }
            *at += 1;
            Some(Value::Map(map))
        }
        _ => {
            let colon = *at + data[*at..].iter().position(|&c| c == b':')?;
            let length: usize = std::str::from_utf8(&data[*at..colon]).ok()?.parse().ok()?;
            let start = colon + 1;
            let end = start.checked_add(length)?;
            let bytes = data.get(start..end)?;
            *at = end;
            Some(Value::Bytes(bytes))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_fresh_marks_only() {
        let node = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let entry = [node.local_addr().unwrap()];
        let now = 1_000_000u64;
        std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            while let Ok((length, from)) = node.recv_from(&mut buffer) {
                let message = decode(&buffer[..length]).unwrap();
                let target = message.get(b"a").unwrap().get(b"target").unwrap().bytes().unwrap();
                let slot = TARGETS.chunks_exact(20).position(|t| t == target).unwrap();
                let mut out = b"d1:rd2:id20:aaaaaaaaaaaaaaaaaaaa".to_vec();
                // ten boxes marked just now, ten left over from yesterday
                if slot < 20 {
                    out.extend_from_slice(b"1:v8:");
                    let at = if slot < 10 { now - 60 } else { now - 86_400 };
                    out.extend_from_slice(&at.to_be_bytes());
                }
                out.extend_from_slice(b"e1:t2:");
                out.extend_from_slice(message.get(b"t").unwrap().bytes().unwrap());
                out.extend_from_slice(b"1:y1:re");
                node.send_to(&out, from).unwrap();
            }
        });
        assert_eq!(count_from(&entry, now).as_deref(), Some("about 11 playing now"));
    }

    #[test]
    fn says_nothing_when_unreachable() {
        assert_eq!(estimate(0, 0), None);
        assert_eq!(estimate(64, 0).as_deref(), Some("0 playing now"));
        assert_eq!(estimate(64, 64).as_deref(), Some("250+ playing now"));
        assert!(decode(b"d1:t999999999999:x").is_none());
    }
}
