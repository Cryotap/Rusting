//! Microsoft sign-in in the browser: the password is only ever typed on
//! Microsoft's own page. Microsoft token, Xbox Live, XSTS, then Minecraft.

use crate::net;
use rusting_core::json::Json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

const AUTHORIZE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin%20offline_access";

pub struct Session {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
}

/// Rusting's Azure app registration. It is public, not a secret.
const CLIENT_ID: &str = "0c7d7729-0941-4040-8881-097fadac012b";

/// `client-id.txt` next to the launcher overrides the built-in id, for forks.
pub fn client_id() -> Result<String, String> {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("client-id.txt")));
    let id = beside.and_then(|p| std::fs::read_to_string(p).ok()).map_or(CLIENT_ID.to_string(), |s| s.trim().to_string());
    let valid = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    valid.then_some(id).ok_or_else(|| "client-id.txt does not hold an app id".into())
}

fn token_file() -> Result<PathBuf, String> {
    Ok(crate::profile::home()?.join(".rusting").join("account"))
}

fn remember(refresh: &str) -> Result<(), String> {
    let path = token_file()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let mut file = open.open(path).map_err(|e| e.to_string())?;
    file.write_all(refresh.as_bytes()).map_err(|e| e.to_string())
}

pub fn signed_in() -> bool {
    token_file().is_ok_and(|p| p.is_file())
}

/// Browser data for the sign-in window, kept apart from the player's own.
pub fn window_dir() -> Result<PathBuf, String> {
    Ok(crate::profile::home()?.join(".rusting").join("signin"))
}

pub fn sign_out() {
    if let Ok(path) = token_file() {
        let _ = std::fs::remove_file(path);
    }
    // without this the sign-in window would still remember the old account
    if let Ok(dir) = window_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn reply(url: &str, headers: &[String], body: Option<&str>) -> Result<Json, String> {
    let text = net::send(url, headers, body)?;
    Json::parse(&text).ok_or_else(|| "a sign-in service sent an unreadable reply".into())
}

fn field(j: &Json, key: &str) -> Result<String, String> {
    j.get(key).and_then(Json::str).map(str::to_string).ok_or_else(|| format!("sign-in reply had no {key}"))
}

/// Opens Microsoft's own sign-in page and waits for the browser to come back to
/// this computer. PKCE means an intercepted reply is useless to anyone else.
/// `open` returns the window's process when it opened one that we may close.
pub fn browser_login(cancel: &AtomicBool, open: &mut dyn FnMut(&str) -> Option<Child>) -> Result<Session, String> {
    let id = client_id()?;
    let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    // some systems resolve "localhost" to the IPv6 address first
    let mut listeners = vec![v4];
    listeners.extend(TcpListener::bind((Ipv6Addr::LOCALHOST, port)));
    for l in &listeners {
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
    }

    let (verifier, state) = (crate::ui::secret(), crate::ui::secret());
    let redirect = encode(&format!("http://localhost:{port}"));
    let mut window = open(&format!(
        "{AUTHORIZE}?client_id={id}&response_type=code&redirect_uri={redirect}&scope={SCOPE}\
         &state={state}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        challenge(&verifier)
    ));
    let code = wait_for_code(&listeners, &state, &mut window, cancel);
    if let Some(mut child) = window {
        if code.is_ok() {
            // long enough to read that it worked
            std::thread::sleep(Duration::from_millis(1200));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    let code = code?;
    let form = ["Content-Type: application/x-www-form-urlencoded".to_string()];
    let body = format!(
        "grant_type=authorization_code&client_id={id}&scope={SCOPE}&redirect_uri={redirect}\
         &code={}&code_verifier={verifier}",
        encode(&code)
    );
    let answer = reply(TOKEN, &form, Some(&body))?;
    if let Some(error) = answer.get("error").and_then(Json::str) {
        return Err(format!("Microsoft refused the sign-in: {error}"));
    }
    minecraft(&answer)
}

fn wait_for_code(listeners: &[TcpListener], state: &str, window: &mut Option<Child>, cancel: &AtomicBool) -> Result<String, String> {
    let opened = Instant::now();
    let deadline = opened + Duration::from_secs(300);
    while Instant::now() < deadline {
        for listener in listeners {
            let Ok((mut stream, _)) = listener.accept() else { continue };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut line = String::new();
            if BufReader::new((&stream).take(8192)).read_line(&mut line).is_err() {
                continue;
            }
            // anything without our own state value is ignored, not trusted
            let Some(result) = redirect_result(&line, state) else { continue };
            let page = match result {
                Ok(_) => "Signed in. You can close this tab and go back to Rusting.",
                Err(_) => "Sign-in did not finish. Go back to Rusting and try again.",
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
            return result;
        }
        if window.as_mut().is_some_and(|w| matches!(w.try_wait(), Ok(Some(_)))) {
            // a quick exit means the browser passed the page to a copy already running
            if opened.elapsed() > Duration::from_secs(5) {
                return Err("the sign-in window was closed".into());
            }
            *window = None;
        }
        if cancel.load(Ordering::SeqCst) {
            return Err("Sign-in cancelled".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("sign-in timed out; press Sign in to try again".into())
}

/// Reads the request line the browser sends after Microsoft redirects it.
fn redirect_result(line: &str, state: &str) -> Option<Result<String, String>> {
    let query = line.split_whitespace().nth(1)?.strip_prefix("/?")?;
    let get = |name: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name).map(|p| p.1);
    if get("state") != Some(state) {
        return None;
    }
    Some(match get("code") {
        Some(code) => Ok(decode(code)),
        None => Err("sign-in was cancelled".into()),
    })
}

fn decode(v: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = v.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let hex: String = bytes.by_ref().take(2).map(char::from).collect();
        out.extend(u8::from_str_radix(&hex, 16).ok());
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Base64url of the SHA-256 of the verifier.
fn challenge(verifier: &str) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let hex = rusting_core::hash::sha256(verifier.as_bytes());
    let digest: Vec<u8> = (0..hex.len()).step_by(2).filter_map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    let mut out = String::new();
    for chunk in digest.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub fn resume() -> Result<Session, String> {
    let refresh = std::fs::read_to_string(token_file()?).map_err(|_| "sign in first")?;
    let id = client_id()?;
    let form = ["Content-Type: application/x-www-form-urlencoded".to_string()];
    let body = format!(
        "grant_type=refresh_token&client_id={id}&scope={SCOPE}&refresh_token={}",
        encode(refresh.trim())
    );
    let answer = reply(TOKEN, &form, Some(&body))?;
    if let Some(error) = answer.get("error").and_then(Json::str) {
        // only a dead token is thrown away; a busy server is worth another try
        if error == "invalid_grant" {
            sign_out();
            return Err("your sign-in ran out; sign in again".into());
        }
        return Err(format!("Microsoft could not renew the sign-in: {error}"));
    }
    minecraft(&answer)
}

fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn obj(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<BTreeMap<_, _>>())
}

fn text(s: &str) -> Json {
    Json::Str(s.to_string())
}

fn minecraft(microsoft: &Json) -> Result<Session, String> {
    let json = ["Content-Type: application/json".to_string(), "Accept: application/json".to_string()];
    let ticket = format!("d={}", field(microsoft, "access_token")?);
    let request = obj(vec![
        ("Properties", obj(vec![
            ("AuthMethod", text("RPS")),
            ("SiteName", text("user.auth.xboxlive.com")),
            ("RpsTicket", text(&ticket)),
        ])),
        ("RelyingParty", text("http://auth.xboxlive.com")),
        ("TokenType", text("JWT")),
    ]);
    let xbox = reply("https://user.auth.xboxlive.com/user/authenticate", &json, Some(&request.dump()))?;
    let request = obj(vec![
        ("Properties", obj(vec![
            ("SandboxId", text("RETAIL")),
            ("UserTokens", Json::Arr(vec![text(&field(&xbox, "Token")?)])),
        ])),
        ("RelyingParty", text("rp://api.minecraftservices.com/")),
        ("TokenType", text("JWT")),
    ]);
    let xsts = reply("https://xsts.auth.xboxlive.com/xsts/authorize", &json, Some(&request.dump()))?;
    if let Some(Json::Num(code)) = xsts.get("XErr") {
        return Err(match *code as u64 {
            2148916233 => "this Microsoft account has no Xbox profile; create one at xbox.com",
            2148916238 => "this is a child account; an adult has to add it to a Microsoft family",
            _ => "Xbox Live refused this account",
        }
        .into());
    }
    let hash = xsts
        .get("DisplayClaims")
        .and_then(|c| c.get("xui")?.arr().first()?.get("uhs")?.str())
        .ok_or("Xbox Live sent no user hash")?;
    let request = obj(vec![("identityToken", text(&format!("XBL3.0 x={hash};{}", field(&xsts, "Token")?)))]);
    let login = reply("https://api.minecraftservices.com/authentication/login_with_xbox", &json, Some(&request.dump()))?;
    let access_token = field(&login, "access_token")
        .map_err(|_| "Your Microsoft sign-in worked, but Mojang has not approved Rusting yet, so Minecraft turned it down.")?;
    let bearer = [format!("Authorization: Bearer {access_token}")];
    let profile = reply("https://api.minecraftservices.com/minecraft/profile", &bearer, None)?;
    let name = field(&profile, "name").map_err(|_| "this account does not own Minecraft: Java Edition")?;
    let uuid = field(&profile, "id")?;
    if let Some(refresh) = microsoft.get("refresh_token").and_then(Json::str) {
        remember(refresh)?;
    }
    Ok(Session { name, uuid, access_token })
}

#[cfg(test)]
mod tests {
    #[test]
    fn form_values_are_escaped() {
        assert_eq!(super::encode("a b&c=1"), "a%20b%26c%3D1");
        assert_eq!(super::decode("M.C5%21a%24"), "M.C5!a$");
    }

    #[test]
    fn pkce_matches_the_published_example() {
        // RFC 7636, appendix B
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(super::challenge(verifier), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn only_our_redirect_counts() {
        let get = |line| super::redirect_result(line, "S");
        assert_eq!(get("GET /?code=abc&state=S HTTP/1.1"), Some(Ok("abc".into())));
        assert!(get("GET /?error=access_denied&state=S HTTP/1.1").is_some_and(|r| r.is_err()));
        assert!(get("GET /?code=abc&state=other HTTP/1.1").is_none());
        assert!(get("GET /favicon.ico HTTP/1.1").is_none());
    }
}
