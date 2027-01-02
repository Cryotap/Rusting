//! Title, sign-in and settings screens, laid out in GUI pixels.

use crate::chat;
use crate::gear;
use crate::theme::{self, accent};
use crate::cosmetics;
use crate::figure;
use crate::jni::SIGNED_IN;
use crate::modules::{self, Tab};
use crate::schematic;
use crate::state::Config;
use crate::thirdparty;
use crate::wire::Writer;

pub(crate) const INK: u32 = 0xfff4_efea;
pub(crate) const MUTED: u32 = 0xff9c_9089;
pub(crate) const FAINT: u32 = 0xff62_5853;
const WARN: u32 = 0xffff_6464;
pub(crate) const GLASS: u32 = 0x14ff_ffff;
pub(crate) const GLASS_HOT: u32 = 0x2aff_ffff;

pub const OPEN_SINGLEPLAYER: u8 = 1;
pub const OPEN_MULTIPLAYER: u8 = 2;
pub const OPEN_OPTIONS: u8 = 3;
pub const QUIT: u8 = 4;
pub const CLOSE: u8 = 5;
pub const RETRY_SIGN_IN: u8 = 6;
pub const TOGGLE_SHADERS: u8 = 7;
/// Plus the index into `cosmetics::PAID`.
pub const BUY: u8 = 16;
/// Handled inside the core; Java never sees it.
pub const APPROVE_MODS: u8 = 8;

/// Button codes for the friends page; the rows add their index.
pub const TOGGLE_OPEN: u8 = 42;
pub const ALLOW: u8 = 48;
pub const JOIN: u8 = 64;
pub const REMOVE: u8 = 80;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Title,
    Settings,
    Friends,
    Chat,
    Schematics,
}

#[derive(Default)]
pub struct Friend {
    pub name: String,
    pub online: bool,
    /// may join our world
    pub allowed: bool,
    /// they have swapped codes with us, so status can be seen
    pub linked: bool,
    pub world: String,
    /// 8 by 8 RGB
    pub face: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Friends {
    pub open: bool,
    pub note: String,
    pub list: Vec<Friend>,
}

impl Friends {
    pub fn read(r: &mut crate::wire::Reader) -> Option<Friends> {
        let mut out = Friends { open: r.u8()? != 0, note: r.str()?.to_string(), list: Vec::new() };
        for _ in 0..r.u8()?.min(16) {
            let name = r.str()?.to_string();
            let flags = r.u8()?;
            let (world, _) = (r.str()?.to_string(), r.str()?);
            let face = if flags & 8 != 0 { Some(r.take(192)?.to_vec()) } else { None };
            let (online, allowed, linked) = (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
            out.list.push(Friend { name, online, allowed, linked, world, face });
        }
        Some(out)
    }
}

pub struct Screen {
    pub w: i32,
    pub h: i32,
    pub mouse: (i32, i32),
    pub ms: u64,
    pub in_world: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Section {
    Own(Tab),
    Mods,
}

#[derive(Clone, Copy)]
pub(crate) enum Hit {
    Action(u8),
    Settings(Section),
    Home,
    Friends,
    Chat,
    Gear(usize),
    Module(usize),
    Extern(usize),
    Buy(usize),
    Theme(usize),
    /// step one of the `gear` choices on
    Cycle(usize),
    Schematics,
    Schematic(Plan),
    /// the scroll bar
    Bar,
}

#[derive(Clone, Copy)]
pub(crate) enum Plan {
    Load(usize),
    /// axis and blocks
    Move(usize, i32),
    Here,
    Clear,
}

struct Button {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hit: Hit,
}

/// 9x9 bitmaps, one row per entry, high bit on the left.
pub(crate) type Icon = [u16; 9];
const PLAN: Icon = [0x1ff, 0x111, 0x111, 0x1ff, 0x111, 0x111, 0x1ff, 0, 0];
const GRID: Icon = [0, 0x0ee, 0x0ee, 0x0ee, 0, 0x0ee, 0x0ee, 0x0ee, 0];
const HAT: Icon = [0, 0x07c, 0x07c, 0x07c, 0x07c, 0x07c, 0x1ff, 0, 0];
const PLAY: Icon = [0x040, 0x060, 0x070, 0x078, 0x07c, 0x078, 0x070, 0x060, 0x040];
const GEAR: Icon = [0x010, 0x0ba, 0x07c, 0x0c6, 0x1c7, 0x0c6, 0x07c, 0x0ba, 0x010];
const POWER: Icon = [0x010, 0x010, 0x054, 0x092, 0x111, 0x101, 0x082, 0x044, 0x038];
pub(crate) const BACK: Icon = [0, 0x020, 0x040, 0x080, 0x1ff, 0x080, 0x040, 0x020, 0];
const PEOPLE: Icon = [0, 0x0c6, 0x1ef, 0x0c6, 0, 0x0ee, 0x1ff, 0x1ff, 0];
const BUBBLE: Icon = [0x0fe, 0x1ff, 0x1ff, 0x1ff, 0x1ff, 0x0fe, 0x030, 0x040, 0];
const RETRY: Icon = [0, 0x07a, 0x086, 0x10e, 0x100, 0x101, 0x082, 0x07c, 0];

pub struct Menu {
    pub page: Page,
    pub friends: Friends,
    pub chat: chat::Chat,
    pub schem: schematic::Work,
    /// streaming software is open, so friends are not named
    pub hide: bool,
    /// how far down the settings list has been scrolled
    scroll: i32,
    /// how far it can go, and the bar's track as (x, top, height)
    reach: i32,
    track: (i32, i32, i32),
    dragging: bool,
    /// the title page is drawn larger on a phone, so clicks must be scaled back
    zoomed: bool,
    /// the friend whose settings are showing
    settings_of: Option<usize>,
    /// 0 off, 1 on, 2 Iris not installed
    pub shaders: u8,
    pub owned: u16,
    /// (cosmetic, pence) as listed by the shop server
    pub prices: Vec<(String, i32)>,
    opened_checkout: bool,
    pub mod_changes: Vec<String>,
    section: Section,
    buttons: Vec<Button>,
    /// what the pointer last rested on, for the picture: cosmetic bit and raised skin
    looking: Option<(u16, bool)>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            page: Page::Title,
            friends: Friends::default(),
            chat: chat::Chat::default(),
            schem: schematic::Work::default(),
            hide: false,
            scroll: 0,
            reach: 0,
            track: (0, 0, 0),
            dragging: false,
            zoomed: false,
            settings_of: None,
            shaders: 2,
            owned: 0,
            prices: Vec::new(),
            opened_checkout: false,
            mod_changes: Vec::new(),
            section: Section::Own(Tab::Hud),
            looking: None,
            buttons: Vec::new(),
        }
    }
}

/// A length on the screen in the units of a page drawn half as large again.
fn unzoomed(length: i32) -> i32 {
    (length * 2 + 2) / 3
}

/// Rectangle with the corner pixels knocked off.
pub(crate) fn pill(out: &mut Writer, x: i32, y: i32, w: i32, h: i32, argb: u32) {
    out.rect(x + 2, y, w - 4, 1, argb);
    out.rect(x + 1, y + 1, w - 2, 1, argb);
    out.rect(x, y + 2, w, h - 4, argb);
    out.rect(x + 1, y + h - 2, w - 2, 1, argb);
    out.rect(x + 2, y + h - 1, w - 4, 1, argb);
}

pub(crate) fn icon(out: &mut Writer, shape: &Icon, x: i32, y: i32, argb: u32) {
    for (row, bits) in shape.iter().enumerate() {
        for col in 0..9 {
            if bits & (0x100 >> col) != 0 {
                out.rect(x + col, y + row as i32, 1, 1, argb);
            }
        }
    }
}

impl Menu {
    pub fn draw(&mut self, cfg: &Config, auth: u8, s: Screen, out: &mut Writer) {
        self.buttons.clear();
        // the title page is small for a thumb
        self.zoomed = cfg!(target_os = "android") && auth == SIGNED_IN && self.page == Page::Title;
        let s = if self.zoomed {
            out.zoom(150);
            Screen { w: unzoomed(s.w), h: unzoomed(s.h), mouse: (s.mouse.0 * 2 / 3, s.mouse.1 * 2 / 3), ..s }
        } else {
            s
        };
        if s.in_world {
            out.rect(0, 0, s.w, s.h, 0xd80c_0a09);
        } else {
            background(s.w, s.h, s.ms, out);
        }
        if auth != SIGNED_IN {
            self.sign_in(auth, &s, out);
        } else if self.page == Page::Title {
            self.title(&s, out);
            if cfg.live[modules::MODWATCH] && !self.mod_changes.is_empty() {
                let note = format!("{} mod file(s) changed: see Safety", self.mod_changes.len());
                out.text(s.w / 2, 8, WARN, true, &note);
            }
        } else if self.page == Page::Friends {
            self.friends_page(&s, out);
        } else if self.page == Page::Chat {
            self.chat_page(&s, out);
        } else if self.page == Page::Schematics {
            self.schematics_page(cfg, &s, out);
        } else {
            self.settings(cfg, &s, out);
        }
    }

    /// Records the clickable area and says whether the mouse is over it.
    pub(crate) fn area(&mut self, mouse: (i32, i32), x: i32, y: i32, w: i32, h: i32, hit: Hit) -> bool {
        self.buttons.push(Button { x, y, w, h, hit });
        mouse.0 >= x && mouse.0 < x + w && mouse.1 >= y && mouse.1 < y + h
    }

    fn text_button(&mut self, out: &mut Writer, s: &Screen, y: i32, label: &str, hit: Hit) {
        let x = s.w / 2 - 56;
        let hot = self.area(s.mouse, x, y, 112, 18, hit);
        pill(out, x, y, 112, 18, if hot { GLASS_HOT } else { GLASS });
        if hot {
            out.rect(x + 46, y + 16, 20, 1, accent());
        }
        out.text(s.w / 2, y + 5, if hot { INK } else { 0xffd2_c9c2 }, true, label);
    }

    /// A row of small round buttons; the name appears under the hovered one.
    fn icon_row(&mut self, out: &mut Writer, s: &Screen, y: i32, items: &[(&Icon, &str, Hit)]) {
        let step = 24;
        let left = s.w / 2 - (items.len() as i32 * step - 6) / 2;
        for (i, (shape, label, hit)) in items.iter().enumerate() {
            let x = left + i as i32 * step;
            let hot = self.area(s.mouse, x, y, 18, 18, *hit);
            pill(out, x, y, 18, 18, if hot { GLASS_HOT } else { GLASS });
            icon(out, shape, x + 5, y + 5, if hot { accent() } else { MUTED });
            if hot {
                out.text(x + 9, y + 23, MUTED, true, label);
            }
        }
    }

    fn title(&mut self, s: &Screen, out: &mut Writer) {
        let top = (s.h / 2 - 68).max(10);
        wordmark(s.w / 2, top, out);
        // a phone has no key to close the menu with
        if s.in_world && cfg!(target_os = "android") {
            let hot = self.area(s.mouse, 8, 8, 18, 18, Hit::Home);
            pill(out, 8, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
            icon(out, &BACK, 13, 13, if hot { accent() } else { MUTED });
        }
        self.text_button(out, s, top + 46, "Singleplayer", Hit::Action(OPEN_SINGLEPLAYER));
        self.text_button(out, s, top + 68, "Multiplayer", Hit::Action(OPEN_MULTIPLAYER));
        self.icon_row(out, s, top + 96, &[
            (&GRID, "Mods", Hit::Settings(Section::Own(Tab::Hud))),
            (&HAT, "Cosmetics", Hit::Settings(Section::Own(Tab::Cosmetics))),
            (&PLAY, "Replay", Hit::Settings(Section::Own(Tab::Replay))),
            (&PEOPLE, "Friends", Hit::Friends),
            (&GEAR, "Options", Hit::Action(OPEN_OPTIONS)),
            (&POWER, "Quit", Hit::Action(QUIT)),
        ]);
        let left = s.w - 8 - theme::ALL.len() as i32 * 12;
        for (i, t) in theme::ALL.iter().enumerate() {
            let x = left + i as i32 * 12;
            let hot = self.area(s.mouse, x, 18, 10, 10, Hit::Theme(i));
            if hot || theme::current().id == t.id {
                pill(out, x - 1, 17, 12, 12, INK);
            }
            pill(out, x, 18, 10, 10, 0xff00_0000 | t.accent);
        }
        out.text(s.w / 2, s.h - 20, FAINT, true, "Not an official Minecraft product.");
        out.text(s.w / 2, s.h - 10, FAINT, true, "Not approved by or associated with Mojang or Microsoft.");
    }

    pub(crate) fn chip(&mut self, out: &mut Writer, s: &Screen, x: i32, y: i32, w: i32, label: &str, lit: bool, code: u8) {
        let hot = self.area(s.mouse, x, y, w, 14, Hit::Action(code));
        pill(out, x, y, w, 14, if hot { GLASS_HOT } else { GLASS });
        out.text(x + w / 2, y + 3, if lit { accent() } else if hot { INK } else { MUTED }, true, label);
    }

    fn friends_page(&mut self, s: &Screen, out: &mut Writer) {
        let hot = self.area(s.mouse, 8, 8, 18, 18, Hit::Home);
        pill(out, 8, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &BACK, 13, 13, if hot { accent() } else { MUTED });
        out.text(s.w / 2, 13, INK, true, "Friends");
        let cx = s.w - 26;
        let hot = self.area(s.mouse, cx, 8, 18, 18, Hit::Chat);
        pill(out, cx, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &BUBBLE, cx + 5, 13, if hot { accent() } else { MUTED });

        // taken out while drawing so the rows can be read and buttons added
        let friends = std::mem::take(&mut self.friends);
        if s.in_world {
            let label = if friends.open { "Joinable: on" } else { "Joinable: off" };
            self.chip(out, s, s.w / 2 - 52, 30, 104, label, friends.open, TOGGLE_OPEN);
        }
        let note = if self.hide { "Names are hidden while you stream" } else { friends.note.as_str() };
        let lines = wrap(note, ((s.w - 16) / 6).max(1) as usize);
        for (i, line) in lines.iter().enumerate() {
            out.text(s.w / 2, 49 + i as i32 * 10, MUTED, true, line);
        }
        // everything below moves down when the note needs more than one line
        let extra = lines.len().saturating_sub(1) as i32 * 10;
        let below = self.add_friend(s, out, 60 + extra);
        if friends.list.is_empty() {
            out.text(s.w / 2, below + 8, MUTED, true, "No friends yet.");
        }

        let columns = if friends.list.len() > 4 && s.w >= 420 { 2 } else { 1 };
        let width = ((s.w - 20) / columns - 6).min(230);
        let left = s.w / 2 - (columns * (width + 6) - 6) / 2;
        let mut bottom = [below; 2];
        for (i, friend) in friends.list.iter().enumerate() {
            let column = i % columns as usize;
            let (x, y) = (left + column as i32 * (width + 6), bottom[column]);
            let expanded = self.settings_of == Some(i);
            let height = if expanded { 40 } else { 22 };
            if y + height > s.h {
                break;
            }
            bottom[column] += height + 2;
            let n = i as u8;
            // the head and the world name both join
            let hot = friend.online && self.area(s.mouse, x, y, width, 22, Hit::Action(JOIN + n));
            pill(out, x, y, width, height, if hot { GLASS_HOT } else { GLASS });
            out.rect(x + 4, y + 9, 4, 4, if friend.online { 0xff4a_d66d } else { 0xff6b_6b6b });
            let name = if self.hide { format!("Friend {}", i + 1) } else { friend.name.clone() };
            match friend.face.as_ref().filter(|_| !self.hide) {
                Some(face) => {
                    for (p, rgb) in face.chunks_exact(3).enumerate() {
                        let colour = 0xff00_0000 | u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2]);
                        out.rect(x + 12 + (p as i32 % 8) * 2, y + 3 + (p as i32 / 8) * 2, 2, 2, colour);
                    }
                }
                None => out.rect(x + 12, y + 3, 16, 16, 0xff3d_3531),
            }
            out.text(x + 32, y + 3, if friend.online { INK } else { MUTED }, false, &name);
            let room = ((width - 36) / 6).max(0) as usize;
            let line = if friend.online {
                if self.hide { "Hidden".to_string() } else { friend.world.clone() }
            } else if friend.linked {
                "Not joinable".to_string()
            } else {
                "Add them by name".to_string()
            };
            let line: String = line.chars().take(room).collect();
            out.text(x + 32, y + 13, if hot { accent() } else { FAINT }, false, &line);
            // after the name, so it wins over joining where they overlap
            let gx = x + 36 + name.len() as i32 * 6;
            let over = self.area(s.mouse, gx, y + 1, 11, 11, Hit::Gear(i));
            icon(out, &GEAR, gx + 1, y + 2, if over || expanded { accent() } else { MUTED });
            if expanded {
                let label = if friend.allowed { "Can join: yes" } else { "Can join: no" };
                self.chip(out, s, x + 32, y + 23, 90, label, friend.allowed, ALLOW + n);
                self.chip(out, s, x + 126, y + 23, 44, "Remove", false, REMOVE + n);
            }
        }
        self.friends = friends;
    }

    fn schematics_page(&mut self, cfg: &Config, s: &Screen, out: &mut Writer) {
        let hot = self.area(s.mouse, 8, 8, 18, 18, Hit::Settings(Section::Own(Tab::Tweaks)));
        pill(out, 8, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &BACK, 13, 13, if hot { accent() } else { MUTED });
        out.text(s.w / 2, 13, INK, true, "Schematics");

        let mid = s.w / 2;
        let button = |menu: &mut Menu, out: &mut Writer, x: i32, y: i32, w: i32, label: &str, lit: bool, hit: Hit| {
            let hot = menu.area(s.mouse, x, y, w, 14, hit);
            pill(out, x, y, w, 14, if hot { GLASS_HOT } else { GLASS });
            out.text(x + w / 2, y + 3, if lit { accent() } else if hot { INK } else { MUTED }, true, label);
        };
        let view = cfg.on[modules::SCHEMVIEW];
        let build = cfg.on[modules::SCHEMBUILD];
        button(self, out, mid - 108, 30, 104, if view { "View: on" } else { "View: off" }, view, Hit::Module(modules::SCHEMVIEW));
        button(self, out, mid + 4, 30, 104, if build { "Build: on" } else { "Build: off" }, build, Hit::Module(modules::SCHEMBUILD));
        out.text(mid, 48, WARN, true, "Building is banned on almost all servers");

        let moves = [("X-", 0, -1), ("X+", 0, 1), ("Y-", 1, -1), ("Y+", 1, 1), ("Z-", 2, -1), ("Z+", 2, 1)];
        for (i, (label, axis, by)) in moves.into_iter().enumerate() {
            button(self, out, mid - 112 + i as i32 * 22, 60, 20, label, false, Hit::Schematic(Plan::Move(axis, by)));
        }
        button(self, out, mid + 22, 60, 52, "To me", false, Hit::Schematic(Plan::Here));
        button(self, out, mid + 76, 60, 36, "Clear", false, Hit::Schematic(Plan::Clear));

        let status = match (&self.schem.loaded, self.schem.origin) {
            (Some((_, plan)), Some(at)) => {
                let [w, h, l] = plan.size;
                format!("{w}x{h}x{l}, {} blocks, at {} {} {}", plan.cells.len(), at[0], at[1], at[2])
            }
            (Some(_), None) => "Press To me to place it".to_string(),
            _ if !self.schem.note.is_empty() => self.schem.note.clone(),
            _ => "Pick a file from your schematics folder".to_string(),
        };
        out.text(mid, 78, MUTED, true, &status);

        let files = std::mem::take(&mut self.schem.files);
        if files.is_empty() {
            out.text(mid, 96, FAINT, true, "Put .litematic or .schem files in the");
            out.text(mid, 106, FAINT, true, "schematics folder of your game folder");
        }
        let top = 90;
        let room = ((s.h - top - 6) / 16).max(1) as usize;
        self.reach = files.len().saturating_sub(room) as i32 * 16;
        self.scroll = self.scroll.clamp(0, self.reach);
        let width = (s.w - 40).min(230);
        for (row, (i, name)) in files.iter().enumerate().skip(self.scroll as usize / 16).take(room).enumerate() {
            let shown: String = name.chars().take((width / 6 - 2).max(1) as usize).collect();
            let lit = self.schem.loaded.as_ref().is_some_and(|(n, _)| n == name);
            button(self, out, mid - width / 2, top + row as i32 * 16, width, &shown, lit, Hit::Schematic(Plan::Load(i)));
        }
        self.schem.files = files;
    }

    fn sign_in(&mut self, auth: u8, s: &Screen, out: &mut Writer) {
        let top = (s.h / 2 - 68).max(10);
        wordmark(s.w / 2, top, out);
        if auth == 0 {
            out.text(s.w / 2, top + 56, MUTED, true, "Checking your Minecraft account...");
            self.icon_row(out, s, top + 82, &[(&POWER, "Quit", Hit::Action(QUIT))]);
        } else {
            out.text(s.w / 2, top + 50, INK, true, "Official account required");
            out.text(s.w / 2, top + 63, MUTED, true, "Sign in through the Minecraft Launcher");
            self.icon_row(out, s, top + 82, &[
                (&RETRY, "Try again", Hit::Action(RETRY_SIGN_IN)),
                (&POWER, "Quit", Hit::Action(QUIT)),
            ]);
        }
    }

    fn settings(&mut self, cfg: &Config, s: &Screen, out: &mut Writer) {
        // the cosmetics page keeps room for a picture beside its two columns
        let shot = if self.section == Section::Own(Tab::Cosmetics) { (s.w / 4).clamp(90, 150) } else { 0 };
        let column = ((s.w - 40 - shot) / 2).min(160);
        let left = s.w / 2 - column - 6 - if shot > 0 { (shot + 8) / 2 } else { 0 };

        let hot = self.area(s.mouse, 8, 8, 18, 18, Hit::Home);
        pill(out, 8, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &BACK, 13, 13, if hot { accent() } else { MUTED });

        let px = s.w - 48;
        let hot = self.area(s.mouse, px, 8, 18, 18, Hit::Schematics);
        pill(out, px, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &PLAN, px + 5, 13, if hot { accent() } else { MUTED });
        if hot {
            out.text(px + 9, 29, MUTED, true, "Schematics");
        }

        let fx = s.w - 26;
        let hot = self.area(s.mouse, fx, 8, 18, 18, Hit::Friends);
        pill(out, fx, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &PEOPLE, fx + 5, 13, if hot { accent() } else { MUTED });

        let tabs = [("HUD", Section::Own(Tab::Hud)), ("Assist", Section::Own(Tab::Assist)), ("Info", Section::Own(Tab::Info)), ("Tweaks", Section::Own(Tab::Tweaks)), ("Safety", Section::Own(Tab::Safety)),
                    ("Cosmetics", Section::Own(Tab::Cosmetics)), ("Replay", Section::Own(Tab::Replay)),
                    ("Mods", Section::Mods)];
        // on narrow screens the padding goes, and the row never runs under the back button
        let letters: i32 = tabs.iter().map(|(label, _)| label.len() as i32 * 6).sum();
        // (the two buttons on the right need their room)
        let pad = if letters + tabs.len() as i32 * 6 + 96 > s.w { 0 } else { 6 };
        let widths = tabs.map(|(label, _)| label.len() as i32 * 6 + pad);
        let mut x = (s.w / 2 - widths.iter().sum::<i32>() / 2).max(28);
        for ((label, section), width) in tabs.into_iter().zip(widths) {
            let hot = self.area(s.mouse, x, 10, width, 16, Hit::Settings(section));
            let active = self.section == section;
            out.text(x + width / 2, 13, if hot || active { INK } else { MUTED }, true, label);
            if active {
                out.rect(x + 3, 24, width - 6, 1, accent());
            }
            x += width;
        }

        let mut rows: Vec<(Hit, &str, bool, &[&str])> = match self.section {
            Section::Own(tab) => modules::ALL
                .iter()
                .enumerate()
                .filter(|(_, m)| m.tab == tab)
                .map(|(i, m)| (Hit::Module(i), m.name, cfg.on[i], m.warning))
                .collect(),
            Section::Mods => thirdparty::ALL
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.library)
                .map(|(i, m)| (Hit::Extern(i), m.name, cfg.mods[m.slug], m.warning))
                .collect(),
        };
        if self.section == Section::Own(Tab::Tweaks) && self.shaders < 2 {
            rows.insert(0, (Hit::Action(TOGGLE_SHADERS), "Shaders", self.shaders == 1, &[]));
        }

        let theme_label;
        if self.section == Section::Own(Tab::Cosmetics) {
            let now = theme::current();
            theme_label = format!("Theme: {}", now.name);
            let next = (theme::index_of(now.id) + 1) % theme::ALL.len();
            rows.insert(0, (Hit::Theme(next), &theme_label, true, &[]));
        }

        let choices: &[usize] = match self.section {
            Section::Own(Tab::Tweaks) if cfg.on[modules::CONTROLLER] => &[
                gear::CROSS_SHAPE, gear::CROSS_COLOUR, gear::CROSS_SIZE,
                gear::PAD_SPEED, gear::PAD_DEAD, gear::PAD_INVERT, gear::PAD_GYRO,
            ],
            Section::Own(Tab::Tweaks) => &[gear::CROSS_SHAPE, gear::CROSS_COLOUR, gear::CROSS_SIZE],
            Section::Own(Tab::Hud) => {
                &[gear::TEXT_COLOUR, gear::TEXT_STYLE, gear::MIRROR_SPOT, gear::MIRROR_SIZE]
            }
            _ => &[],
        };
        let labels: Vec<(usize, String)> = choices
            .iter()
            .map(|&i| {
                let choice = &gear::CHOICES[i];
                (i, format!("{}: {}", choice.name, choice.values[usize::from(cfg.picks[i])]))
            })
            .collect();
        for (i, label) in &labels {
            rows.push((Hit::Cycle(*i), label, false, &[]));
        }

        // two passes: how tall the list is, then what of it shows
        let tall_of = |warning: &[&str]| if warning.is_empty() { 15 } else { 33 };
        let mut ends = [0, 0];
        for (_, _, _, warning) in &rows {
            let col = usize::from(ends[1] < ends[0]);
            ends[col] += tall_of(warning) + 1;
        }
        let changes = if self.section == Section::Own(Tab::Safety) && cfg.live[modules::MODWATCH] {
            self.mod_changes.len().min(5) as i32 * 10 + if self.mod_changes.is_empty() { 0 } else { 24 }
        } else {
            0
        };
        let bottom = s.h - 14;
        self.reach = (36 + ends[0].max(ends[1]) + changes - bottom).max(0);
        self.scroll = self.scroll.clamp(0, self.reach);

        let mut y = [36 - self.scroll, 36 - self.scroll];
        for (hit, name, on, warning) in rows {
            // fill whichever column is shorter so the tall rows spread out
            let col = usize::from(y[1] < y[0]);
            let x = left + col as i32 * (column + 12);
            let height = tall_of(warning);
            if y[col] < 36 || y[col] + height > bottom {
                y[col] += height + 1;
                continue;
            }
            let barred = cfg.locked() && matches!(hit, Hit::Module(i) if modules::barred(i));
            let on = on && !barred;
            let inside = s.mouse.0 >= x && s.mouse.0 < x + column && s.mouse.1 >= y[col] && s.mouse.1 < y[col] + height;
            if let (true, Hit::Module(i)) = (inside, hit) {
                if i == modules::LAYERS {
                    self.looking = Some((0, true));
                } else if let Some(bit) = cosmetics::WORN.iter().position(|&w| w == i) {
                    self.looking = Some((1 << bit, false));
                }
            }
            // paid cosmetics show a price until the shop says they are yours
            let sale = match hit {
                Hit::Module(i) => cosmetics::PAID
                    .iter()
                    .position(|(slug, module)| {
                        *module == i && cosmetics::paid_bit(slug).is_some_and(|b| self.owned & (1 << b) == 0)
                    }),
                _ => None,
            };
            if let Some(n) = sale {
                let price = self.prices.iter().find(|(slug, _)| slug == cosmetics::PAID[n].0).map(|(_, p)| *p);
                let label = match price {
                    Some(p) => format!("Buy £{}.{:02}", p / 100, p % 100),
                    None => (if column < 155 { "Soon" } else { "Not on sale" }).to_string(),
                };
                let hot = price.is_some() && self.area(s.mouse, x, y[col], column, height, Hit::Buy(n));
                if hot {
                    pill(out, x, y[col], column, height, GLASS);
                }
                out.text(x + 5, y[col] + 4, MUTED, false, name);
                let color = if price.is_some() { accent() } else { FAINT };
                out.text(x + column - 5 - label.chars().count() as i32 * 6, y[col] + 4, color, false, &label);
                y[col] += height + 1;
                continue;
            }
            if self.area(s.mouse, x, y[col], column, height, hit) {
                pill(out, x, y[col], column, height, GLASS);
            }
            out.text(x + 5, y[col] + 4, if on { INK } else { MUTED }, false, name);
            // a choice is stepped through by clicking, so it has no switch
            if !matches!(hit, Hit::Cycle(_)) {
                let sx = x + column - 21;
                pill(out, sx, y[col] + 3, 16, 8, if on { accent() } else { 0xff3d_3531 });
                out.rect(sx + if on { 9 } else { 2 }, y[col] + 5, 5, 4, INK);
            }
            let warning: &[&str] = if barred { &["Off while others share", "this world"] } else { warning };
            for (i, line) in warning.iter().enumerate() {
                out.text(x + 5, y[col] + 14 + i as i32 * 9, WARN, false, line);
            }
            y[col] += height + 1;
        }

        if self.reach > 0 {
            let x = left + column * 2 + 14;
            let (top, length) = (36, bottom - 36);
            self.track = (x, top, length);
            self.area(s.mouse, x - 2, top, 9, length, Hit::Bar);
            let thumb = (length * length / (length + self.reach)).max(12);
            out.rect(x + 1, top, 3, length, GLASS);
            out.rect(x, top + (length - thumb) * self.scroll / self.reach, 5, thumb, accent());
        }

        if shot > 0 {
            // until something is pointed at, show what is being worn
            let worn = cosmetics::mask(&cfg.live) & (cosmetics::FREE | self.owned);
            let (mask, layers) = self.looking.unwrap_or((worn, cfg.live[modules::LAYERS]));
            let (x, top) = (left + column * 2 + 24, 36);
            let tall = (shot * 3 / 2).min(s.h - top - 40);
            pill(out, x, top, shot, tall, GLASS);
            figure::draw(out, mask, layers, x, top, shot, tall, s.ms);
            out.text(x + shot / 2, top + tall + 4, FAINT, true, "Point at one");
            out.text(x + shot / 2, top + tall + 14, FAINT, true, "F5 in game");
        }
        if self.section == Section::Own(Tab::Cosmetics) && self.opened_checkout {
            out.text(s.w / 2, s.h - 12, MUTED, true, "Checkout link opened and copied");
        }
        if self.section == Section::Own(Tab::Safety) && cfg.live[modules::MODWATCH] && !self.mod_changes.is_empty() {
            let mut line = y[0].max(y[1]) + 4;
            for change in self.mod_changes.iter().take(4) {
                out.text(s.w / 2, line, WARN, true, change);
                line += 10;
            }
            if self.mod_changes.len() > 4 {
                out.text(s.w / 2, line, WARN, true, &format!("and {} more", self.mod_changes.len() - 4));
                line += 10;
            }
            let x = s.w / 2 - 70;
            let hot = self.area(s.mouse, x, line + 2, 140, 14, Hit::Action(APPROVE_MODS));
            pill(out, x, line + 2, 140, 14, if hot { GLASS_HOT } else { GLASS });
            out.text(s.w / 2, line + 5, INK, true, "I made these changes");
        }
        if self.section == Section::Mods {
            let note = if cfg!(target_os = "android") {
                "Add or remove these mods in your launcher"
            } else {
                "These are Java mods: changes apply after a restart"
            };
            out.text(s.w / 2, s.h - 12, FAINT, true, note);
        }
    }

    /// The mouse wheel; positive moves towards the top.
    pub fn wheel(&mut self, notches: i32) {
        self.scroll = (self.scroll - notches.saturating_mul(16)).clamp(0, self.reach);
    }

    /// Moving with the button held, after pressing on the scroll bar.
    pub fn drag(&mut self, _x: i32, y: i32) {
        if self.dragging {
            self.seek(y);
        }
    }

    fn seek(&mut self, y: i32) {
        let (_, top, length) = self.track;
        let thumb = (length * length / (length + self.reach).max(1)).max(12);
        self.scroll = ((y - top - thumb / 2) * self.reach / (length - thumb).max(1)).clamp(0, self.reach);
    }

    /// Returns an action for Java to carry out, and whether settings changed.
    pub fn click(&mut self, cfg: &mut Config, x: i32, y: i32, in_world: bool) -> (Option<u8>, bool) {
        let (x, y) = if self.zoomed { (x * 2 / 3, y * 2 / 3) } else { (x, y) };
        let hit = self
            .buttons
            .iter()
            .rev()
            .find(|b| x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h)
            .map(|b| b.hit);
        // stale rectangles must not be clickable after a page change
        if hit.is_some() {
            self.buttons.clear();
        }
        self.dragging = matches!(hit, Some(Hit::Bar));
        match hit {
            Some(Hit::Bar) => {
                self.seek(y);
                (None, false)
            }
            Some(Hit::Action(a)) => {
                // the rows move up when one goes
                if (REMOVE..REMOVE + 16).contains(&a) {
                    self.settings_of = None;
                }
                (Some(a), false)
            }
            Some(Hit::Settings(s)) => {
                self.page = Page::Settings;
                self.section = s;
                self.scroll = 0;
                (None, false)
            }
            Some(Hit::Gear(i)) => {
                self.settings_of = if self.settings_of == Some(i) { None } else { Some(i) };
                (None, false)
            }
            Some(Hit::Friends) => {
                self.settings_of = None;
                self.page = Page::Friends;
                (None, false)
            }
            Some(Hit::Schematics) => {
                self.page = Page::Schematics;
                self.scroll = 0;
                self.schem.refresh();
                (None, false)
            }
            Some(Hit::Schematic(plan)) => {
                match plan {
                    Plan::Load(i) => self.schem.load(i),
                    Plan::Move(axis, by) => self.schem.nudge(axis, by),
                    Plan::Here => self.schem.place_here(),
                    Plan::Clear => self.schem.unload(),
                }
                (None, false)
            }
            Some(Hit::Chat) => {
                self.page = Page::Chat;
                (None, false)
            }
            Some(Hit::Home) if in_world => (Some(CLOSE), false),
            Some(Hit::Home) => {
                self.page = Page::Title;
                (None, false)
            }
            Some(Hit::Buy(n)) => {
                self.opened_checkout = true;
                (Some(BUY + n as u8), false)
            }
            Some(Hit::Module(i)) => {
                // a barred switch stays as the player left it
                if cfg.locked() && modules::barred(i) {
                    return (None, false);
                }
                cfg.on[i] = !cfg.on[i];
                cfg.refresh();
                (None, true)
            }
            Some(Hit::Extern(i)) => {
                let v = cfg.mods.entry(thirdparty::ALL[i].slug.to_string()).or_default();
                *v = !*v;
                (None, true)
            }
            Some(Hit::Cycle(i)) => {
                cfg.picks[i] = (cfg.picks[i] + 1) % gear::CHOICES[i].values.len() as u8;
                (None, true)
            }
            Some(Hit::Theme(i)) => {
                cfg.theme = i;
                theme::select(i);
                (None, true)
            }
            None => (None, false),
        }
    }
}

/// Dark gradient, a warm glow along the floor and a few slow embers. A pure
/// function of the clock, so there is no particle state to keep.
fn background(w: i32, h: i32, ms: u64, out: &mut Writer) {
    let look = theme::current();
    out.gradient(0, 0, w, h, 0xff00_0000 | look.base, 0xff00_0000 | (look.base + 0x09_0503));
    let t = ms as f64 / 1000.0;
    let breathe = ((t * 0.5).sin() * 8.0) as i32;
    out.gradient(0, h / 2 - breathe, w, h / 2 + breathe, look.accent, 0x3800_0000 | look.accent);

    for i in 0..34u64 {
        let seed = (i + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let speed = 3.0 + (seed >> 8 & 7) as f64;
        let x = (seed >> 20 & 0xfff) as f64 / 4095.0 * w as f64 + (t * 0.4 + i as f64).sin() * 5.0;
        let y = h as f64 - ((seed >> 40 & 0xfff) as f64 / 4095.0 * h as f64 + t * speed) % h as f64;
        let alpha = (110.0 * (y / h as f64)) as u32;
        out.rect(x as i32, y as i32, 1, 1, alpha << 24 | look.accent);
    }
}

/// Small lettering of our own, with the subtitle spaced underneath.
fn wordmark(cx: i32, y: i32, out: &mut Writer) {
    const GLYPHS: [[u8; 7]; 7] = [
        [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11], // R
        [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e], // U
        [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e], // S
        [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04], // T
        [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x1f], // I
        [0x11, 0x19, 0x19, 0x15, 0x13, 0x13, 0x11], // N
        [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f], // G
    ];
    const PX: i32 = 3;
    let mut x = cx - (7 * 5 + 6 * 2) * PX / 2;
    for glyph in GLYPHS {
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..5 {
                if bits & (0x10 >> col) != 0 {
                    out.rect(x + col * PX, y + row as i32 * PX, PX, PX, INK);
                }
            }
        }
        x += 7 * PX;
    }
    out.rect(cx - 36, y + 29, 8, 1, accent());
    out.text(cx, y + 26, accent(), true, "CLIENT");
    out.rect(cx + 28, y + 29, 8, 1, accent());
}

/// Breaks text between words so no line is wider than `room` characters.
pub(crate) fn wrap(text: &str, room: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => {
                // a word too long for any line is cut into pieces
                let letters: Vec<char> = word.chars().collect();
                lines.extend(letters.chunks(room.max(1)).map(|piece| piece.iter().collect::<String>()));
            }
        }
    }
    lines
}
