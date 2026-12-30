//! The HUD pieces with choices of their own: the live model and the kit under
//! it, the crosshair, how the readouts are written, and the damage indicator.

use crate::hud::Frame;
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

pub const CHOICES: [Choice; 7] = [
    Choice { id: "cross_shape", name: "Crosshair", values: &["Cross", "Dot", "Cross + dot", "Circle", "T shape"] },
    Choice { id: "cross_colour", name: "Crosshair colour", values: &COLOURS },
    Choice { id: "cross_size", name: "Crosshair size", values: &["Small", "Medium", "Large"] },
    Choice { id: "text_colour", name: "Text colour", values: &COLOURS },
    Choice { id: "text_style", name: "Text style", values: &["Plain", "Shadow", "Bold", "Italic"] },
    Choice { id: "mirror_spot", name: "Mirror place", values: &["Bottom right", "Bottom left", "Middle right"] },
    Choice { id: "mirror_size", name: "Mirror size", values: &["Small", "Large"] },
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

/// What you are looking at, and the hits landing on it and on you.
#[derive(Default)]
pub struct Damage {
    name: String,
    health: f32,
    own: Option<f32>,
    /// amount, when
    dealt: Option<(f32, u64)>,
    taken: Option<(f32, u64)>,
}

const SHOWN_MS: u64 = 900;

impl Damage {
    pub fn draw(&mut self, out: &mut Writer, f: &Frame) {
        let (x, y) = (f.width / 2, f.height / 2);
        let health = f.vitals.health;
        if let Some(before) = self.own.filter(|&b| b - health > 0.05) {
            self.taken = Some((before - health, f.now_ms));
        }
        self.own = Some(health);

        match &f.target {
            Some((name, hp, max)) => {
                if *name == self.name && self.health - hp > 0.05 {
                    self.dealt = Some((self.health - hp, f.now_ms));
                }
                self.name.clone_from(name);
                self.health = *hp;
                let share = f64::from(hp / max.max(1.0)).clamp(0.0, 1.0);
                out.text(x, y + 14, 0xffee_e6de, true, &format!("{name}  {:.0}/{:.0}", hp.ceil(), max));
                out.rect(x - 30, y + 24, 60, 3, 0xa000_0000);
                out.rect(x - 30, y + 24, (share * 60.0).ceil() as i32, 3, 0xffff_5555);
            }
            None => self.name.clear(),
        }
        let age = |hit: Option<(f32, u64)>| {
            hit.map(|(n, at)| (n, f.now_ms.saturating_sub(at))).filter(|&(_, age)| age < SHOWN_MS)
        };
        if let Some((amount, age)) = age(self.dealt) {
            out.text(x + 18, y - 12 - (age / 90) as i32, 0xffff_ff55, true, &format!("{amount:.1}"));
        }
        if let Some((amount, age)) = age(self.taken) {
            out.text(x - 18, y - 12 - (age / 90) as i32, 0xffff_5555, true, &format!("-{amount:.1}"));
        }
    }
}
