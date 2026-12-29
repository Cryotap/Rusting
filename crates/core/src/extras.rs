//! HUD mods that need to remember something between frames, plus Ready Check.

use crate::theme::accent;
use crate::chronicle::Chronicle;
use crate::hud::Frame;
use crate::modules as m;
use crate::wire::Writer;

const INK: u32 = 0xffee_e6de;
const GOOD: u32 = 0xff7f_d68a;
const BAD: u32 = 0xffff_6464;
const PANEL: u32 = 0xc016_1210;

pub const NETHER: u8 = 1;
pub const END: u8 = 2;

pub const STOPWATCH_KEY: u16 = 1 << 7;
pub const BOOKMARK_KEY: u16 = 1 << 8;

const CHECK_SHOWN_MS: u64 = 12_000;

#[derive(Default)]
enum Watch {
    #[default]
    Idle,
    Running(u64),
    Stopped(u64),
}

#[derive(Default)]
pub struct Extras {
    watch: Watch,
    last_keys: u16,
    travelled: f64,
    last_pos: Option<[f64; 3]>,
    speed_from: Option<([f64; 3], u64)>,
    speed: f64,
    died_at: Option<([i64; 3], u8)>,
    was_dead: bool,
    low: bool,
    dimension: Option<u8>,
    checklist: Option<(u8, u64)>,
    pub chronicle: Chronicle,
}

fn flat_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn blocks(pos: [f64; 3]) -> [i64; 3] {
    pos.map(|v| v.floor() as i64)
}

fn clock(ms: u64) -> String {
    format!("{:02}:{:02}.{}", ms / 60_000, ms / 1000 % 60, ms / 100 % 10)
}

pub fn dimension_name(d: u8) -> &'static str {
    match d {
        NETHER => "Nether",
        END => "End",
        _ => "Overworld",
    }
}

/// Seconds until the sun sets (at tick 12542) or rises again.
pub fn until_dusk_or_dawn(day_time: i32) -> (bool, i32) {
    let t = day_time.rem_euclid(24000);
    if t < 12542 {
        (false, (12542 - t) / 20)
    } else {
        (true, (24000 - t) / 20)
    }
}

/// (passed, label) rows for a trip into the given dimension.
pub fn checklist(f: &Frame, dimension: u8) -> Vec<(bool, String)> {
    let v = &f.vitals;
    let armour = f.armor.iter().all(|(left, max)| *max > 0 && i64::from(*left) * 4 > i64::from(*max));
    let mut rows = vec![
        (v.totems > 0, format!("Totem x{}", v.totems)),
        (v.food_items >= 8, format!("Food x{}", v.food_items)),
        (armour, "Full armour above 25%".to_string()),
        (v.free_slots >= 5, format!("{} free slots", v.free_slots)),
    ];
    match dimension {
        NETHER => rows.push((v.fire_resistance, "Fire resistance".to_string())),
        END => rows.push((v.arrows >= 16, format!("Arrows x{}", v.arrows))),
        _ => {}
    }
    rows
}

impl Extras {
    /// Tracks state, returns extra text lines and draws the overlays.
    pub fn update(&mut self, on: &[bool], f: &Frame, out: &mut Writer) -> Vec<String> {
        let pressed = f.keys & !self.last_keys;
        self.last_keys = f.keys;
        let v = &f.vitals;
        self.track(f);
        self.chronicle.observe(f);

        if pressed & STOPWATCH_KEY != 0 && on[m::STOPWATCH] {
            self.watch = match self.watch {
                Watch::Idle => Watch::Running(f.now_ms),
                Watch::Running(start) => Watch::Stopped(f.now_ms.saturating_sub(start)),
                Watch::Stopped(_) => Watch::Idle,
            };
        }
        if pressed & BOOKMARK_KEY != 0 && on[m::CHRONICLE] {
            self.chronicle.bookmark(f);
        }
        if self.dimension.is_some_and(|d| d != v.dimension) && v.dimension != 0 {
            self.checklist = Some((v.dimension, f.now_ms));
        }
        self.dimension = Some(v.dimension);

        let mut lines = Vec::new();
        if on[m::SPEED] {
            lines.push(format!("{:.1} blocks/s", self.speed));
        }
        if on[m::ODOMETER] {
            lines.push(format!("Travelled {:.0} m", self.travelled));
        }
        if on[m::HEALTH] {
            lines.push(format!("Health {:.1} / {:.0}", v.health, v.max_health));
        }
        if on[m::TOTEMS] {
            lines.push(format!("Totems {}", v.totems));
        }
        if on[m::ARROWS] {
            lines.push(format!("Arrows {}", v.arrows));
        }
        if on[m::SLOTS] {
            lines.push(format!("Free slots {}", v.free_slots));
        }
        if on[m::DAYS] {
            lines.push(format!("Day {}", v.day + 1));
        }
        if on[m::DUSK] && v.dimension == 0 {
            let (night, secs) = until_dusk_or_dawn(f.day_time);
            let what = if night { "Dawn" } else { "Dusk" };
            lines.push(format!("{what} in {}:{:02}", secs / 60, secs % 60));
        }
        if on[m::PORTAL] && v.dimension != END {
            let [x, _, z] = f.pos;
            let (name, scale) = if v.dimension == NETHER { ("Overworld", 8.0) } else { ("Nether", 0.125) };
            lines.push(format!("{name} {:.0} {:.0}", (x * scale).floor(), (z * scale).floor()));
        }
        if let Some((at, dim)) = self.died_at.filter(|_| on[m::DEATHMARK]) {
            let [x, y, z] = at;
            let away = if dim == v.dimension {
                format!(" {:.0} m", flat_distance(f.pos, at.map(|n| n as f64)))
            } else {
                format!(" ({})", dimension_name(dim))
            };
            lines.push(format!("Died at {x} {y} {z}{away}"));
        }
        if on[m::STOPWATCH] {
            match self.watch {
                Watch::Running(start) => lines.push(clock(f.now_ms.saturating_sub(start))),
                Watch::Stopped(total) => lines.push(format!("{} stopped", clock(total))),
                Watch::Idle => {}
            }
        }
        if on[m::REALCLOCK] {
            lines.push(format!("{:02}:{:02}", f.local_secs / 3600, f.local_secs / 60 % 60));
        }
        self.overlays(on, f, out);
        lines
    }

    fn track(&mut self, f: &Frame) {
        let v = &f.vitals;
        if let Some(last) = self.last_pos {
            let step = flat_distance(last, f.pos);
            // bigger jumps are teleports, not travel
            if step < 10.0 {
                self.travelled += step;
            }
        }
        self.last_pos = Some(f.pos);
        match self.speed_from {
            Some((from, at)) if f.now_ms.saturating_sub(at) >= 250 => {
                let d = flat_distance(from, f.pos);
                self.speed = if d < 40.0 { d * 1000.0 / (f.now_ms - at) as f64 } else { 0.0 };
                self.speed_from = Some((f.pos, f.now_ms));
            }
            None => self.speed_from = Some((f.pos, f.now_ms)),
            _ => {}
        }

        let dead = v.health <= 0.0;
        if dead && !self.was_dead {
            self.died_at = Some((blocks(f.pos), v.dimension));
            self.chronicle.death(f);
        }
        self.was_dead = dead;

        let low = !dead && v.health <= 4.0;
        if low && !self.low {
            self.chronicle.close_call(f);
        }
        self.low = low;
    }

    fn overlays(&self, on: &[bool], f: &Frame, out: &mut Writer) {
        let v = &f.vitals;
        let (w, h) = (f.width, f.height);
        if on[m::CROSSHAIR] && !f.third_person {
            // the game centres a 15 pixel sprite, so this sits exactly over its own
            // crosshair and covers it
            let (x, y) = ((w - 15) / 2 + 7, (h - 15) / 2 + 7);
            out.rect(x - 5, y, 11, 1, accent());
            out.rect(x, y - 5, 1, 5, accent());
            out.rect(x, y + 1, 1, 5, accent());
        }
        if on[m::VITALS] && v.health > 0.0 {
            if v.health <= 6.0 {
                for i in 0..6 {
                    let (inset, argb) = (i * 3, (0x48 - i as u32 * 0x0c) << 24 | 0xff2a2a);
                    out.rect(inset, inset, w - inset * 2, 3, argb);
                    out.rect(inset, h - inset - 3, w - inset * 2, 3, argb);
                    out.rect(inset, inset + 3, 3, h - inset * 2 - 6, argb);
                    out.rect(w - inset - 3, inset + 3, 3, h - inset * 2 - 6, argb);
                }
            }
            if v.food <= 6 {
                out.text(w / 2, h / 2 + 24, BAD, true, "Eat something");
            }
            if v.air < v.max_air / 4 {
                out.text(w / 2, h / 2 + 36, BAD, true, "Running out of air");
            }
        }
        if on[m::TOOLWEAR] && v.tool_max > 0 && i64::from(v.tool_left) * 10 < i64::from(v.tool_max) {
            out.text(w / 2, h / 2 + 12, BAD, true, &format!("Tool nearly broken: {}", v.tool_left));
        }
        if let Some((dimension, since)) = self.checklist {
            if on[m::READY] && f.now_ms.saturating_sub(since) < CHECK_SHOWN_MS {
                let rows = checklist(f, dimension);
                let (bw, bh) = (150, 20 + rows.len() as i32 * 11);
                let (x, y) = (w / 2 - bw / 2, 32);
                out.rect(x, y, bw, bh, PANEL);
                out.rect(x, y, bw, 1, accent());
                out.text(w / 2, y + 5, INK, true, &format!("Ready check: {}", dimension_name(dimension)));
                for (i, (ok, label)) in rows.iter().enumerate() {
                    let line = format!("{} {label}", if *ok { "+" } else { "x" });
                    out.text(x + 10, y + 17 + i as i32 * 11, if *ok { GOOD } else { BAD }, false, &line);
                }
            }
        }
    }

    /// Called when leaving a world.
    pub fn leave_world(&mut self) {
        self.last_pos = None;
        self.speed_from = None;
        self.speed = 0.0;
        self.died_at = None;
        self.dimension = None;
        self.checklist = None;
        self.travelled = 0.0;
    }
}
