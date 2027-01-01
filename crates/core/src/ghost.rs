//! The schematic drawn as see-through shapes standing where the blocks belong.
//! Each face is projected here and filled a row at a time with plain
//! rectangles, which every game version can draw.

use crate::hud::Frame;
use crate::wire::Writer;

/// Rectangles one frame may spend; the furthest blocks give way first.
const BUDGET: usize = 10_000;

/// A box inside one block, as its two opposite corners.
type Part = ([f64; 3], [f64; 3]);

static FULL: &[Part] = &[([0.0; 3], [1.0; 3])];
static SLAB: &[Part] = &[([0.0; 3], [1.0, 0.5, 1.0])];
static STAIRS: &[Part] = &[([0.0; 3], [1.0, 0.5, 1.0]), ([0.0, 0.5, 0.0], [1.0, 1.0, 0.5])];
static FLAT: &[Part] = &[([0.0; 3], [1.0, 0.1, 1.0])];
static HATCH: &[Part] = &[([0.0; 3], [1.0, 0.19, 1.0])];
static POST: &[Part] = &[([0.38, 0.0, 0.38], [0.62, 1.0, 0.62])];
static SMALL: &[Part] = &[([0.4, 0.0, 0.4], [0.6, 0.6, 0.6])];
static DOOR: &[Part] = &[([0.0; 3], [1.0, 1.0, 0.19])];
static CHEST: &[Part] = &[([0.06, 0.0, 0.06], [0.94, 0.88, 0.94])];

/// Roughly how a block is built, going by its name.
fn shape(name: &str) -> &'static [Part] {
    let name = name.trim_start_matches("minecraft:");
    let ends = |tails: &[&str]| tails.iter().any(|t| name.ends_with(t));
    if ends(&["_slab"]) {
        SLAB
    } else if ends(&["_stairs"]) {
        STAIRS
    } else if ends(&["_carpet", "_pressure_plate", "rail"]) || name == "snow" || name == "redstone_wire" {
        FLAT
    } else if ends(&["_trapdoor"]) {
        HATCH
    } else if ends(&["_door"]) {
        DOOR
    } else if ends(&["_fence", "_wall", "_pane", "iron_bars", "chain", "end_rod"]) {
        POST
    } else if ends(&["torch", "lantern", "_button", "lever", "_sapling", "flower_pot", "candle"]) {
        SMALL
    } else if ends(&["chest"]) {
        CHEST
    } else {
        FULL
    }
}

/// One side of a box: which axis it faces, whether it is the high side, and how
/// brightly it is lit, out of 100.
const SIDES: [(usize, bool, u32); 6] =
    [(1, true, 100), (1, false, 45), (2, false, 78), (2, true, 78), (0, false, 62), (0, true, 62)];

struct Face {
    corners: [(i32, i32); 4],
    argb: u32,
    edge: u32,
    depth: f64,
}

/// Draws every ghost. `look` gives a block's name and colour by its number.
pub fn draw<'a>(out: &mut Writer, f: &Frame, look: impl Fn(u16) -> Option<(&'a str, u32)>) {
    let Some(lowest) = f.ghosts.iter().map(|g| g.at[1]).min() else { return };
    // full cubes hide the sides they share with each other
    let solid: std::collections::HashSet<[i32; 3]> = f
        .ghosts
        .iter()
        .filter(|g| look(g.kind).is_some_and(|(name, _)| std::ptr::eq(shape(name), FULL)))
        .map(|g| g.at)
        .collect();
    let mut faces: Vec<Face> = Vec::new();
    let mut spent = 0;
    // nearest first, so that is what the budget goes on
    for g in &f.ghosts {
        let Some((name, colour)) = look(g.kind) else { continue };
        let colour = if g.wrong { 0x00ff_3030 } else { colour };
        let (inside, border): (u32, u32) = if g.at[1] == lowest { (0x70, 0xd0) } else { (0x38, 0x80) };
        for &(low, high) in shape(name) {
            for &(axis, top, light) in &SIDES {
                let plane = f64::from(g.at[axis]) + if top { high[axis] } else { low[axis] };
                let seen = if top { f.view.at[axis] > plane } else { f.view.at[axis] < plane };
                let mut beside = g.at;
                beside[axis] = beside[axis].saturating_add(if top { 1 } else { -1 });
                if !seen || solid.contains(&g.at) && solid.contains(&beside) {
                    continue;
                }
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut corners = [(0, 0); 4];
                let mut depth = 0.0;
                let mut all = true;
                for (i, (a, b)) in [(false, false), (true, false), (true, true), (false, true)].into_iter().enumerate() {
                    let mut p = g.at.map(f64::from);
                    p[axis] = plane;
                    p[u] += if a { high[u] } else { low[u] };
                    p[v] += if b { high[v] } else { low[v] };
                    match f.view.project(p, f.width, f.height) {
                        Some((x, y, d)) => {
                            corners[i] = (x, y);
                            depth += d / 4.0;
                        }
                        None => all = false,
                    }
                }
                if !all {
                    continue;
                }
                let tall = corners.iter().map(|c| c.1).max().unwrap_or(0).min(f.height)
                    - corners.iter().map(|c| c.1).min().unwrap_or(0).max(0);
                let wide = corners.iter().map(|c| c.0).max().unwrap_or(0).min(f.width)
                    - corners.iter().map(|c| c.0).min().unwrap_or(0).max(0);
                if tall <= 0 || wide <= 0 {
                    continue;
                }
                spent += (tall / step(tall)) as usize * 3;
                let shaded = [16, 8, 0].iter().fold(0, |c, &s| c | ((colour >> s & 0xff) * light / 100) << s);
                faces.push(Face { corners, argb: inside << 24 | shaded, edge: border << 24 | shaded, depth });
            }
        }
        if spent >= BUDGET {
            break;
        }
    }
    // furthest first, so nearer faces lie over them
    faces.sort_unstable_by(|a, b| b.depth.total_cmp(&a.depth));
    for face in &faces {
        fill(out, f.width, f.height, face);
    }
}

/// How thick each row is: big faces are filled more coarsely.
fn step(tall: i32) -> i32 {
    (tall / 48 + 1).min(6)
}

/// Fills a four-cornered face, with a firmer line around it.
fn fill(out: &mut Writer, width: i32, height: i32, face: &Face) {
    let c = &face.corners;
    let top = c.iter().map(|p| p.1).min().unwrap_or(0);
    let bottom = c.iter().map(|p| p.1).max().unwrap_or(0);
    let step = step(bottom.min(height) - top.max(0));
    let mut y = top.max(0);
    while y < bottom.min(height) {
        let h = step.min(bottom.min(height) - y);
        let middle = f64::from(y) + f64::from(h) / 2.0;
        let (mut left, mut right) = (f64::MAX, f64::MIN);
        for i in 0..4 {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            let (ay, by) = (f64::from(a.1), f64::from(b.1));
            if (ay <= middle && middle < by) || (by <= middle && middle < ay) {
                let x = f64::from(a.0) + (middle - ay) / (by - ay) * f64::from(b.0 - a.0);
                left = left.min(x);
                right = right.max(x);
            }
        }
        if left <= right {
            let (l, r) = ((left.round() as i32).max(0), (right.round() as i32).min(width));
            let rim = y == top || y + h >= bottom || r - l <= 2;
            if r > l && rim {
                out.rect(l, y, r - l, h, face.edge);
            } else if r > l {
                out.rect(l, y, 1, h, face.edge);
                out.rect(l + 1, y, r - l - 2, h, face.argb);
                out.rect(r - 1, y, 1, h, face.edge);
            }
        }
        y += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_follow_the_name() {
        assert!(std::ptr::eq(shape("minecraft:stone"), FULL));
        assert!(std::ptr::eq(shape("minecraft:oak_trapdoor"), HATCH));
        assert!(std::ptr::eq(shape("minecraft:oak_door"), DOOR));
        assert!(std::ptr::eq(shape("minecraft:cobblestone_wall"), POST));
        assert!(std::ptr::eq(shape("minecraft:wall_torch"), SMALL));
        assert!(std::ptr::eq(shape("minecraft:stone_stairs"), STAIRS));
    }

    #[test]
    fn a_face_is_filled_within_the_screen() {
        let mut buf = vec![0u8; 4096];
        let mut out = Writer::new(&mut buf);
        let face = Face { corners: [(-5, -5), (20, -5), (20, 10), (-5, 10)], argb: 1, edge: 2, depth: 1.0 };
        fill(&mut out, 100, 100, &face);
        assert!(out.len() > 0);
    }
}
