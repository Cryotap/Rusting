//! The launcher window: a page served to this computer only and shown in an app
//! window of whichever browser is installed. Nothing here is reachable from the
//! network, and every request needs a secret made fresh at each start.

use crate::settings::{self, Settings};
use crate::{auth, game, mods, net, online, profile, update};
use rusting_core::json::Json;
use rusting_core::state::Config;
use rusting_core::{cosmetics, model, modules, theme, thirdparty};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("ui.html");
/// Every game version the release has a jar for, newest last.
pub const BUILDS: [&str; 18] = [
    "1.21.1", "1.21.2", "1.21.3", "1.21.4", "1.21.5", "1.21.6", "1.21.7", "1.21.8", "1.21.9", "1.21.10", "1.21.11",
    "26.1", "26.1.1", "26.1.2", "26.2", "26.3", "26.4", "26.4.1",
];

#[derive(Default)]
struct Status {
    message: String,
    link: String,
    player: String,
    busy: bool,
    playing: bool,
    signing_in: bool,
    /// Where the sign-in window belongs, as the launcher page measured it.
    at: Option<(i32, i32)>,
    uuid: String,
    /// the published shop and buyer lists
    shop: Vec<(String, u32, String)>,
    owners: String,
    /// how many are playing, empty until known
    online: String,
}

struct App {
    open_key: String,
    session_key: String,
    host: String,
    opened: AtomicBool,
    status: Mutex<Status>,
    seen: Mutex<Instant>,
    cancel: AtomicBool,
    /// the page should close: the game is up, or an update is about to take over
    closing: AtomicBool,
    /// megabytes, read once
    installed_memory: Option<u64>,
}

/// 256 bits from the operating system, as hex.
pub fn secret() -> String {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(unix)]
fn fill_random(out: &mut [u8]) {
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(out))
        .expect("no random source");
}

#[cfg(windows)]
fn fill_random(out: &mut [u8]) {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, length: u32, flags: u32) -> i32;
    }
    // flag 2: the system's preferred generator
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), out.as_mut_ptr(), out.len() as u32, 2) };
    assert_eq!(status, 0, "no random source");
}

impl App {
    fn status(&self) -> std::sync::MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs one long job at a time and reports how it ended.
    fn job(self: &Arc<Self>, work: impl FnOnce(&App) -> Result<String, String> + Send + 'static) {
        {
            let mut s = self.status();
            if s.busy || s.playing {
                return;
            }
            s.busy = true;
            s.message = "Working".into();
        }
        self.cancel.store(false, Ordering::SeqCst);
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            let outcome = work(&app);
            let mut s = app.status();
            s.busy = false;
            s.link.clear();
            s.message = outcome.unwrap_or_else(|e| e);
        });
    }
}

fn sign_in(app: &App) -> Result<auth::Session, String> {
    if auth::signed_in() {
        return auth::resume();
    }
    let outcome = auth::browser_login(&app.cancel, &mut |url| {
        let mut s = app.status();
        s.link = url.into();
        s.signing_in = true;
        s.message = "Sign in using the window that just opened".into();
        let at = s.at;
        drop(s);
        sign_in_window(url, at)
    });
    let mut s = app.status();
    s.signing_in = false;
    s.link.clear();
    drop(s);
    outcome
}

fn play(app: &App, mc: &str) -> Result<String, String> {
    app.status().message = "Signing in".into();
    let who = sign_in(app)?;
    {
        let mut s = app.status();
        s.player = who.name.clone();
        s.uuid = who.uuid.clone();
        s.link.clear();
    }
    let root = profile::home()?.join(".rusting");
    let dir = root.join(mc);
    let mut say = |m: String| app.status().message = m;
    say("Checking mods".into());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut cfg = Config::load(&dir);
    let shared = Config::load(&root);
    if !dir.join("rusting.json").is_file() {
        cfg.on.clone_from(&shared.on);
    }
    cfg.theme = shared.theme;
    cfg.save().map_err(|e| e.to_string())?;
    if !crate::client_jar(mc, &dir)? {
        return Err(format!("Could not get the Rusting mod for {mc}. Check your internet and try again."));
    }
    let skipped = mods::sync(&dir, mc)?;
    let ready = game::install(mc, &root, &mut say)?;
    #[cfg(target_os = "android")]
    {
        say("Starting Java".into());
        // the folder above bin/java
        let home = ready.java.parent().and_then(|p| p.parent()).ok_or("no Java")?;
        crate::runtime::check(home)?;
        game::hand_over(&ready, mc, &dir, &who, &profile::home()?.join("game.launch"))?;
        println!("GAME {}", home.display());
        return Ok(if skipped.is_empty() {
            "Ready".into()
        } else {
            format!("Started without {}", skipped.join(", "))
        });
    }
    #[cfg_attr(target_os = "android", allow(unreachable_code))]
    say("Starting Minecraft".into());
    let mut child = game::start(&ready, mc, &dir, &who)?;
    {
        let mut s = app.status();
        s.playing = true;
        s.busy = false;
        s.message = if skipped.is_empty() {
            "Minecraft is running".into()
        } else {
            format!("Minecraft is running without {}", skipped.join(", "))
        };
    }
    // a game that dies at once should leave the window there to say so
    let started = Instant::now();
    let early = loop {
        let ended = child.try_wait().map_err(|e| e.to_string())?;
        if ended.is_some() || started.elapsed() > Duration::from_secs(4) {
            break ended;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let status = match early {
        Some(status) => status,
        None => {
            app.closing.store(true, Ordering::SeqCst);
            let status = child.wait().map_err(|e| e.to_string())?;
            reopen(app);
            status
        }
    };
    app.status().playing = false;
    Ok(if status.success() { "Ready".into() } else { "Minecraft stopped with an error; see logs/launcher.log".into() })
}

/// Brings the launcher back once the game has been quit.
fn reopen(app: &App) {
    app.closing.store(false, Ordering::SeqCst);
    // the page is handed out once per window, so allow it again
    app.opened.store(false, Ordering::SeqCst);
    *app.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    if std::env::var_os("RUSTING_NO_WINDOW").is_none() {
        open_window(&format!("http://{}/?k={}", app.host, app.open_key));
    }
}

fn text(s: &str) -> Json {
    Json::Str(s.to_string())
}

fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<BTreeMap<_, _>>())
}

/// Where a version's cosmetics are read from: its own settings once it has any,
/// since the in-game menu writes there, and the launcher's until then.
fn wardrobe(root: &std::path::Path, mc: &str) -> Config {
    let own = root.join(mc);
    Config::load(if own.join("rusting.json").is_file() { &own } else { root })
}

fn is_cosmetic(m: &modules::Module) -> bool {
    matches!(m.tab, modules::Tab::Cosmetics)
}

/// What the preview shows for a cosmetic: its bit, and whether to raise the skin.
fn previewed(id: &str) -> Option<(u16, bool)> {
    let i = modules::ALL.iter().position(|m| m.id == id && is_cosmetic(m))?;
    if i == modules::LAYERS {
        return Some((0, true));
    }
    cosmetics::WORN.iter().position(|&w| w == i).map(|bit| (1 << bit, false))
}

/// One loop of the figure wearing it. Each quad is colour, glow, the normal in
/// hundredths and four corners in sixteenths of a pixel. Something that does not
/// move is sent as a single frame.
fn preview(id: &str) -> String {
    let Some((mask, layers)) = previewed(id) else {
        return r#"{"frames":[]}"#.into();
    };
    let frame = |ticks: f32| {
        let mut out = Vec::new();
        for q in model::preview(mask, layers, ticks) {
            out.push(q.rgb as i32);
            out.push(i32::from(q.glow));
            out.extend(q.normal.iter().map(|n| (n * 100.0).round() as i32));
            out.extend(q.corners.iter().flatten().map(|c| (c * 16.0).round() as i32));
        }
        let numbers: Vec<String> = out.iter().map(i32::to_string).collect();
        format!("[{}]", numbers.join(","))
    };
    let first = frame(0.0);
    let still = [2.0, 34.0].iter().all(|&t| frame(t) == first);
    let mut frames = vec![first];
    if !still {
        frames.extend((1..model::LOOP as usize / 2).map(|i| frame(i as f32 * 2.0)));
    }
    format!(r#"{{"frames":[{}]}}"#, frames.join(","))
}

/// Brings the launcher up to date while its window is open, then hands over.
fn self_update(app: &App) -> Result<String, String> {
    let Some(found) = update::check() else {
        return Ok("Ready".into());
    };
    app.status().message = "Updating Rusting".into();
    let exe = found
        .apply()
        .map_err(|e| format!("Could not update, so this version is still in use: {e}"))?;
    if cfg!(target_os = "android") {
        println!("INSTALL {}", exe.display());
        return Ok("Update ready. Allow the install, then open Rusting again.".into());
    }
    app.status().message = "Updated. Restarting".into();
    app.closing.store(true, Ordering::SeqCst);
    // the page asks once a second; let it see this and close first
    std::thread::sleep(Duration::from_millis(1500));
    if update::restart(&exe) {
        std::process::exit(0);
    }
    Ok("Updated. Open Rusting again to use the new version.".into())
}

/// A choice made in the launcher applies to every version.
fn wear(id: &str, on: bool) -> Result<(), String> {
    let Some(i) = modules::ALL.iter().position(|m| m.id == id && is_cosmetic(m)) else {
        return Ok(());
    };
    let root = profile::home()?.join(".rusting");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let installed = BUILDS.iter().map(|v| root.join(v)).filter(|d| d.is_dir());
    for dir in installed.chain([root.clone()]) {
        let mut cfg = Config::load(&dir);
        cfg.on[i] = on;
        cfg.save().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn refresh_shop(app: &App) {
    let minute = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
    // a new address each minute, so a cached copy does not hide a purchase
    let t = minute.to_string();
    if let (Ok(shop), Ok(owners)) =
        (net::get(cosmetics::SHOP_URL, &[("t", &t)]), net::get(cosmetics::OWNED_URL, &[("t", &t)]))
    {
        let mut s = app.status();
        s.shop = cosmetics::parse_shop(&shop);
        s.owners = owners;
    }
}

/// Opens Stripe's page for one cosmetic, tagged with who it is for.
fn buy(app: &App, id: &str) -> Result<String, String> {
    let who = sign_in(app)?;
    {
        let mut s = app.status();
        s.player = who.name.clone();
        s.uuid = who.uuid.clone();
    }
    refresh_shop(app);
    let s = app.status();
    let bit = cosmetics::paid_bit(id).ok_or("That is not for sale")?;
    if cosmetics::owned_by(&s.owners, &who.uuid) & (1 << bit) != 0 {
        return Ok("You already have that one".into());
    }
    let (_, _, url) = s.shop.iter().find(|(slug, ..)| slug == id).ok_or("That is not on sale yet")?;
    open_browser(&format!("{url}?client_reference_id={}", who.uuid.replace('-', "")));
    Ok("Pay in your browser. It unlocks here within about 20 minutes.".into())
}

/// Query values arrive percent-encoded, as paths and arguments need.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok())
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The launcher's wording in one language, or nothing for English.
fn words(lang: &str) -> String {
    Json::parse(include_str!("../lang/lang.json"))
        .and_then(|all| all.get(lang).map(Json::dump))
        .unwrap_or_else(|| "{}".into())
}

fn settings_state(installed: Option<u64>) -> Json {
    let s = Settings::load();
    let javas = settings::JAVAS
        .iter()
        .map(|&major| {
            let path = s.java.get(&major).cloned().unwrap_or_default();
            let valid = !path.is_empty() && settings::java_release(std::path::Path::new(&path)) == Some(major);
            object(vec![("major", Json::Num(f64::from(major))), ("path", text(&path)), ("valid", Json::Bool(valid))])
        })
        .collect();
    let folder = profile::home().map(|h| h.join(".rusting").display().to_string()).unwrap_or_default();
    object(vec![
        ("memory", Json::Num(s.memory as f64)),
        ("installed", Json::Num(installed.unwrap_or(8192) as f64)),
        ("args", text(&s.args)),
        ("downloads", Json::Num(s.downloads as f64)),
        ("java", Json::Arr(javas)),
        ("folder", text(&folder)),
        ("language", text(&s.language)),
        ("gpu", Json::Bool(s.gpu)),
        ("threads", Json::Bool(s.threads)),
    ])
}

/// Saves one change and says how it went.
fn change(key: &str, value: &str) -> String {
    let mut s = Settings::load();
    match s.set(key, value).and_then(|()| s.save()) {
        Ok(()) => "Saved".into(),
        Err(e) => e,
    }
}

fn state(app: &App, mc: &str) -> Json {
    let cfg = profile::home().map(|h| Config::load(&h.join(".rusting").join(mc))).ok();
    let mods = thirdparty::ALL
        .iter()
        .filter(|m| !m.library)
        .map(|m| {
            let on = cfg.as_ref().is_some_and(|c| c.mods.get(m.slug) == Some(&true));
            object(vec![
                ("slug", text(m.slug)),
                ("name", text(m.name)),
                ("warning", text(&m.warning.join(" "))),
                ("on", Json::Bool(on)),
            ])
        })
        .collect();
    let worn = profile::home().map(|h| wardrobe(&h.join(".rusting"), mc)).ok();
    let (owned, prices) = {
        let s = app.status();
        let owned = if s.uuid.is_empty() { 0 } else { cosmetics::owned_by(&s.owners, &s.uuid) };
        (owned, s.shop.clone())
    };
    let wearable = modules::ALL
        .iter()
        .enumerate()
        .filter(|(_, m)| is_cosmetic(m))
        .map(|(i, m)| {
            // empty once it can be worn
            let price = match cosmetics::paid_bit(m.id).filter(|bit| owned & (1 << bit) == 0) {
                None => String::new(),
                Some(_) => prices
                    .iter()
                    .find(|(slug, ..)| slug == m.id)
                    .map_or("Not on sale yet".into(), |(_, p, _)| format!("Buy £{}.{:02}", p / 100, p % 100)),
            };
            object(vec![
                ("id", text(m.id)),
                ("name", text(m.name)),
                ("price", text(&price)),
                ("on", Json::Bool(worn.as_ref().is_some_and(|c| c.on[i]))),
            ])
        })
        .collect();
    let themes = theme::ALL
        .iter()
        .map(|t| {
            object(vec![
                ("id", text(t.id)),
                ("name", text(t.name)),
                ("accent", text(&format!("#{:06x}", t.accent))),
                ("second", text(&format!("#{:06x}", t.second))),
                ("base", text(&format!("#{:06x}", t.base))),
            ])
        })
        .collect();
    // one theme for the whole launcher, whichever version is selected
    let chosen = theme::ALL[profile::home().map_or(0, |h| Config::load(&h.join(".rusting")).theme)].id;
    let s = app.status();
    object(vec![
        ("theme", text(chosen)),
        ("themes", Json::Arr(themes)),
        ("versions", Json::Arr(BUILDS.iter().map(|v| text(v)).collect())),
        ("message", text(&s.message)),
        ("link", text(&s.link)),
        ("player", text(&s.player)),
        ("busy", Json::Bool(s.busy)),
        ("playing", Json::Bool(s.playing)),
        ("online", text(&s.online)),
        ("signingIn", Json::Bool(s.signing_in)),
        ("signedIn", Json::Bool(auth::signed_in())),
        ("closing", Json::Bool(app.closing.load(Ordering::SeqCst))),
        ("settings", settings_state(app.installed_memory)),
        ("mods", Json::Arr(mods)),
        ("cosmetics", Json::Arr(wearable)),
    ])
}

struct Request {
    method: String,
    path: String,
    query: BTreeMap<String, String>,
    host: String,
    key: String,
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.take(8192));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query = query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut request = Request { method, path: path.into(), query, host: String::new(), key: String::new() };
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 || header == "\r\n" {
            return Some(request);
        }
        if let Some((name, value)) = header.split_once(':') {
            match name.to_ascii_lowercase().as_str() {
                "host" => request.host = value.trim().into(),
                "x-rusting" => request.key = value.trim().into(),
                _ => {}
            }
        }
    }
}

fn answer(app: &Arc<App>, r: &Request) -> (u16, &'static str, String) {
    const HTML: &str = "text/html; charset=utf-8";
    const JSON: &str = "application/json";
    // a web page that points its own domain at 127.0.0.1 still sends its own name
    if r.host != app.host {
        return (403, HTML, String::new());
    }
    if r.method == "GET" && r.path == "/" {
        let first = r.query.get("k") == Some(&app.open_key) && !app.opened.swap(true, Ordering::SeqCst);
        return if first {
            (200, HTML, PAGE.replace("__KEY__", &app.session_key))
        } else {
            (403, HTML, "Close this tab and open Rusting again.".into())
        };
    }
    if r.key != app.session_key {
        return (403, JSON, "{}".into());
    }
    *app.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    let mc = r.query.get("v").and_then(|v| BUILDS.iter().find(|b| *b == v)).copied().unwrap_or(BUILDS[0]);
    if let Some(at) = position(&r.query) {
        app.status().at = Some(at);
    }
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/api/state") => {}
        ("GET", "/api/lang") => return (200, JSON, words(r.query.get("l").map_or("", String::as_str))),
        ("GET", "/api/preview") => return (200, JSON, preview(r.query.get("id").map_or("", String::as_str))),
        ("POST", "/api/cancel") => app.cancel.store(true, Ordering::SeqCst),
        ("POST", "/api/play") => app.job(move |a| play(a, mc)),
        ("POST", "/api/signin") => app.job(|a| {
            let who = sign_in(a)?;
            let mut s = a.status();
            s.player = who.name;
            s.uuid = who.uuid;
            Ok("Ready".into())
        }),
        ("POST", "/api/signout") => {
            auth::sign_out();
            let mut s = app.status();
            s.player.clear();
            s.uuid.clear();
        }
        ("POST", "/api/cosmetic") => {
            if let Some(id) = r.query.get("id") {
                if let Err(e) = wear(id, r.query.get("on").is_some_and(|v| v == "1")) {
                    app.status().message = e;
                }
            }
        }
        ("POST", "/api/buy") => {
            if let Some(id) = r.query.get("id").cloned() {
                app.job(move |a| buy(a, &id));
            }
        }
        ("POST", "/api/theme") => {
            if let (Some(id), Ok(home)) = (r.query.get("id"), profile::home()) {
                // the launcher keeps the choice; versions already set up follow it now,
                // and new ones pick it up when first played
                let root = home.join(".rusting");
                let installed = BUILDS.iter().map(|v| root.join(v)).filter(|d| d.is_dir());
                let _ = std::fs::create_dir_all(&root);
                for dir in installed.chain([root.clone()]) {
                    let mut cfg = Config::load(&dir);
                    cfg.theme = theme::index_of(id);
                    if let Err(e) = cfg.save() {
                        app.status().message = e.to_string();
                    }
                }
            }
        }
        ("POST", "/api/setting") => {
            if let (Some(key), Some(value)) = (r.query.get("key"), r.query.get("value")) {
                let said = change(key, &decode(value));
                app.status().message = said;
            }
        }
        ("POST", "/api/detect") => {
            let major = r.query.get("major").and_then(|m| m.parse::<u32>().ok());
            if let Some(major) = major.filter(|m| settings::JAVAS.contains(m)) {
                let said = match settings::detect(major) {
                    Some(path) => change(&format!("java{major}"), &path.to_string_lossy()),
                    None => format!("No Java {major} found. Rusting downloads it for you when you play."),
                };
                app.status().message = said;
            }
        }
        ("POST", "/api/purge") => {
            if let Ok(home) = profile::home() {
                let busy = {
                    let s = app.status();
                    s.busy || s.playing
                };
                app.status().message = if busy {
                    "Close the game before clearing the cache".into()
                } else {
                    format!("Cleared {} KB", settings::purge(&home.join(".rusting")) / 1024)
                };
            }
        }
        ("POST", "/api/folder") => {
            if let Ok(home) = profile::home() {
                // a phone's apps keep their folders to themselves, so files are brought in
                if cfg!(target_os = "android") {
                    println!("IMPORT {}", home.join(".rusting").join(mc).display());
                } else {
                    open_folder(&home.join(".rusting"));
                }
            }
        }
        ("POST", "/api/quit") => {
            if !app.status().playing {
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(300));
                    std::process::exit(0);
                });
            }
        }
        ("POST", "/api/mod") => {
            let slug = r.query.get("slug");
            let known = thirdparty::ALL.iter().find(|m| !m.library && Some(m.slug) == slug.map(String::as_str));
            if let (Some(m), Ok(home)) = (known, profile::home()) {
                let dir = home.join(".rusting").join(mc);
                let _ = std::fs::create_dir_all(&dir);
                let mut cfg = Config::load(&dir);
                cfg.mods.insert(m.slug.into(), r.query.get("on").is_some_and(|v| v == "1"));
                if let Err(e) = cfg.save() {
                    app.status().message = e.to_string();
                }
            }
        }
        _ => return (404, JSON, "{}".into()),
    }
    (200, JSON, state(app, mc).dump())
}

fn serve(app: Arc<App>, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Some(request) = read_request(&stream) else { return };
    let (code, kind, body) = answer(&app, &request);
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; \
         connect-src 'self'; frame-ancestors 'none'\r\n\r\n",
        if code == 200 { "OK" } else { "Refused" },
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes()));
}

fn position(query: &BTreeMap<String, String>) -> Option<(i32, i32)> {
    // screens left of or above the main one have negative coordinates
    let read = |k: &str| query.get(k)?.parse::<i32>().ok().filter(|n| (-20_000..=20_000).contains(n));
    Some((read("x")?, read("y")?))
}

/// Browsers that can show a page as a plain window.
fn app_browsers() -> &'static [&'static str] {
    if cfg!(windows) {
        &[
            "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
            "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        ]
    } else {
        &["google-chrome", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"]
    }
}

/// Starts a window with its own browser data, so our size flags apply even if
/// the browser is open already.
fn app_window(url: &str, data: &std::path::Path, extra: &[&str]) -> Option<Child> {
    let app = format!("--app={url}");
    let data = format!("--user-data-dir={}", data.display());
    app_browsers().iter().find_map(|browser| {
        net::quiet(browser)
            .args([app.as_str(), data.as_str(), "--no-first-run", "--no-default-browser-check"])
            .args(extra)
            .spawn()
            .ok()
    })
}

/// A small window over the launcher for Microsoft's sign-in page. Falls back to
/// the usual browser where no suitable one is installed.
pub fn sign_in_window(url: &str, at: Option<(i32, i32)>) -> Option<Child> {
    if std::env::var_os("RUSTING_NO_WINDOW").is_some() {
        return None;
    }
    if cfg!(target_os = "android") {
        println!("SIGNIN {url}");
        return None;
    }
    // a sign-in form has no use for the graphics card
    let mut flags = vec![
        "--window-size=500,700",
        "--disable-gpu",
        "--disable-background-mode",
        "--disable-sync",
        "--hide-crash-restore-bubble",
    ];
    let position = at.map(|(x, y)| format!("--window-position={x},{y}"));
    flags.extend(position.as_deref());
    let window = auth::window_dir().ok().and_then(|dir| {
        // the browser saves where its window was last and would put it back there
        let _ = std::fs::remove_file(dir.join("Default").join("Preferences"));
        app_window(url, &dir, &flags)
    });
    if window.is_none() {
        open_browser(url);
    }
    window
}

fn open_window(url: &str) {
    // the Android app reads this and shows the page itself
    if cfg!(target_os = "android") {
        println!("SHOW {url}");
        return;
    }
    // borderless: no title bar and no browser controls. Edge needs the second flag.
    // no background mode, so the window started after an update gets these flags too
    let flags = ["--kiosk", "--edge-kiosk-type=fullscreen", "--disable-background-mode"];
    let opened = profile::home().ok().and_then(|h| app_window(url, &h.join(".rusting").join("window"), &flags));
    if opened.is_none() {
        open_browser(url);
    }
}

fn open_folder(folder: &std::path::Path) {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if std::env::var_os("RUSTING_NO_WINDOW").is_none() {
        let _ = net::quiet(program).arg(folder).spawn();
    }
}

/// The player's usual browser.
pub fn open_browser(url: &str) {
    if std::env::var_os("RUSTING_NO_WINDOW").is_some() {
        return;
    }
    if cfg!(target_os = "android") {
        println!("BROWSE {url}");
        return;
    }
    let started = if cfg!(windows) {
        net::quiet("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn()
    } else if cfg!(target_os = "macos") {
        net::quiet("open").arg(url).spawn()
    } else {
        net::quiet("xdg-open").arg(url).spawn()
    };
    if started.is_err() {
        println!("Open this address in your browser: {url}");
    }
}

pub fn run() -> Result<(), String> {
    #[cfg(target_os = "android")]
    crate::phone::exit_with_app();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let host = listener.local_addr().map_err(|e| e.to_string())?.to_string();
    let app = Arc::new(App {
        open_key: secret(),
        session_key: secret(),
        host: host.clone(),
        opened: AtomicBool::new(false),
        status: Mutex::new(Status { message: "Ready".into(), ..Status::default() }),
        seen: Mutex::new(Instant::now()),
        cancel: AtomicBool::new(false),
        closing: AtomicBool::new(false),
        installed_memory: game::installed_memory(),
    });
    update::tidy();
    app.job(self_update);
    let url = format!("http://{host}/?k={}", app.open_key);
    if std::env::var_os("RUSTING_NO_WINDOW").is_some() {
        println!("{url}");
    } else {
        let shop = Arc::clone(&app);
    std::thread::spawn(move || loop {
        refresh_shop(&shop);
        std::thread::sleep(Duration::from_secs(60));
    });
    let count = Arc::clone(&app);
    std::thread::spawn(move || loop {
        // not while the game has the computer's attention
        if !count.status().playing {
            let now = online::count().unwrap_or_default();
            count.status().online = now;
        }
        std::thread::sleep(Duration::from_secs(180));
    });
    open_window(&url);
    }

    let watch = Arc::clone(&app);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(20));
        let idle = watch.seen.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
        let working = {
            let s = watch.status();
            s.busy || s.playing
        };
        // the window has been closed; background tabs still poll about once a minute
        // on a phone the app decides, and a sleeping page is not a closed one
        if !cfg!(target_os = "android") && idle > Duration::from_secs(180) && !working {
            std::process::exit(0);
        }
    });
    for stream in listener.incoming().flatten() {
        let app = Arc::clone(&app);
        std::thread::spawn(move || serve(app, stream));
    }
    Ok(())
}
