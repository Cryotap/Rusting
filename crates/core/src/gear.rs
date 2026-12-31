//! The HUD pieces with choices of their own: the live model and the kit under
//! it, the crosshair, how the readouts are written, and the damage indicator.

use crate::hud::Frame;
use std::collections::HashMap;
use crate::theme::accent;
use crate::wire::Writer;

/// A choice the menu steps through.
pub struct Choice {
    pub id: &'static str,
    pub name: &'static str,
    pub values: &'static [&'static str],
}

const COLOURS: [&str; 7] = ["Theme", "White", "Green", "Aqua", "Yellow", "Pink", "Red"];
const INKS: [u32; 7] = [0, 0xffff_ffff, 0xff55_ff55, 0xff55_ffff, 0xffff_ff55, 0xffff_77cc, 0xffff_5555];

pub const CROSS_SHAPE: usize = 0;
pub const CROSS_COLOUR: usize = 1;
pub const CROSS_SIZE: usize = 2;
pub const TEXT_COLOUR: usize = 3;
pub const TEXT_STYLE: usize = 4;
pub const MIRROR_SPOT: usize = 5;
pub const MIRROR_SIZE: usize = 6;
pub const PAD_SPEED: usize = 7;
pub const PAD_DEAD: usize = 8;
pub const PAD_INVERT: usize = 9;
pub const PAD_GYRO: usize = 10;

pub const CHOICES: [Choice; 11] = [
    Choice { id: "cross_shape", name: "Crosshair", values: &["Cross", "Dot", "Cross + dot", "Circle", "T shape"] },
    Choice { id: "cross_colour", name: "Crosshair colour", values: &COLOURS },
    Choice { id: "cross_size", name: "Crosshair size", values: &["Small", "Medium", "Large"] },
    Choice { id: "text_colour", name: "Text colour", values: &COLOURS },
    Choice { id: "text_style", name: "Text style", values: &["Plain", "Shadow", "Bold", "Italic"] },
    Choice { id: "mirror_spot", name: "Mirror place", values: &["Bottom right", "Bottom left", "Middle right"] },
    Choice { id: "mirror_size", name: "Mirror size", values: &["Small", "Large"] },
    Choice { id: "pad_speed", name: "Stick speed", values: &["Medium", "Fast", "Very fast", "Slow"] },
    Choice { id: "pad_dead", name: "Dead zone", values: &["15%", "20%", "25%", "30%", "5%", "10%"] },
    Choice { id: "pad_invert", name: "Invert stick Y", values: &["Off", "On"] },
    Choice { id: "pad_gyro", name: "Gyro aim (26.3+)", values: &["Off", "While using", "Always"] },
];

pub type Choices = [u8; CHOICES.len()];

/// The colour picked from the list, or `theme` for the theme's own.
fn ink(pick: u8, theme: u32) -> u32 {
    match INKS.get(usize::from(pick)) {
        Some(0) | None => theme,
        Some(&c) => c,
    }
}

/// One line of the HUD in the player's colour and style; returns its width.
pub fn line(out: &mut Writer, x: i32, y: i32, text: &str, picks: &Choices, out_width_only: bool) -> i32 {
    let style = picks[TEXT_STYLE];
    let width = text.chars().count() as i32 * if style == 2 { 7 } else { 6 };
    if out_width_only {
        return width;
    }
    // the colour list starts with "Theme", which for text means the usual cream
    let colour = ink(picks[TEXT_COLOUR], 0xffee_e6de);
    let shown = match style {
        2 => format!("§l{text}"),
        3 => format!("§o{text}"),
        _ => text.to_string(),
    };
    if style == 1 {
        out.text(x + 1, y + 1, 0xc000_0000, false, &shown);
    }
    out.text(x, y, colour, false, &shown);
    width
}

/// Drawn over the game's own, which Java stops while this is on.
pub fn crosshair(out: &mut Writer, f: &Frame, picks: &Choices) {
    // the game centres a 15 pixel sprite, so this sits where its crosshair was
    let (x, y) = ((f.width - 15) / 2 + 7, (f.height - 15) / 2 + 7);
    let colour = ink(picks[CROSS_COLOUR], accent());
    let arm = [3, 5, 8][usize::from(picks[CROSS_SIZE]).min(2)];
    let dot = |out: &mut Writer| out.rect(x, y, 1, 1, colour);
    let cross = |out: &mut Writer, gap: i32, top: bool| {
        let len = arm - gap;
        out.rect(x - arm, y, len, 1, colour);
        out.rect(x + gap + 1, y, len, 1, colour);
        if top {
            out.rect(x, y - arm, 1, len, colour);
        }
        out.rect(x, y + gap + 1, 1, len, colour);
    };
    match picks[CROSS_SHAPE] {
        1 => {
            let r = arm / 4;
            out.rect(x - r, y - r, r * 2 + 1, r * 2 + 1, colour);
        }
        2 => {
            cross(out, 2, true);
            dot(out);
        }
        3 => {
            let r = arm - 1;
            for step in 0..24 {
                let a = f64::from(step) * std::f64::consts::TAU / 24.0;
                out.rect(x + (a.cos() * f64::from(r)).round() as i32, y + (a.sin() * f64::from(r)).round() as i32, 1, 1, colour);
            }
            dot(out);
        }
        4 => {
            cross(out, 1, false);
            dot(out);
        }
        _ => {
            cross(out, 0, true);
            dot(out);
        }
    }
}

/// Your own player, moving as you do, with what you wear and hold listed below.
pub fn mirror(out: &mut Writer, f: &Frame, picks: &Choices) {
    let (wide, tall) = if picks[MIRROR_SIZE] == 1 { (70, 96) } else { (54, 72) };
    let held = (f.vitals.tool_left, f.vitals.tool_max);
    // slot 4 is the main hand
    let kit: Vec<(u8, i32, i32)> = f
        .armor
        .iter()
        .chain([&held])
        .enumerate()
        .filter(|(_, (_, max))| *max > 0)
        .map(|(slot, &(left, max))| (slot as u8, left, max))
        .collect();
    let height = tall + kit.len() as i32 * 17 + 4;
    let (x, y) = match picks[MIRROR_SPOT] {
        1 => (4, f.height - height - 4),
        2 => (f.width - wide - 4, (f.height - height) / 2),
        _ => (f.width - wide - 4, f.height - height - 4),
    };
    let y = y.max(4);
    out.rect(x, y, wide, height, 0x6016_1210);
    out.rect(x, y, wide, 1, accent());
    out.model(x, y + 1, wide, tall);
    for (n, (slot, left, max)) in kit.into_iter().enumerate() {
        let row = y + tall + 2 + n as i32 * 17;
        out.item(slot, x + 3, row);
        let share = (f64::from(left) / f64::from(max)).clamp(0.0, 1.0);
        let colour = if share > 0.5 { 0xff55_ff55 } else if share > 0.2 { 0xffff_ff55 } else { 0xffff_5555 };
        out.text(x + 22, row + 3, colour, false, &left.to_string());
        out.rect(x + 22, row + 13, wide - 26, 2, 0xff30_2a28);
        out.rect(x + 22, row + 13, (share * f64::from(wide - 26)).ceil() as i32, 2, colour);
    }
}

/// A living thing in view: where the top of it is, and how it is doing.
pub struct Mob {
    pub id: i32,
    pub at: [f64; 3],
    pub health: f32,
    pub most: f32,
    /// within reach, the only time anything is drawn for it
    pub near: bool,
}

/// Where the game is being looked at from; angles and field of view in degrees.
#[derive(Default)]
pub struct View {
    pub at: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
}

impl View {
    /// The point on a screen of this size where `p` shows, and how far ahead it
    /// is; nothing when it is behind.
    pub fn project(&self, p: [f64; 3], width: i32, height: i32) -> Option<(i32, i32, f64)> {
        let (sy, cy) = f64::from(self.yaw).to_radians().sin_cos();
        let (sp, cp) = f64::from(self.pitch).to_radians().sin_cos();
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        let ahead = [-sy * cp, -sp, cy * cp];
        let right = [-cy, 0.0, -sy];
        let up = [-right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1]];
        let along = |axis: [f64; 3]| d[0] * axis[0] + d[1] * axis[1] + d[2] * axis[2];
        let depth = along(ahead);
        if depth < 0.2 || self.fov < 1.0 {
            return None;
        }
        let focal = f64::from(height) / 2.0 / (f64::from(self.fov).to_radians() / 2.0).tan();
        let x = f64::from(width) / 2.0 + along(right) / depth * focal;
        let y = f64::from(height) / 2.0 - along(up) / depth * focal;
        Some((x.round() as i32, y.round() as i32, depth))
    }
}

/// Health over the heads of what is in view, and the hits landing on them and you.
#[derive(Default)]
pub struct Damage {
    /// health last seen, and the last hit as amount and time
    seen: HashMap<i32, (f32, Option<(f32, u64)>)>,
    own: Option<f32>,
    taken: Option<(f32, u64)>,
}

/// A small square over each ore, with the distance for the one being looked at.
pub fn ores(out: &mut Writer, f: &Frame) {
    let mut aimed: Option<(i32, i32, i32, f64)> = None;
    for &(at, colour) in &f.ores {
        let Some((x, y, depth)) = f.view.project(at, f.width, f.height) else { continue };
        if x < 0 || x > f.width || y < 0 || y > f.height {
            continue;
        }
        out.rect(x - 3, y - 3, 6, 6, 0xc000_0000);
        out.rect(x - 2, y - 2, 4, 4, colour);
        let off = (x - f.width / 2).pow(2) + (y - f.height / 2).pow(2);
        if off < 24 * 24 && aimed.is_none_or(|best| off < best.0) {
            aimed = Some((off, x, y, depth));
        }
    }
    if let Some((_, x, y, depth)) = aimed {
        out.text(x, y + 6, 0xffff_ffff, true, &format!("{depth:.0}m"));
    }
}

/// How long after the last hit anything stays on screen.
const SHOWN_MS: u64 = 4000;

impl Damage {
    pub fn draw(&mut self, out: &mut Writer, f: &Frame, bars: bool, numbers: bool) {
        let now = f.now_ms;
        let age = |hit: Option<(f32, u64)>| {
            hit.map(|(n, at)| (n, now.saturating_sub(at))).filter(|&(_, age)| age < SHOWN_MS)
        };
        let health = f.vitals.health;
        if let Some(before) = self.own.filter(|&b| b - health > 0.05) {
            self.taken = Some((before - health, now));
        }
        self.own = Some(health);

        for mob in &f.mobs {
            let entry = self.seen.entry(mob.id).or_insert((mob.health, None));
            if entry.0 - mob.health > 0.05 {
                entry.1 = Some((entry.0 - mob.health, now));
            }
            entry.0 = mob.health;
            // nothing for the unhurt, the long unhurt, or anything out of reach
            let Some((amount, since)) = age(entry.1).filter(|_| mob.near) else { continue };
            let Some((x, y, _)) = f.view.project(mob.at, f.width, f.height) else { continue };
            if x < 0 || x > f.width || y < 0 || y > f.height {
                continue;
            }
            if bars {
                let share = f64::from(mob.health / mob.most.max(1.0)).clamp(0.0, 1.0);
                let colour = if share > 0.5 { 0xff55_ff55 } else if share > 0.2 { 0xffff_ff55 } else { 0xffff_5555 };
                out.rect(x - 16, y - 4, 32, 4, 0xc000_0000);
                out.rect(x - 15, y - 3, (share * 30.0).ceil() as i32, 2, colour);
                out.text(x, y - 14, 0xffff_ffff, true, &format!("{:.0}/{:.0}", mob.health.ceil(), mob.most));
            }
            if numbers {
                // rises for a moment, then rests beside the head
                let rise = (since / 60).min(12) as i32;
                out.text(x + 26, y - 6 - rise, 0xffff_aa33, true, &format!("-{amount:.1}"));
            }
        }
        self.seen.retain(|id, _| f.mobs.iter().any(|m| m.id == *id));

        if let Some((amount, since)) = age(self.taken).filter(|_| numbers) {
            let (x, y) = (f.width / 2, f.height / 2);
            out.text(x - 18, y - 12 - (since / 90).min(10) as i32, 0xffff_5555, true, &format!("-{amount:.1}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::View;

    #[test]
    fn projects_into_the_screen() {
        // looking south from the origin
        let view = View { at: [0.0; 3], yaw: 0.0, pitch: 0.0, fov: 90.0 };
        let (x, y, depth) = view.project([0.0, 0.0, 10.0], 400, 200).unwrap();
        assert_eq!((x, y), (200, 100));
        assert!((depth - 10.0).abs() < 1e-9);
        // west is on the right hand, up is up
        let (x, y, _) = view.project([-1.0, 1.0, 10.0], 400, 200).unwrap();
        assert!(x > 200 && y < 100);
        assert!(view.project([0.0, 0.0, -10.0], 400, 200).is_none());
        // looking down, a point level with the eye rises on screen
        let down = View { pitch: 30.0, ..view };
        assert!(down.project([0.0, 0.0, 10.0], 400, 200).unwrap().1 < 100);
    }
}
