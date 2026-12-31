//! The cosmetics page's picture: the model drawn in software into runs of flat
//! colour, so it needs nothing from the game beyond filled rectangles.

use crate::model;
use crate::wire::Writer;
use std::f32::consts::{PI, TAU};

/// How far to turn the figure so the cosmetic is on the side facing us.
fn facing(mask: u16) -> f32 {
    // wings, trail, cloak and tail are worn on the back
    match mask {
        4 => PI,
        8 | 512 => PI - 0.9,
        16 => PI - 0.45,
        _ => 0.4,
    }
}

/// The picture as a grid of opaque colours, 0 where there is nothing.
fn picture(mask: u16, layers: bool, w: usize, h: usize, ms: u64) -> Vec<u32> {
    let mut grid = vec![0u32; w * h];
    let sway = ((ms % 16_000) as f32 / 16_000.0 * TAU).sin() * 0.7;
    let (sin, cos) = (facing(mask) + sway).sin_cos();
    // the figure with a hat is about 46 pixels wide and 48 tall
    let scale = (w as f32 / 46.0).min(h as f32 / 48.0);
    let mut faces = Vec::new();
    for q in model::preview(mask, layers, (ms % 8000) as f32 / 50.0) {
        let [nx, ny, nz] = q.normal;
        let near = nz * cos - nx * sin;
        if near <= 0.0 {
            continue;
        }
        let mut depth = 0.0;
        let points = q.corners.map(|[x, y, z]| {
            depth += z * cos - x * sin;
            (w as f32 / 2.0 + (x * cos + z * sin) * scale, h as f32 / 2.0 - (y - 19.0) * scale)
        });
        let sun = ((nx * cos + nz * sin) * 0.35 + ny * 0.6 + near * 0.72).max(0.0);
        let light = if q.glow { 1.0 } else { (0.55 + 0.45 * sun).min(1.0) };
        let shade = |shift: u32| (((q.rgb >> shift) & 255) as f32 * light) as u32;
        faces.push((depth, points, 0xff00_0000 | shade(16) << 16 | shade(8) << 8 | shade(0)));
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, points, colour) in faces {
        fill(&mut grid, w, h, &points, colour);
    }
    grid
}

/// Paints a convex shape, one row of pixel centres at a time.
fn fill(grid: &mut [u32], w: usize, h: usize, points: &[(f32, f32); 4], colour: u32) {
    let top = points.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let bottom = points.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let first = (top - 0.5).ceil().max(0.0) as usize;
    let last = ((bottom - 0.5).floor() + 1.0).clamp(0.0, h as f32) as usize;
    for row in first..last {
        let y = row as f32 + 0.5;
        let (mut from, mut to) = (f32::MAX, f32::MIN);
        for i in 0..4 {
            let (a, b) = (points[i], points[(i + 1) % 4]);
            if (a.1 <= y) != (b.1 <= y) {
                let x = a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0);
                from = from.min(x);
                to = to.max(x);
            }
        }
        let start = (from - 0.5).ceil().max(0.0) as usize;
        let end = ((to - 0.5).floor() + 1.0).clamp(0.0, w as f32) as usize;
        for x in start..end {
            grid[row * w + x] = colour;
        }
    }
}

/// Draws the figure wearing `mask` into the box at (`x`, `y`).
#[allow(clippy::too_many_arguments)]
pub fn draw(out: &mut Writer, mask: u16, layers: bool, x: i32, y: i32, w: i32, h: i32, ms: u64) {
    let (w, h) = (w.max(0) as usize, h.max(0) as usize);
    let grid = picture(mask, layers, w, h, ms);
    for row in 0..h {
        let mut from = 0;
        while from < w {
            let colour = grid[row * w + from];
            let mut to = from + 1;
            while to < w && grid[row * w + to] == colour {
                to += 1;
            }
            if colour != 0 {
                out.rect(x + from as i32, y + row as i32, (to - from) as i32, 1, colour);
            }
            from = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cosmetic_shows_up() {
        let bare = picture(0, false, 120, 140, 0);
        assert!(bare.iter().filter(|p| **p != 0).count() > 500);
        for bit in (0..15).filter(|b| *b != 3) {
            assert_ne!(picture(1 << bit, false, 120, 140, 0), picture(0, false, 120, 140, 0), "cosmetic {bit}");
        }
    }

    #[test]
    fn stays_inside_its_box() {
        let mut grid = vec![0u32; 16];
        fill(&mut grid, 4, 4, &[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)], 7);
        assert!(grid.iter().all(|p| *p == 7));
    }
}
