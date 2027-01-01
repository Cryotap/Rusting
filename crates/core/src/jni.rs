//! The single native entry point behind `dev.rusting.Bridge`.
//!
//! Using direct byte buffers means we need exactly two JNI functions, so there
//! is no binding crate here.

use crate::gear;
use crate::host;
use crate::behave::{self, Behave, Now};
use crate::hud::{Frame, Hud};
use crate::menu::{self, Menu, Page, Screen};
use crate::shield::{self, ModWatch};
use crate::modules as m;
use crate::plugin::{self, ModState, Plugin};
use crate::replay::{self, Recorder, Sample};
use crate::state::Config;
use crate::wire::{Reader, Writer};
use crate::cosmetics;
use crate::model;
use crate::tools::Tools;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

pub const INIT: i32 = 0;
pub const HUD: i32 = 1;
pub const TICK: i32 = 2;
pub const MENU: i32 = 3;
pub const CLICK: i32 = 4;
pub const OPEN: i32 = 5;
/// The schematic blocks near a position.
pub const SCHEMATIC: i32 = 26;
pub const JOINED: i32 = 27;
pub const TRANSLATED: i32 = 28;
pub const PEERS: i32 = 6;
pub const FLUSH: i32 = 8;
pub const INFO: i32 = 9;
pub const AUTH: i32 = 10;
pub const SHADERS: i32 = 11;
pub const SHOP: i32 = 12;
pub const BEHAVE: i32 = 13;
pub const CHAT_IN: i32 = 14;
pub const CHAT_OUT: i32 = 15;
pub const MODEL: i32 = 16;
pub const SKIN: i32 = 17;
pub const HOST: i32 = 18;
pub const ADMIT: i32 = 19;
pub const UNHOST: i32 = 20;
pub const FRIENDS: i32 = 21;
pub const MESSAGES: i32 = 22;
pub const SHARED: i32 = 23;
pub const SCROLL: i32 = 24;
const MAP: i32 = 25;

/// Value of `AUTH` once Mojang has accepted the session.
pub const SIGNED_IN: u8 = 1;

struct Client {
    said_gg: Option<std::time::Instant>,
    third_person: bool,
    dir: PathBuf,
    cfg: Config,
    hud: Hud,
    behave: Behave,
    watch: ModWatch,
    menu: Menu,
    plugins: Vec<Plugin>,
    peers: HashMap<[u8; 16], u16>,
    /// bits the shop server says this player has bought
    owned: u16,
    recorder: Option<Recorder>,
    ghost: Option<Vec<Vec<Sample>>>,
    ghost_at: usize,
    tools: Tools,
    tick: u64,
    auth: u8,
}

/// 32 bytes each: part, glow, colour, normal, then four corners in 1/256 pixels.
fn write_quads(quads: &[model::Quad], out: &mut Writer) {
    for q in quads {
        let [_, r, g, b] = q.rgb.to_be_bytes();
        let n = q.normal.map(|v| (v * 127.0) as i8 as u8);
        let mut record = [0u8; 32];
        record[..8].copy_from_slice(&[q.part, u8::from(q.glow), r, g, b, n[0], n[1], n[2]]);
        for (i, v) in q.corners.iter().flatten().enumerate() {
            record[8 + i * 2..10 + i * 2].copy_from_slice(&((v * 256.0) as i16).to_le_bytes());
        }
        out.raw(&[&record]);
    }
}

static CLIENT: Mutex<Option<Client>> = Mutex::new(None);

impl Client {
    fn new(dir: PathBuf) -> Client {
        Client {
            third_person: false,
            said_gg: None,
            cfg: Config::load(&dir),
            plugins: plugin::load_all(&dir.join("rust-mods")),
            watch: ModWatch::start(&dir),
            dir: dir.clone(),
            hud: Hud::default(),
            behave: Behave::default(),
            menu: {
                let mut menu = Menu::default();
                menu.schem.folder = dir.join("schematics");
                menu
            },
            peers: HashMap::new(),
            owned: 0,
            recorder: None,
            ghost: None,
            ghost_at: 0,
            tools: Tools::load(&dir),
            tick: 0,
            auth: 0,
        }
    }

    fn finish_recording(&mut self) {
        let Some(rec) = self.recorder.take().filter(|r| !r.is_empty()) else {
            return;
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let dir = self.dir.join("replays");
        // "latest" is what playback reads; the stamped copy is the archive
        let _ = rec.save(&dir.join(format!("{stamp}.rrp")));
        let _ = rec.save(&dir.join("latest.rrp"));
    }

    /// What you have switched on and are allowed to wear.
    fn worn(&self) -> u16 {
        cosmetics::mask(&self.cfg.live) & (cosmetics::FREE | self.owned)
    }

    fn on_tick(&mut self, r: &mut Reader, out: &mut Writer) -> Option<()> {
        self.tick += 1;
        let third_person = r.u8()? != 0;
        self.third_person = third_person;
        let count = r.u8()?;
        let mut samples = Vec::new();
        for i in 0..count {
            let id = r.id()?;
            let pos = [r.f64()?, r.f64()?, r.f64()?];
            let yaw = r.f32()?;
            samples.push(Sample { id, pos });
            // entry 0 is always the local player
            let worn = if i == 0 {
                if third_person { self.worn() } else { 0 }
            } else {
                *self.peers.get(&id).unwrap_or(&0)
            };
            cosmetics::emit(worn, pos, yaw, self.tick, out);
        }

        if let Some([x, _, z]) = self.tools.target().filter(|_| self.cfg.live[m::COMMANDS] && self.tick % 6 == 0) {
            if let Some(me) = samples.first() {
                for step in 0..24 {
                    out.particle([x, me.pos[1] - 4.0 + f64::from(step), z], 0x6fe0ff, 1.6);
                }
            }
        }

        if self.cfg.live[m::RECORD] {
            self.recorder.get_or_insert_with(Recorder::default).push(&samples);
        } else {
            self.finish_recording();
        }

        if self.cfg.live[m::PLAYBACK] {
            if self.ghost.is_none() {
                self.ghost = Some(replay::load(&self.dir.join("replays/latest.rrp")).unwrap_or_default());
                self.ghost_at = 0;
            }
            if let Some(ticks) = self.ghost.as_ref().filter(|t| !t.is_empty()) {
                if self.tick % 2 == 0 {
                    for s in &ticks[self.ghost_at % ticks.len()] {
                        for up in [0.2, 1.0, 1.7] {
                            out.particle([s.pos[0], s.pos[1] + up, s.pos[2]], 0x9fd8e0, 0.7);
                        }
                    }
                }
                self.ghost_at += 1;
            }
        } else {
            self.ghost = None;
        }
        Some(())
    }

    /// `.twitch name` shows that channel's chat, `.twitch off` stops.
    fn twitch(&mut self, name: &str) -> String {
        let reply = if name == "off" {
            self.cfg.twitch.clear();
            self.cfg.on[m::TWITCH] = false;
            "Twitch chat is off".to_string()
        } else if let Some(channel) = crate::stream::channel(name) {
            self.cfg.on[m::TWITCH] = true;
            self.cfg.twitch = channel;
            format!("Showing Twitch chat for {}", self.cfg.twitch)
        } else {
            "Type .twitch then a channel name, or .twitch off".to_string()
        };
        self.cfg.refresh();
        let _ = self.cfg.save();
        reply
    }

    /// Asking about translation also switches it on.
    fn translate(&mut self, args: &str) -> String {
        self.cfg.on[m::TRANSLATE] = true;
        self.cfg.refresh();
        let _ = self.cfg.save();
        crate::translate::command(args, &self.cfg.packs())
    }

    fn hiding(&self) -> bool {
        crate::stream::hiding(self.cfg.live[m::STREAMGUARD])
    }

    fn handle(&mut self, op: i32, r: &mut Reader, out: &mut Writer) -> Option<()> {
        // nothing works until the account has been checked
        if self.auth != SIGNED_IN && matches!(op, MAP | SCHEMATIC | HUD | TICK | MODEL | SKIN | INFO | TRANSLATED | BEHAVE | CHAT_IN | CHAT_OUT) {
            return Some(());
        }
        match op {
            AUTH => self.auth = r.u8()?,
            SHADERS => self.menu.shaders = r.u8()?,
            HUD => {
                let mut f = Frame::read(r)?;
                f.third_person = self.third_person;
                f.private = self.hiding();
                let state = ModState { x: f.pos[0], y: f.pos[1], z: f.pos[2], yaw: f.yaw, fps: f.fps };
                let mut extra: Vec<String> = self.plugins.iter().filter_map(|p| p.line(&state)).collect();
                if self.cfg.live[m::COMMANDS] && !f.private {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
                    extra.extend(self.tools.lines(f.pos, f.yaw, now));
                }
                if self.cfg.live[m::SCHEMVIEW] {
                    self.menu.schem.draw(out, &f);
                }
                self.menu.schem.player = (f.pos, f.yaw);
                self.hud.draw(&self.cfg.live, &self.cfg.picks, &f, &extra, out);
            }
            TICK => self.on_tick(r, out)?,
            SCHEMATIC => {
                let centre = [r.i32()?, r.i32()?, r.i32()?];
                self.menu.schem.near(centre, r.i32()?.max(0) as usize, out);
            }
            JOINED => {
                self.cfg.joined();
                self.menu.schem.leave();
            }
            TRANSLATED => {
                for line in crate::translate::take().iter().take(8) {
                    out.raw(&[&(line.len() as u16).to_le_bytes(), line.as_bytes()]);
                }
            }
            MAP => self.hud.map.read(r)?,
            MENU => {
                let (w, h, mx, my) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
                let ms = r.u64()?;
                let in_world = r.u8()? != 0;
                let screen = Screen { w, h, mouse: (mx, my), ms, in_world };
                self.watch.poll();
                self.menu.mod_changes.clone_from(&self.watch.changes);
                self.menu.hide = self.hiding();
                self.menu.draw(&self.cfg, self.auth, screen, out);
            }
            CLICK => {
                let (x, y) = (r.i32()?, r.i32()?);
                let in_world = r.u8()? != 0;
                let (action, changed) = self.menu.click(&mut self.cfg, x, y, in_world);
                if action == Some(menu::APPROVE_MODS) {
                    self.watch.approve();
                    return Some(());
                }
                if changed {
                    let _ = self.cfg.save();
                }
                if let Some(a) = action {
                    out.action(a);
                }
            }
            OPEN => {
                self.menu.page = match r.u8()? {
                    0 => Page::Title,
                    1 => Page::Settings,
                    2 => Page::Friends,
                    _ => Page::Chat,
                }
            }
            PEERS => {
                self.peers.clear();
                for _ in 0..r.u8()? {
                    let id = r.id()?;
                    self.peers.insert(id, r.u16()?);
                }
            }
            MODEL => {
                let mask = r.u16()?;
                write_quads(&model::build(mask, r.f32()?), out);
            }
            SKIN => {
                let slim = r.u8()? != 0;
                write_quads(&model::skin_layers(r.take(64 * 64 * 4)?, slim), out);
            }
            FLUSH => {
                self.finish_recording();
                self.ghost = None;
                let chronicle = &mut self.hud.extras.chronicle;
                // a full or read-only disk loses the diary entry, nothing else
                let _ = chronicle.save(&self.dir.join("chronicle"));
                self.hud.extras.leave_world();
                self.hud.info.leave_world();
            }
            BEHAVE => {
                let now = Now {
                    ms: r.u64()?,
                    focused: r.u8()? != 0,
                    menu: r.u8()? != 0,
                    in_world: r.u8()? != 0,
                    pose: [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?],
                    fps: r.i32()?,
                    health: r.f32()?,
                    gliding: r.u8()? != 0,
                    riding: r.u8()? != 0,
                };
                let w = self.behave.settings(&self.cfg.live, &now);
                out.raw(&[&w.fps_cap.to_le_bytes()]);
                let flags = [w.shorter_view, w.fewer_particles, w.no_clouds, w.mute_all, w.mute_weather, w.mute_music, w.third_person];
                out.raw(&[&flags.map(u8::from)]);
            }
            CHAT_IN => {
                let (key, line, me) = (r.str()?, r.str()?, r.str()?);
                let (hide, ping) = self.behave.incoming(&self.cfg.live, &self.cfg.blocked_words, key, line, me);
                out.raw(&[&[u8::from(hide), u8::from(ping)]]);
                let clicks = r.str()?;
                let on = &self.cfg.live;
                let warning = if hide {
                    None
                } else if let Some(action) = shield::hidden_action(clicks).filter(|_| on[m::CLICKWARN]) {
                    Some(action)
                } else if on[m::LINKWARN] && shield::scam_link(line) {
                    Some("That link looks like a scam. Do not open it.".to_string())
                } else if on[m::SCAMWARN] && shield::scam_talk(line) {
                    Some("Careful: never share your password or token, or run code for anyone.".to_string())
                } else {
                    None
                };
                let warning = warning.unwrap_or_default();
                if !hide && on[m::TRANSLATE] && (key.is_empty() || key == "system") {
                    crate::translate::offer(line, me, &self.cfg.packs());
                }
                out.raw(&[&(warning.len() as u16).to_le_bytes(), warning.as_bytes()]);
                // once a minute at most, and only for lines the server itself sent
                let recently = self.said_gg.is_some_and(|at| at.elapsed().as_secs() < 60);
                let gg = self.cfg.live[m::AUTOGG] && key == "system" && !recently && behave::game_over(line);
                if gg {
                    self.said_gg = Some(std::time::Instant::now());
                }
                out.raw(&[&[u8::from(gg)]]);
            }
            CHAT_OUT => {
                let command = r.u8()? != 0;
                let text = r.str()?;
                let pos = [r.f64()?, r.f64()?, r.f64()?];
                let in_world = r.u8()? != 0;
                let ms = r.u64()?;
                // commands arrive without their slash
                let full = if command { format!("/{text}") } else { text.to_string() };
                let reply = match text.strip_prefix(".twitch").filter(|_| !command) {
                    Some(name) if name.is_empty() || name.starts_with(' ') => self.twitch(name.trim()),
                    _ if !command && (text == ".translate" || text.starts_with(".translate ")) => self.translate(&text[10..]),
                    _ => (!command && self.cfg.live[m::COMMANDS])
                        .then(|| self.tools.run(text, pos, ms, &self.dir))
                        .flatten()
                        .unwrap_or_default(),
                };
                // something we answer ourselves is never sent, so it needs no guarding
                let held = if reply.is_empty() { self.behave.guard(&self.cfg.live, &full, pos, in_world, ms) } else { None };
                let expand = !command && self.cfg.live[m::SHORTHAND];
                let sent = if expand { behave::expand(text) } else { text.to_string() };
                for part in [held.unwrap_or(""), sent.as_str(), reply.as_str()] {
                    out.raw(&[&(part.len() as u16).to_le_bytes(), part.as_bytes()]);
                }
            }
            SHOP => {
                self.owned = r.u16()?;
                self.menu.owned = self.owned;
                self.menu.prices.clear();
                for _ in 0..r.u8()? {
                    let slug = r.str()?.to_string();
                    self.menu.prices.push((slug, r.i32()?));
                }
            }
            INFO => {
                // flags Java needs, then what to hide in the skin
                let guards = [m::TOOLSAVER, m::PETGUARD, m::VILLAGERGUARD, m::CROPGUARD, m::CHESTGUARD]
                    .iter()
                    .enumerate()
                    .fold(0u8, |bits, (i, &id)| bits | u8::from(self.cfg.live[id]) << i);
                out.raw(&[&[
                    u8::from(self.cfg.live[m::LAYERS]),
                    u8::from(self.cfg.live[m::SKIN]),
                    u8::from(self.cfg.live[m::ZOOM]),
                    u8::from(self.cfg.live[m::NOHURT]),
                    u8::from(self.cfg.live[m::SHARE]),
                    guards,
                    u8::from(self.cfg.live[m::BORDERLESS]),
                    u8::from(self.cfg.live[m::SPRINT]),
                    u8::from(self.cfg.live[m::CROSSHAIR]),
                    u8::from(self.cfg.live[m::SEARCH]),
                    u8::from(self.cfg.live[m::MINIMAP]),
                    u8::from(self.cfg.live[m::TARGET] || self.cfg.live[m::MOBHEALTH]),
                    u8::from(self.cfg.live[m::FASTPLACE]),
                    u8::from(self.cfg.live[m::BRIDGE]),
                    u8::from(self.cfg.live[m::REACH]),
                    u8::from(self.cfg.live[m::TIRELESS]),
                    u8::from(self.cfg.live[m::XRAY]),
                    u8::from(self.cfg.live[m::AIM]),
                    u8::from(self.cfg.live[m::SCHEMVIEW]),
                    u8::from(self.cfg.live[m::SCHEMBUILD]),
                    u8::from(self.cfg.live[m::PEEK]),
                ]]);
                out.raw(&[&self.worn().to_le_bytes()]);
                let channel = if self.cfg.live[m::TWITCH] { self.cfg.twitch.as_str() } else { "" };
                out.raw(&[&[u8::from(self.hiding()), channel.len() as u8], channel.as_bytes()]);
                let picks = &self.cfg.picks;
                out.raw(&[&[
                    u8::from(self.cfg.live[m::CONTROLLER]),
                    picks[gear::PAD_SPEED],
                    picks[gear::PAD_DEAD],
                    picks[gear::PAD_INVERT],
                    picks[gear::PAD_GYRO],
                ]]);
            }
            HOST => {
                if r.u8()? != 0 {
                    let (version, own) = (r.str()?, r.str()?);
                    let port = u16::try_from(r.i32()?).ok()?;
                    let internet = r.u8()? != 0;
                    self.invite(version, own, port, internet);
                }
                // an answer from the router arrives some ticks later
                let (note, code) = ANSWER.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
                for part in [note, code] {
                    out.raw(&[&(part.len() as u16).to_le_bytes(), part.as_bytes()]);
                }
            }
            ADMIT => {
                let (own, player) = (r.str()?, r.str()?);
                let authenticated = r.u8()? != 0;
                let root = self.dir.parent().unwrap_or(&self.dir);
                out.raw(&[&[u8::from(host::admit(root, own, player, authenticated))]]);
            }
            UNHOST => unhost(),
            SHARED => self.cfg.lock(r.u8()? != 0),
            SCROLL => {
                if r.u8()? == 0 {
                    self.menu.wheel(r.i32()?);
                } else {
                    let (x, y) = (r.i32()?, r.i32()?);
                    self.menu.drag(x, y);
                }
            }
            MESSAGES => {
                self.menu.chat = crate::chat::Chat::read(r)?;
                // Java marks things read only while the page is up
                out.raw(&[&[u8::from(self.menu.page == Page::Chat)]]);
            }
            FRIENDS => {
                self.menu.friends = menu::Friends::read(r)?;
            }
            _ => return None,
        }
        Some(())
    }

    fn invite(&mut self, version: &str, own: &str, port: u16, internet: bool) {
        let Some(own) = host::plain_id(own) else { return };
        let version = version.to_string();
        let make = move |address| host::Invite { version, host: own, address, port }.code();
        if !internet {
            return match host::local_address() {
                Some(ip) => answer("Invite copied, for friends on your network. It contains your local address.", make(ip)),
                None => answer("This computer has no network address.", String::new()),
            };
        }
        answer("Asking your router to open the port...", String::new());
        let started = CLOSINGS.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            let Some(router) = host::Router::find() else {
                return answer("No UPnP reply from your router. Turn off any VPN.", String::new());
            };
            match router.open(port) {
                Ok(_) if CLOSINGS.load(Ordering::SeqCst) != started => router.close(port),
                Ok(ip) => {
                    *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some((router, port));
                    answer("Invite copied. It contains your IP address, so send it only to your friend.", make(ip));
                }
                Err(why) => answer(&format!("Could not open to the internet: {why}."), String::new()),
            }
        });
    }
}

/// Goes up when a world closes, so a late answer from the router is undone.
static CLOSINGS: AtomicU32 = AtomicU32::new(0);
/// What to tell the host next, and the invite to copy with it.
static ANSWER: Mutex<Option<(String, String)>> = Mutex::new(None);
/// The port we asked the router to open, so it can be closed again.
static OPENED: Mutex<Option<(host::Router, u16)>> = Mutex::new(None);

fn answer(note: &str, code: String) {
    *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) = Some((note.to_string(), code));
}

fn unhost() {
    CLOSINGS.fetch_add(1, Ordering::SeqCst);
    if let Some((router, port)) = OPENED.lock().unwrap_or_else(|e| e.into_inner()).take() {
        router.close(port);
    }
}

/// Safe front door, shared by JNI and the tests.
pub fn dispatch(op: i32, input: &[u8], output: &mut [u8]) -> i32 {
    let run = std::panic::AssertUnwindSafe(|| {
        let mut guard = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = Reader::new(input);
        let mut out = Writer::new(output);
        if op == INIT {
            *guard = Some(Client::new(PathBuf::from(r.str()?)));
        } else {
            guard.as_mut()?.handle(op, &mut r, &mut out)?;
        }
        Some(out.len() as i32)
    });
    std::panic::catch_unwind(run).ok().flatten().unwrap_or(-1)
}

type Env = *const *const *const c_void;
type Address = unsafe extern "system" fn(Env, *mut c_void) -> *mut u8;
type Capacity = unsafe extern "system" fn(Env, *mut c_void) -> i64;

// slots in the JNI function table, fixed by the specification
const GET_DIRECT_BUFFER_ADDRESS: usize = 230;
const GET_DIRECT_BUFFER_CAPACITY: usize = 231;

/// # Safety
/// Only the JVM calls this, with a valid environment and two direct buffers.
#[no_mangle]
pub unsafe extern "system" fn Java_dev_rusting_Bridge_call(
    env: Env,
    _class: *mut c_void,
    op: i32,
    input: *mut c_void,
    input_len: i32,
    output: *mut c_void,
) -> i32 {
    let table = *env;
    let address: Address = std::mem::transmute(*table.add(GET_DIRECT_BUFFER_ADDRESS));
    let capacity: Capacity = std::mem::transmute(*table.add(GET_DIRECT_BUFFER_CAPACITY));

    let (src, dst) = (address(env, input), address(env, output));
    let (src_cap, dst_cap) = (capacity(env, input), capacity(env, output));
    if src.is_null() || dst.is_null() || input_len < 0 || i64::from(input_len) > src_cap || dst_cap < 0 {
        return -1;
    }
    let input = std::slice::from_raw_parts(src, input_len as usize);
    let output = std::slice::from_raw_parts_mut(dst, dst_cap as usize);
    dispatch(op, input, output)
}
