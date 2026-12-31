use crate::gear::{self, Choices};
use crate::minimap::{self, Minimap};
use crate::theme::accent;
use crate::extras::Extras;
use crate::info::Info;
use crate::modules as m;
use crate::wire::{Reader, Writer};
use std::collections::VecDeque;

pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub now_ms: u64,
    pub fps: i32,
    pub ping: i32,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub day_time: i32,
    /// bit 0..8: forward, left, back, right, jump, attack, use, stopwatch, bookmark
    pub keys: u16,
    /// (remaining, max) per armour slot, max 0 when empty
    pub armor: [(i32, i32); 4],
    pub saturation: f32,
    /// name, seconds left (negative when infinite), amplifier
    pub effects: Vec<(String, i32, u8)>,
    pub local_secs: i32,
    pub vitals: Vitals,
    /// the camera is behind or in front of the player; filled in by the caller
    pub third_person: bool,
    /// streaming software is open, so nothing that says where we are is shown
    pub private: bool,
    pub view: gear::View,
    /// living things in sight, for the health over their heads
    pub mobs: Vec<gear::Mob>,
    /// ores to mark: the middle of the block and its colour
    pub ores: Vec<([f64; 3], u32)>,
    /// blocks of the placed schematic that are not there yet, nearest first
    pub ghosts: Vec<Ghost>,
}

/// A thin line under the hunger bar, emptying the same way the hunger does.
/// Java sends a negative amount when there is no hunger bar to sit under.
fn saturation_bar(f: &Frame, out: &mut Writer) {
    // the game's ten hunger icons span 81 pixels, ending 91 right of centre
    let long = (f.saturation.clamp(0.0, 20.0) * 81.0 / 20.0).ceil() as i32;
    if long > 0 {
        out.rect(f.width / 2 + 91 - long, f.height - 30, long, 1, 0xffff9a1f);
    }
}

pub struct Ghost {
    pub at: [i32; 3],
    pub kind: u16,
    /// something else is in its place
    pub wrong: bool,
}

/// Your own player's condition and pockets.
#[derive(Default)]
pub struct Vitals {
    pub health: f32,
    pub max_health: f32,
    pub food: i32,
    pub air: i32,
    pub max_air: i32,
    /// 0 overworld, 1 nether, 2 end
    pub dimension: u8,
    pub day: i32,
    pub tool_left: i32,
    pub tool_max: i32,
    pub totems: i32,
    pub arrows: i32,
    pub free_slots: i32,
    pub food_items: i32,
    pub fire_resistance: bool,
    pub kit: Kit,
}

/// Extra facts the Info mods need.
#[derive(Default)]
pub struct Kit {
    pub level: i32,
    pub progress: f32,
    pub held: i32,
    pub torches: i32,
    pub pearls: i32,
    pub rockets: i32,
    pub gapples: i32,
    /// seconds of glide left, -1 without an elytra
    pub elytra: i32,
    pub raining: bool,
    pub thundering: bool,
    pub sleeping: bool,
    pub offhand_totem: bool,
    pub used_mb: i32,
    pub max_mb: i32,
    pub biome: String,
}

impl Frame {
    pub fn read(r: &mut Reader) -> Option<Frame> {
        let mut f = Frame {
            third_person: false,
            private: false,
            view: gear::View::default(),
            mobs: Vec::new(),
            ores: Vec::new(),
            ghosts: Vec::new(),
            width: r.i32()?,
            height: r.i32()?,
            now_ms: r.u64()?,
            fps: r.i32()?,
            ping: r.i32()?,
            pos: [r.f64()?, r.f64()?, r.f64()?],
            yaw: r.f32()?,
            day_time: r.i32()?,
            keys: r.u16()?,
            armor: [(0, 0); 4],
            saturation: 0.0,
            effects: Vec::new(),
            local_secs: 0,
            vitals: Vitals::default(),
        };
        for slot in &mut f.armor {
            *slot = (r.i32()?, r.i32()?);
        }
        f.saturation = r.f32()?;
        for _ in 0..r.u8()?.min(12) {
            f.effects.push((r.str()?.to_string(), r.i32()?, r.u8()?));
        }
        f.local_secs = r.i32()?;
        f.vitals = Vitals {
            health: r.f32()?,
            max_health: r.f32()?,
            food: r.i32()?,
            air: r.i32()?,
            max_air: r.i32()?,
            dimension: r.u8()?,
            day: r.i32()?,
            tool_left: r.i32()?,
            tool_max: r.i32()?,
            totems: r.i32()?,
            arrows: r.i32()?,
            free_slots: r.i32()?,
            food_items: r.i32()?,
            fire_resistance: r.u8()? != 0,
            kit: Kit {
                level: r.i32()?,
                progress: r.f32()?,
                held: r.i32()?,
                torches: r.i32()?,
                pearls: r.i32()?,
                rockets: r.i32()?,
                gapples: r.i32()?,
                elytra: r.i32()?,
                raining: r.u8()? != 0,
                thundering: r.u8()? != 0,
                sleeping: r.u8()? != 0,
                offhand_totem: r.u8()? != 0,
                used_mb: r.i32()?,
                max_mb: r.i32()?,
                biome: r.str()?.to_string(),
            },
        };
        f.view = gear::View { at: [r.f64()?, r.f64()?, r.f64()?], yaw: r.f32()?, pitch: r.f32()?, fov: r.f32()? };
        for _ in 0..r.u8()? {
            let id = r.i32()?;
            let at = [r.f64()?, r.f64()?, r.f64()?];
            f.mobs.push(gear::Mob { id, at, health: r.f32()?, most: r.f32()?, near: r.u8()? != 0 });
        }
        for _ in 0..r.u8()? {
            f.ores.push(([r.f64()?, r.f64()?, r.f64()?], r.i32()? as u32));
        }
        for _ in 0..r.u16()? {
            f.ghosts.push(Ghost { at: [r.i32()?, r.i32()?, r.i32()?], kind: r.u16()?, wrong: r.u8()? != 0 });
        }
        Some(f)
    }
}

#[derive(Default)]
pub struct Hud {
    started_ms: Option<u64>,
    last_keys: u16,
    pub extras: Extras,
    pub info: Info,
    clicks: [VecDeque<u64>; 2],
    damage: gear::Damage,
    pub map: Minimap,
}

const PANEL: u32 = 0x9016_1210;
const INK: u32 = 0xffee_e6de;
const ALERT: u32 = 0xffff_5555;

pub fn facing(yaw: f32) -> &'static str {
    const NAMES: [&str; 8] = ["S", "SW", "W", "NW", "N", "NE", "E", "SE"];
    let turn = (yaw as f64).rem_euclid(360.0);
    NAMES[((turn + 22.5) / 45.0) as usize % 8]
}

pub fn effect_line(name: &str, secs: i32, amplifier: u8) -> String {
    const LEVELS: [&str; 5] = ["", " II", " III", " IV", " V"];
    let level = LEVELS.get(amplifier as usize).copied().unwrap_or(" +");
    if secs < 0 {
        format!("{name}{level}")
    } else {
        format!("{name}{level} {}:{:02}", secs / 60, secs % 60)
    }
}

pub fn world_clock(day_time: i32) -> String {
    // tick 0 is 06:00
    let minutes = (day_time.rem_euclid(24000) as u64 * 1440 / 24000 + 360) % 1440;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

impl Hud {
    pub fn draw(&mut self, on: &[bool], picks: &Choices, f: &Frame, extra: &[String], out: &mut Writer) {
        let start = *self.started_ms.get_or_insert(f.now_ms);
        let secs = f.now_ms.saturating_sub(start) / 1000;
        self.count_clicks(f);

        let mut lines: Vec<String> = Vec::new();
        if on[m::FPS] {
            lines.push(format!("{} fps", f.fps));
        }
        if on[m::PING] && f.ping >= 0 {
            lines.push(format!("{} ms", f.ping));
        }
        if on[m::COORDS] {
            let [x, y, z] = f.pos.map(|v| v.floor() as i64);
            lines.push(if f.private { "Position hidden".to_string() } else { format!("{x} {y} {z}") });
        }
        if on[m::COMPASS] {
            lines.push(format!("Facing {}", facing(f.yaw)));
        }
        if on[m::CLOCK] {
            lines.push(world_clock(f.day_time));
        }
        if on[m::SESSION] {
            lines.push(format!("Played {}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60));
        }
        if on[m::CPS] {
            lines.push(format!("{} | {} cps", self.clicks[0].len(), self.clicks[1].len()));
        }
        if on[m::SATURATION] {
            saturation_bar(f, out);
        }
        if on[m::EFFECTS] {
            lines.extend(f.effects.iter().map(|(name, secs, amp)| effect_line(name, *secs, *amp)));
        }
        lines.extend(self.extras.update(on, f, out));
        self.info.lines(on, f, &mut lines);
        lines.extend_from_slice(extra);

        // wrap into further columns instead of running off the bottom
        let rows = ((f.height - 8) / 12).max(1) as usize;
        let mut x = 4;
        for column in lines.chunks(rows) {
            let mut widest = 0;
            for (i, line) in column.iter().enumerate() {
                let y = 4 + i as i32 * 12;
                let width = gear::line(out, 0, 0, line, picks, true);
                out.rect(x, y, width + 8, 11, PANEL);
                out.rect(x, y, 1, 11, accent());
                gear::line(out, x + 4, y + 2, line, picks, false);
                widest = widest.max(width);
            }
            x += widest + 12;
        }

        if on[m::MINIMAP] {
            self.map.draw(out, f.width, f.yaw);
        }
        if on[m::MIRROR] {
            gear::mirror(out, f, picks);
        }
        gear::ores(out, f);
        // always fed, so a hit landed while a toggle was off is not reported late
        self.damage.draw(out, f, on[m::MOBHEALTH], on[m::TARGET]);
        if on[m::CROSSHAIR] && !f.third_person {
            gear::crosshair(out, f, picks);
        }
        if on[m::ARMORHUD] && !on[m::MIRROR] {
            let worn = f.armor.iter().enumerate().filter(|(_, (_, max))| *max > 0);
            for (n, (slot, (left, max))) in worn.enumerate() {
                let y = f.height / 2 - 30 + n as i32 * 18;
                out.item(slot as u8, f.width - 20, y);
                let percent = i64::from(*left) * 100 / i64::from(*max);
                out.text(f.width - 34, y + 4, INK, true, &format!("{percent}%"));
            }
        }
        if on[m::KEYS] {
            keystrokes(f, if on[m::MINIMAP] { minimap::DEPTH } else { 0 }, out);
        }
        if on[m::DURABILITY] {
            let low = f.armor.iter().enumerate().filter(|(_, (left, max))| *max > 0 && left * 10 < *max);
            for (n, (slot, (left, _))) in low.enumerate() {
                let x = f.width / 2 - 22 + n as i32 * 26;
                let y = f.height - 80;
                out.item(slot as u8, x, y);
                out.text(x + 8, y + 18, ALERT, true, &left.to_string());
            }
        }
        // shows for the first 15 seconds of every played hour
        if on[m::BREAKS] && secs >= 3600 && secs % 3600 < 15 {
            out.text(f.width / 2, 24, accent(), true, "Another hour played. Stretch and grab a drink.");
        }
    }

    fn count_clicks(&mut self, f: &Frame) {
        for (i, bit) in [32u16, 64].into_iter().enumerate() {
            if f.keys & bit != 0 && self.last_keys & bit == 0 {
                self.clicks[i].push_back(f.now_ms);
            }
            while self.clicks[i].front().is_some_and(|t| f.now_ms.saturating_sub(*t) > 1000) {
                self.clicks[i].pop_front();
            }
        }
        self.last_keys = f.keys;
    }
}

fn keystrokes(f: &Frame, below: i32, out: &mut Writer) {
    let x = f.width - 62;
    let caps = [("W", 0, 20, 0, 18), ("A", 1, 0, 20, 18), ("S", 2, 20, 20, 18), ("D", 3, 40, 20, 18),
                ("SPACE", 4, 0, 40, 58), ("LMB", 5, 0, 60, 28), ("RMB", 6, 30, 60, 28)];
    for (label, bit, dx, dy, w) in caps {
        let down = f.keys & (1 << bit) != 0;
        out.rect(x + dx, below + 4 + dy, w, 18, if down { accent() } else { PANEL });
        out.text(x + dx + w / 2, below + 9 + dy, INK, true, label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_time() {
        assert_eq!(facing(0.0), "S");
        assert_eq!(facing(-90.0), "E");
        assert_eq!(facing(540.0), "N");
        assert_eq!(world_clock(0), "06:00");
        assert_eq!(world_clock(18000), "00:00");
        assert_eq!(effect_line("Speed", 90, 1), "Speed II 1:30");
    }
}
