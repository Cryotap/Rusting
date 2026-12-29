//! Playing together without a server of ours. The host opens their world,
//! hands a friend an invite, and only accounts on the friend list get in.
//! Mojang's own login proves who is joining and encrypts the connection.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};

const FRIENDS: &str = "friends.txt";
/// How long a router keeps the port open if nobody tells it to close.
const LEASE_SECONDS: u32 = 4 * 60 * 60;

/// An account id as 32 lower case hex digits, with or without dashes on the way in.
pub fn plain_id(id: &str) -> Option<String> {
    let id: String = id.chars().filter(|&c| c != '-').collect::<String>().to_ascii_lowercase();
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Id and name of everyone on the list kept in `root`.
pub fn friends(root: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(root.join(FRIENDS))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter_map(|(id, name)| Some((plain_id(id)?, name.to_string())).filter(|_| valid_name(name)))
        .collect()
}

fn write(root: &Path, list: &[(String, String)]) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;
    let text: String = list.iter().map(|(id, name)| format!("{id}\t{name}\n")).collect();
    std::fs::write(root.join(FRIENDS), text)
}

pub fn add_friend(root: &Path, id: &str, name: &str) -> Result<(), String> {
    let id = plain_id(id).filter(|_| valid_name(name)).ok_or("that is not a Minecraft account")?;
    let mut list = friends(root);
    list.retain(|(other, _)| *other != id);
    list.push((id, name.to_string()));
    write(root, &list).map_err(|e| e.to_string())
}

pub fn remove_friend(root: &Path, id: &str) -> Result<(), String> {
    let mut list = friends(root);
    list.retain(|(other, _)| other != id);
    write(root, &list).map_err(|e| e.to_string())
}

/// Whether `player` may enter a world that `own` is hosting. Without Mojang's
/// check anyone can claim any id, so then only the host gets in.
pub fn admit(root: &Path, own: &str, player: &str, authenticated: bool) -> bool {
    let Some(player) = plain_id(player) else { return false };
    if plain_id(own).as_deref() == Some(&player) {
        return true;
    }
    authenticated && friends(root).iter().any(|(id, _)| *id == player)
}

#[derive(Debug, PartialEq)]
pub struct Invite {
    pub version: String,
    pub host: String,
    pub address: Ipv4Addr,
    pub port: u16,
}

impl Invite {
    pub fn code(&self) -> String {
        format!("rusting:{}:{}:{}:{}", self.version, self.host, self.address, self.port)
    }

    /// Every part is checked, because it ends up on the game's command line.
    pub fn parse(code: &str) -> Option<Invite> {
        let mut part = code.trim().split(':');
        if part.next()? != "rusting" {
            return None;
        }
        let version = part.next()?;
        let host = plain_id(part.next()?)?;
        let address: Ipv4Addr = part.next()?.parse().ok()?;
        let port: u16 = part.next()?.parse().ok()?;
        let version_ok = !version.is_empty() && version.len() <= 12 && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        let address_ok = !(address.is_unspecified() || address.is_multicast() || address.is_broadcast());
        (part.next().is_none() && version_ok && address_ok && port != 0)
            .then(|| Invite { version: version.to_string(), host, address, port })
    }
}

/// This computer's address on its own network. Connecting a UDP socket only
/// picks a route; nothing is sent.
pub fn local_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// An address the wider internet can reach. Providers that share one address
/// between customers hand out ones that fail this.
fn public(ip: Ipv4Addr) -> bool {
    let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
    !(shared || ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast())
}

const SEARCHES: [&str; 4] = [
    "device:InternetGatewayDevice:1",
    "device:InternetGatewayDevice:2",
    "service:WANIPConnection:1",
    "service:WANPPPConnection:1",
];

/// The home router's port forwarding, spoken to over UPnP.
pub struct Router {
    address: SocketAddr,
    path: String,
    service: String,
}

/// `http://ip:port/path`, accepted only for the device that answered, so a
/// forged reply cannot point us anywhere else.
fn location(reply: &str, from: Ipv4Addr) -> Option<(SocketAddr, String)> {
    let url = reply.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("location").then(|| value.trim())
    })?;
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/')?;
    // the port is left out when it is the usual one
    let address: SocketAddr = host.parse().or_else(|_| host.parse().map(|ip| SocketAddr::new(ip, 80))).ok()?;
    let safe = address.ip() == IpAddr::V4(from) && from.is_private() && !path.contains(char::is_whitespace);
    safe.then(|| (address, format!("/{path}")))
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let from = text.find(open)? + open.len();
    text[from..].find(close).map(|to| text[from..from + to].trim())
}

/// The connection service in a router's description, and where to send it orders.
fn service(xml: &str) -> Option<(String, String)> {
    xml.split("<service>").skip(1).find_map(|block| {
        let kind = between(block, "<serviceType>", "</serviceType>")?;
        if !(kind.contains(":WANIPConnection:") || kind.contains(":WANPPPConnection:")) {
            return None;
        }
        let url = between(block, "<controlURL>", "</controlURL>")?;
        // a full address is cut to its path, so orders only ever go to the router
        let path = match url.strip_prefix("http://") {
            Some(rest) => &rest[rest.find('/')?..],
            None => url,
        };
        let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        (!path.contains(char::is_whitespace)).then(|| (kind.to_string(), path))
    })
}

fn exchange(address: SocketAddr, request: &str) -> Option<String> {
    let timeout = Duration::from_secs(2);
    let mut stream = TcpStream::connect_timeout(&address, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    stream.write_all(request.as_bytes()).ok()?;
    let mut reply = Vec::new();
    // routers that keep the line open end with a timeout, with the answer already read
    let _ = stream.take(256 * 1024).read_to_end(&mut reply);
    let reply = String::from_utf8_lossy(&reply).into_owned();
    reply.split_whitespace().nth(1).is_some_and(|status| status == "200").then_some(reply)
}

/// The addresses this computer has on private networks. The one the internet is
/// reached through comes first, but with a VPN or virtual adapter in the way the
/// home network is one of the others.
fn home_addresses() -> Vec<Ipv4Addr> {
    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::fs::read_to_string("/proc/sys/kernel/hostname"))
        .unwrap_or_default();
    let named = (name.trim(), 0u16).to_socket_addrs().into_iter().flatten().filter_map(|a| match a.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    });
    let mut found: Vec<Ipv4Addr> = Vec::new();
    for ip in local_address().into_iter().chain(named) {
        if ip.is_private() && !found.contains(&ip) && found.len() < 6 {
            found.push(ip);
        }
    }
    found
}

/// Where home routers nearly always sit.
fn likely_routers(own: Ipv4Addr) -> impl Iterator<Item = Ipv4Addr> {
    let [a, b, c, d] = own.octets();
    [1, 254].into_iter().filter(move |&last| last != d).map(move |last| Ipv4Addr::new(a, b, c, last))
}

/// Asks for a router, both by shouting to the whole network and by asking the
/// likely addresses directly. The direct question still gets through when the
/// firewall or the network drops the other kind.
fn search(socket: &UdpSocket, own: Ipv4Addr) {
    let everyone = Ipv4Addr::new(239, 255, 255, 250);
    for to in std::iter::once(everyone).chain(likely_routers(own)) {
        for kind in SEARCHES {
            let ask = format!(
                "M-SEARCH * HTTP/1.1\r\nHOST: {to}:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\n\
                 ST: urn:schemas-upnp-org:{kind}\r\n\r\n"
            );
            let _ = socket.send_to(ask.as_bytes(), (to, 1900));
        }
    }
}

impl Router {
    pub fn find() -> Option<Router> {
        let sockets: Vec<(UdpSocket, Ipv4Addr)> = home_addresses()
            .into_iter()
            .filter_map(|own| {
                let socket = UdpSocket::bind((own, 0)).ok()?;
                socket.set_nonblocking(true).ok()?;
                Some((socket, own))
            })
            .collect();
        sockets.iter().for_each(|(socket, own)| search(socket, *own));
        let mut again = Some(Instant::now() + Duration::from_secs(1));
        let until = Instant::now() + Duration::from_secs(3);
        let mut buffer = [0u8; 2048];
        let mut tried: Vec<(SocketAddr, String)> = Vec::new();
        while !sockets.is_empty() && Instant::now() < until {
            if again.is_some_and(|at| Instant::now() >= at) {
                again = None;
                sockets.iter().for_each(|(socket, own)| search(socket, *own));
            }
            let mut quiet = true;
            for (socket, _) in &sockets {
                let Ok((read, SocketAddr::V4(from))) = socket.recv_from(&mut buffer) else { continue };
                quiet = false;
                let Some(found) = location(&String::from_utf8_lossy(&buffer[..read]), *from.ip()) else { continue };
                // a router answers many times over; read each description once
                if tried.contains(&found) || tried.len() >= 8 {
                    continue;
                }
                tried.push(found.clone());
                let (address, path) = found;
                let get = format!("GET {path} HTTP/1.0\r\nHost: {address}\r\n\r\n");
                if let Some((service, path)) = exchange(address, &get).as_deref().and_then(service) {
                    return Some(Router { address, path, service });
                }
            }
            if quiet {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        None
    }

    /// This computer's address as the router sees it.
    fn inside(&self) -> Option<Ipv4Addr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect(self.address).ok()?;
        match socket.local_addr().ok()?.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        }
    }

    fn order(&self, action: &str, arguments: &str) -> Option<String> {
        let body = format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
             <u:{action} xmlns:u=\"{}\">{arguments}</u:{action}></s:Body></s:Envelope>",
            self.service
        );
        let request = format!(
            "POST {} HTTP/1.0\r\nHost: {}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\n\
             SOAPAction: \"{}#{action}\"\r\nContent-Length: {}\r\n\r\n{body}",
            self.path,
            self.address,
            self.service,
            body.len()
        );
        exchange(self.address, &request)
    }

    /// Forwards `port` to this computer and returns the address friends use.
    pub fn open(&self, port: u16) -> Result<Ipv4Addr, &'static str> {
        let outside: Ipv4Addr = self
            .order("GetExternalIPAddress", "")
            .as_deref()
            .and_then(|r| between(r, "<NewExternalIPAddress>", "</NewExternalIPAddress>")?.parse().ok())
            .ok_or("your router would not say what your address is")?;
        if !public(outside) {
            return Err("your provider shares one address between homes, so friends cannot reach you directly");
        }
        let inside = self.inside().ok_or("this computer has no network address")?;
        let arguments = format!(
            "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>TCP</NewProtocol>\
             <NewInternalPort>{port}</NewInternalPort><NewInternalClient>{inside}</NewInternalClient>\
             <NewEnabled>1</NewEnabled><NewPortMappingDescription>Rusting</NewPortMappingDescription>\
             <NewLeaseDuration>{LEASE_SECONDS}</NewLeaseDuration>"
        );
        self.order("AddPortMapping", &arguments).ok_or("your router refused to open the port")?;
        Ok(outside)
    }

    pub fn close(&self, port: u16) {
        let arguments =
            format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>TCP</NewProtocol>");
        let _ = self.order("DeletePortMapping", &arguments);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "069a79f444e94726a5befca90e38aaf5";

    #[test]
    fn asks_the_likely_routers_but_not_itself() {
        let asked: Vec<_> = super::likely_routers(Ipv4Addr::new(192, 168, 1, 254)).collect();
        assert_eq!(asked, [Ipv4Addr::new(192, 168, 1, 1)]);
    }

    #[test]
    fn only_friends_the_host_and_checked_accounts_get_in() {
        let root = std::env::temp_dir().join(format!("rusting-friends-{}", std::process::id()));
        let friend = "853c80ef-3c37-49fd-aa49-938b674adae6";
        let stranger = "61699b2e-d327-4a01-9f1e-0ea8c3f06bc6";
        add_friend(&root, friend, "jeb_").unwrap();
        assert!(add_friend(&root, friend, "bad name").is_err());
        assert!(admit(&root, HOST, friend, true));
        assert!(!admit(&root, HOST, friend, false));
        assert!(!admit(&root, HOST, stranger, true));
        assert!(admit(&root, HOST, HOST, false));
        remove_friend(&root, &plain_id(friend).unwrap()).unwrap();
        assert!(!admit(&root, HOST, friend, true));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn invites_round_trip_and_reject_anything_odd() {
        let invite = Invite { version: "26.4".into(), host: HOST.into(), address: Ipv4Addr::new(81, 2, 69, 142), port: 25565 };
        assert_eq!(Invite::parse(&format!("  {} \n", invite.code())), Some(invite));
        for bad in [
            "rusting:26.4:abc:1.2.3.4:5",
            &format!("rusting:26.4:{HOST}:example.com:5"),
            &format!("rusting:26.4:{HOST}:0.0.0.0:5"),
            &format!("rusting:26.4:{HOST}:1.2.3.4:0"),
            &format!("rusting:26.4 --demo:{HOST}:1.2.3.4:5"),
            &format!("rusting:26.4:{HOST}:1.2.3.4:5:x"),
        ] {
            assert_eq!(Invite::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn router_replies_cannot_send_us_elsewhere() {
        let reply = "HTTP/1.1 200 OK\r\nLocation: http://192.168.1.1:5000/root.xml\r\n";
        let router = Ipv4Addr::new(192, 168, 1, 1);
        assert_eq!(location(reply, router), Some(("192.168.1.1:5000".parse().unwrap(), "/root.xml".into())));
        assert!(location(reply, Ipv4Addr::new(192, 168, 1, 66)).is_none());
        let plain = "HTTP/1.1 200 OK\r\nLOCATION: http://192.168.1.1/d.xml\r\n\r\n";
        assert_eq!(location(plain, router), Some(("192.168.1.1:80".parse().unwrap(), "/d.xml".into())));
        let xml = "<service><serviceType>urn:x:service:WANIPConnection:1</serviceType>\
                   <controlURL>http://8.8.8.8/ctl</controlURL></service>";
        assert_eq!(service(xml), Some(("urn:x:service:WANIPConnection:1".into(), "/ctl".into())));
        assert!(!public(Ipv4Addr::new(100, 72, 0, 1)));
        assert!(!public(Ipv4Addr::new(10, 0, 0, 1)));
        assert!(public(Ipv4Addr::new(81, 2, 69, 142)));
    }
}
