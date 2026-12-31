//! The ground around you, seen from above. Java sends the colour and height of
//! each block; shading and drawing happen here. It shows terrain only.

use crate::theme::accent;
use crate::wire::{Reader, Writer};

/// Blocks along each side; one block is one point on screen.
pub const SIDE: usize = 48;
/// Room the map takes at the top right, border included.
pub const DEPTH: i32 = SIDE as i32 + 6;

#[derive(Default)]
pub struct Minimap {
    cells: Vec<u32>,
}

/// `colour` made lighter or darker by `percent` of itself.
fn shade(colour: u32, percent: u32) -> u32 {
    let part = |shift: u32| (((colour >> shift) & 0xff) * percent / 100).min(255) << shift;
    0xff00_0000 | part(16) | part(8) | part(0)
}

impl Minimap {
    /// Colours row by row from the north west, each with its height.
    pub fn read(&mut self, r: &mut Reader) -> Option<()> {
        let mut raw = Vec::with_capacity(SIDE * SIDE);
        for _ in 0..SIDE * SIDE {
            raw.push((r.i32()? as u32, r.u16()? as i16));
        }
        // slopes show as light where the ground rises going south
        self.cells = raw
            .iter()
            .enumerate()
            .map(|(i, &(colour, height))| {
                let north = if i < SIDE { height } else { raw[i - SIDE].1 };
                let percent = match height.cmp(&north) {
                    std::cmp::Ordering::Greater => 115,
                    std::cmp::Ordering::Equal => 100,
                    std::cmp::Ordering::Less => 80,
                };
                shade(colour, percent)
            })
            .collect();
        Some(())
    }

    pub fn draw(&self, out: &mut Writer, screen_width: i32, yaw: f32) {
        if self.cells.len() != SIDE * SIDE {
            return;
        }
        let side = SIDE as i32;
        let (x, y) = (screen_width - side - 5, 5);
        out.rect(x - 1, y - 1, side + 2, side + 2, accent());
        for (row, cells) in self.cells.chunks(SIDE).enumerate() {
            // neighbours of one colour are drawn as a single strip
            let mut start = 0;
            for end in 1..=SIDE {
                if end == SIDE || cells[end] != cells[start] {
                    out.rect(x + start as i32, y + row as i32, (end - start) as i32, 1, cells[start]);
                    start = end;
                }
            }
        }
        // you in the middle, with a short tail pointing where you face
        let (cx, cy) = (x + side / 2, y + side / 2);
        let angle = f64::from(yaw).to_radians();
        for step in 1..=4 {
            let at = f64::from(step);
            out.rect(cx - (angle.sin() * at).round() as i32, cy + (angle.cos() * at).round() as i32, 1, 1, 0xffff_ffff);
        }
        out.rect(cx - 1, cy - 1, 3, 3, 0xffff_3333);
        out.text(x + side / 2, y + 1, 0xffff_ffff, true, "N");
    }
}
