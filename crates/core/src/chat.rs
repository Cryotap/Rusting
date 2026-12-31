//! The messages page: conversations down the side, bubbles beside them, and
//! the requests of people who would like to be friends. Java keeps the words
//! and decides what each button does; this only lays them out.

use crate::menu::{icon, pill, wrap, Hit, Menu, Screen, BACK, FAINT, GLASS, GLASS_HOT, INK, MUTED};
use crate::theme::accent;
use crate::wire::{Reader, Writer};

/// Button codes, matched by `ChatView.java`; the rows add their index.
const NEW_GROUP: u8 = 101;
const CHATS: u8 = 102;
const REQUESTS: u8 = 103;
const SEND: u8 = 104;
const SOUND: u8 = 105;
const MAKE_GROUP: u8 = 106;
const LEAVE: u8 = 107;
const ADD: u8 = 109;
const SELECT: u8 = 128;
const PICK: u8 = 160;
const ACCEPT: u8 = 192;
const DECLINE: u8 = 208;

/// Text boxes.
const MESSAGE: u8 = 1;
const USERNAME: u8 = 2;

const DARK: u32 = 0xff14_100e;
const THEIRS: u32 = 0xff33_2c29;

pub struct Talk {
    name: String,
    group: bool,
    online: bool,
    unread: u8,
    preview: String,
}

pub struct Line {
    mine: bool,
    delivered: bool,
    who: String,
    time: String,
    text: String,
}

#[derive(Default)]
pub struct Chat {
    tab: u8,
    sound: bool,
    barred: bool,
    pub(crate) note: String,
    talks: Vec<Talk>,
    selected: usize,
    members: String,
    lines: Vec<Line>,
    friends: Vec<(String, bool)>,
    pub(crate) requests: Vec<String>,
}

impl Chat {
    pub fn read(r: &mut Reader) -> Option<Chat> {
        let (tab, flags) = (r.u8()?, r.u8()?);
        let mut out = Chat {
            tab,
            sound: flags & 1 != 0,
            barred: flags & 4 != 0,
            note: r.str()?.to_string(),
            ..Chat::default()
        };
        for _ in 0..r.u8()?.min(16) {
            let name = r.str()?.to_string();
            let flags = r.u8()?;
            let unread = r.u8()?;
            let preview = r.str()?.to_string();
            out.talks.push(Talk { name, group: flags & 1 != 0, online: flags & 2 != 0, unread, preview });
        }
        out.selected = usize::from(r.u8()?);
        out.members = r.str()?.to_string();
        for _ in 0..r.u8()? {
            let flags = r.u8()?;
            let (who, time, text) = (r.str()?.to_string(), r.str()?.to_string(), r.str()?.to_string());
            out.lines.push(Line { mine: flags & 1 != 0, delivered: flags & 2 != 0, who, time, text });
        }
        for _ in 0..r.u8()?.min(16) {
            let name = r.str()?.to_string();
            out.friends.push((name, r.u8()? != 0));
        }
        for _ in 0..r.u8()?.min(8) {
            out.requests.push(r.str()?.to_string());
        }
        Some(out)
    }
}

/// As much of `text` as fits in `room` pixels.
fn fit(text: &str, room: i32) -> String {
    text.chars().take((room / 6).max(0) as usize).collect()
}

impl Menu {
    /// Adding by username, and whoever is asking, on the friends page.
    /// Returns where the rest of the page starts.
    pub(crate) fn add_friend(&mut self, s: &Screen, out: &mut Writer, mut y: i32) -> i32 {
        let width = (s.w - 20).min(230);
        let left = s.w / 2 - width / 2;
        let chat = std::mem::take(&mut self.chat);
        out.field(USERNAME, left, y, width - 62);
        self.chip(out, s, left + width - 58, y, 58, "Add", true, ADD);
        y += 17;
        if !chat.note.is_empty() && !self.hide {
            for line in wrap(&chat.note, (width / 6).max(1) as usize) {
                out.text(s.w / 2, y, MUTED, true, &line);
                y += 9;
            }
            y += 2;
        }
        // the first few only, so the friends below stay on screen
        for (i, name) in chat.requests.iter().take(3).enumerate() {
            pill(out, left, y, width, 16, GLASS);
            out.text(left + 6, y + 4, INK, false, &fit(if self.hide { "Someone" } else { name }, width - 104));
            self.chip(out, s, left + width - 98, y + 1, 46, "Accept", true, ACCEPT + i as u8);
            self.chip(out, s, left + width - 50, y + 1, 48, "Decline", false, DECLINE + i as u8);
            y += 18;
        }
        self.chat = chat;
        y + 2
    }

    pub(crate) fn chat_page(&mut self, s: &Screen, out: &mut Writer) {
        let hot = self.area(s.mouse, 8, 8, 18, 18, Hit::Home);
        pill(out, 8, 8, 18, 18, if hot { GLASS_HOT } else { GLASS });
        icon(out, &BACK, 13, 13, if hot { accent() } else { MUTED });

        if self.hide {
            out.text(s.w / 2, s.h / 2 - 9, MUTED, true, "Chats are hidden while streaming");
            out.text(s.w / 2, s.h / 2 + 3, MUTED, true, "software is open");
            return;
        }

        // taken out while drawing so it can be read while buttons are added
        let chat = std::mem::take(&mut self.chat);
        let waiting = chat.requests.len();
        let label = if waiting > 0 { format!("Requests ({waiting})") } else { "Requests".to_string() };
        self.chip(out, s, s.w / 2 - 92, 10, 80, "Chats", chat.tab != 1, CHATS);
        self.chip(out, s, s.w / 2 - 8, 10, 100, &label, chat.tab == 1 || waiting > 0, REQUESTS);
        let sound = if chat.sound { "Pop: on" } else { "Pop: off" };
        self.chip(out, s, s.w - 62, 10, 54, sound, chat.sound, SOUND);

        if chat.barred {
            out.text(s.w / 2, s.h / 2, MUTED, true, "Chat is switched off for this account.");
        } else if chat.tab == 1 {
            self.requests(&chat, s, out);
        } else {
            let side = (s.w / 3).clamp(84, 130);
            self.talk_list(&chat, side, s, out);
            if chat.tab == 2 {
                self.new_group(&chat, side, s, out);
            } else {
                self.conversation(&chat, side, s, out);
            }
        }
        self.chat = chat;
    }

    fn talk_list(&mut self, chat: &Chat, side: i32, s: &Screen, out: &mut Writer) {
        let mut y = 32;
        for (i, talk) in chat.talks.iter().enumerate() {
            if y + 22 > s.h - 24 {
                break;
            }
            let chosen = i == chat.selected && chat.tab == 0;
            let hot = self.area(s.mouse, 6, y, side, 22, Hit::Action(SELECT + i as u8));
            pill(out, 6, y, side, 22, if hot || chosen { GLASS_HOT } else { GLASS });
            if chosen {
                out.rect(6, y + 4, 2, 14, accent());
            }
            if talk.online {
                out.rect(12, y + 5, 4, 4, 0xff4a_d66d);
            }
            let badge = if talk.unread > 0 { 18 } else { 4 };
            out.text(19, y + 3, if hot || chosen { INK } else { MUTED }, false, &fit(&talk.name, side - 16 - badge));
            out.text(12, y + 13, FAINT, false, &fit(&talk.preview, side - 12));
            if talk.unread > 0 {
                pill(out, 6 + side - 17, y + 2, 15, 10, accent());
                out.text(6 + side - 9, y + 3, DARK, true, &talk.unread.min(99).to_string());
            }
            y += 24;
        }
        let label = if chat.tab == 2 { "Cancel" } else { "+ New group" };
        self.chip(out, s, 6, s.h - 20, side, label, chat.tab == 2, NEW_GROUP);
    }

    fn conversation(&mut self, chat: &Chat, side: i32, s: &Screen, out: &mut Writer) {
        let (left, right) = (side + 14, s.w - 8);
        let width = right - left;
        let Some(talk) = chat.talks.get(chat.selected) else {
            out.text(left + width / 2, s.h / 2 - 10, MUTED, true, "No friends yet.");
            out.text(left + width / 2, s.h / 2 + 2, FAINT, true, "Add one under Requests.");
            return;
        };
        out.text(left, 32, INK, false, &fit(&talk.name, width - 50));
        if !chat.members.is_empty() {
            out.text(left, 42, FAINT, false, &fit(&chat.members, width - 50));
        }
        self.chip(out, s, right - 44, 30, 44, if talk.group { "Leave" } else { "Clear" }, false, LEAVE);

        // newest at the bottom, working upwards until the header
        let room = ((width * 3 / 4 - 10) / 6).max(8) as usize;
        let mut bottom = s.h - 24;
        let last_of_mine = chat.lines.iter().rposition(|l| l.mine);
        for (i, line) in chat.lines.iter().enumerate().rev() {
            let rows = wrap(&line.text, room);
            let letters = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0).max(line.time.len());
            let named = !line.who.is_empty();
            let letters = if named { letters.max(line.who.chars().count()) } else { letters };
            let w = letters as i32 * 6 + 10;
            let h = rows.len() as i32 * 9 + 15 + if named { 10 } else { 0 };
            let status = last_of_mine == Some(i);
            let top = bottom - h - if status { 9 } else { 0 };
            if top < 54 {
                break;
            }
            let x = if line.mine { right - w } else { left };
            pill(out, x, top, w, h, if line.mine { 0xff00_0000 | accent() } else { THEIRS });
            let mut y = top + 4;
            if named {
                out.text(x + 5, y, accent(), false, &line.who);
                y += 10;
            }
            for row in &rows {
                out.text(x + 5, y, if line.mine { DARK } else { INK }, false, row);
                y += 9;
            }
            let stamp = x + w - 4 - line.time.len() as i32 * 6;
            out.text(stamp, y, if line.mine { 0xa014_100e } else { MUTED }, false, &line.time);
            if status {
                let word = if line.delivered { "Delivered" } else { "Sending..." };
                out.text(right - word.len() as i32 * 6, top + h + 1, FAINT, false, word);
            }
            bottom = top - 3;
        }

        out.field(MESSAGE, left, s.h - 20, width - 42);
        self.chip(out, s, right - 38, s.h - 20, 38, "Send", true, SEND);
    }

    fn new_group(&mut self, chat: &Chat, side: i32, s: &Screen, out: &mut Writer) {
        let left = side + 14;
        let width = s.w - 8 - left;
        out.text(left, 32, INK, false, "New group");
        out.text(left, 42, FAINT, false, &fit("Pick at least two friends", width));
        let columns = if width >= 220 { 2 } else { 1 };
        let column = (width - (columns - 1) * 4) / columns;
        for (i, (name, picked)) in chat.friends.iter().enumerate() {
            let x = left + (i as i32 % columns) * (column + 4);
            let y = 54 + (i as i32 / columns) * 16;
            if y + 14 > s.h - 24 {
                break;
            }
            let label = if *picked { format!("+ {name}") } else { name.clone() };
            self.chip(out, s, x, y, column, &fit(&label, column), *picked, PICK + i as u8);
        }
        let ready = chat.friends.iter().filter(|f| f.1).count() >= 2;
        self.chip(out, s, left, s.h - 20, width.min(120), "Create group", ready, MAKE_GROUP);
    }

    fn requests(&mut self, chat: &Chat, s: &Screen, out: &mut Writer) {
        let width = (s.w - 20).min(260);
        let left = s.w / 2 - width / 2;
        out.text(left, 32, INK, false, "Add a friend by username");
        out.field(USERNAME, left, 43, width - 62);
        self.chip(out, s, left + width - 58, 43, 58, "Request", true, ADD);
        let mut y = 62;
        let room = (width / 6).max(1) as usize;
        let explain = "Type their Java Edition username.";
        for line in wrap(if chat.note.is_empty() { explain } else { &chat.note }, room) {
            out.text(s.w / 2, y, if chat.note.is_empty() { FAINT } else { MUTED }, true, &line);
            y += 9;
        }
        y += 6;
        out.text(left, y, INK, false, "Incoming requests");
        y += 12;
        if chat.requests.is_empty() {
            out.text(left, y, FAINT, false, "None at the moment.");
        }
        for (i, name) in chat.requests.iter().enumerate() {
            if y + 16 > s.h {
                break;
            }
            pill(out, left, y, width, 16, GLASS);
            out.text(left + 6, y + 4, INK, false, &fit(name, width - 120));
            self.chip(out, s, left + width - 104, y + 1, 52, "Accept", true, ACCEPT + i as u8);
            self.chip(out, s, left + width - 50, y + 1, 48, "Ignore", false, DECLINE + i as u8);
            y += 18;
        }
    }
}
