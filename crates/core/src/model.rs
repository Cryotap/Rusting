//! Solid cosmetics. Every shape is built here from boxes and flat quads, so the
//! game and the launcher preview draw exactly the same thing.
//!
//! Units are model pixels. Each part has the player's own joint as its origin,
//! with x to the player's left, y up and z out of the face.

use crate::cosmetics::cape_texture;
use std::f32::consts::TAU;

/// Which part of the player a quad is fixed to.
pub const HEAD: u8 = 0;
pub const BODY: u8 = 1;
pub const RIGHT_ARM: u8 = 2;
pub const LEFT_ARM: u8 = 3;
pub const RIGHT_LEG: u8 = 4;
pub const LEFT_LEG: u8 = 5;

/// Animations repeat after this many ticks.
pub const LOOP: f32 = 160.0;

type V = [f32; 3];

#[derive(Clone, Copy)]
pub struct Quad {
    pub part: u8,
    pub corners: [V; 4],
    pub normal: V,
    pub rgb: u32,
    /// lit from within, so it shows at night
    pub glow: bool,
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
    Z,
}

fn turn(p: V, axis: Axis, angle: f32, pivot: V) -> V {
    let (s, c) = angle.sin_cos();
    let [x, y, z] = [p[0] - pivot[0], p[1] - pivot[1], p[2] - pivot[2]];
    let [x, y, z] = match axis {
        Axis::X => [x, y * c - z * s, y * s + z * c],
        Axis::Y => [x * c + z * s, y, z * c - x * s],
        Axis::Z => [x * c - y * s, x * s + y * c, z],
    };
    [x + pivot[0], y + pivot[1], z + pivot[2]]
}

/// A wave that completes `cycles` whole turns per loop, so it never jumps.
fn wave(t: f32, cycles: f32, offset: f32) -> f32 {
    (TAU * cycles * t / LOOP + offset).sin()
}

struct Mesh {
    quads: Vec<Quad>,
    part: u8,
}

impl Mesh {
    /// A box by centre and size, turned about pivots in the order given.
    fn solid(&mut self, centre: V, size: V, rgb: u32, glow: bool, turns: &[(Axis, f32, V)]) {
        let h = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
        for axis in 0..3 {
            for side in [-1.0f32, 1.0] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let corner = |a: f32, b: f32| {
                    let mut p = centre;
                    p[axis] += side * h[axis];
                    p[u] += a * h[u];
                    p[v] += b * h[v];
                    turns.iter().fold(p, |p, &(ax, angle, pivot)| turn(p, ax, angle, pivot))
                };
                let mut normal = [0.0; 3];
                normal[axis] = side;
                let normal = turns.iter().fold(normal, |n, &(ax, angle, _)| turn(n, ax, angle, [0.0; 3]));
                // wound anticlockwise seen from outside
                let mut corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                if side < 0.0 {
                    corners.reverse();
                }
                self.quads.push(Quad { part: self.part, corners, normal, rgb, glow });
            }
        }
    }

    fn cube(&mut self, centre: V, size: f32, rgb: u32, glow: bool) {
        self.solid(centre, [size; 3], rgb, glow, &[]);
    }
}

fn halo(m: &mut Mesh, t: f32) {
    m.part = HEAD;
    let y = 11.0 + wave(t, 2.0, 0.0) * 0.5;
    for i in 0..16 {
        let a = TAU * i as f32 / 16.0 + TAU * t / LOOP;
        let rgb = if i % 2 == 0 { 0xffd873 } else { 0xf2b84b };
        m.solid([a.cos() * 4.0, y, a.sin() * 4.0], [1.0, 0.8, 1.7], rgb, true, &[(Axis::Y, -a, [a.cos() * 4.0, y, a.sin() * 4.0])]);
    }
}

fn crown(m: &mut Mesh, t: f32) {
    m.part = HEAD;
    for (centre, size) in [([0.0, 8.4, 4.25], [9.0, 1.4, 0.5]), ([0.0, 8.4, -4.25], [9.0, 1.4, 0.5]),
                           ([4.25, 8.4, 0.0], [0.5, 1.4, 8.0]), ([-4.25, 8.4, 0.0], [0.5, 1.4, 8.0])] {
        m.solid(centre, size, 0x6b2d16, false, &[]);
    }
    for i in 0..12 {
        let a = TAU * i as f32 / 12.0;
        // points sit on the square band, not on a circle
        let reach = 4.25 / a.cos().abs().max(a.sin().abs());
        let flame = 1.6 + wave(t, 11.0, i as f32 * 2.1) * 0.7;
        let (x, z) = (a.cos() * reach, a.sin() * reach);
        m.solid([x, 9.1 + flame / 2.0, z], [0.9, flame, 0.9], 0xff6a2a, true, &[]);
        m.cube([x, 9.4 + flame, z], 0.5, 0xffc04a, true);
    }
}

fn wings(m: &mut Mesh, t: f32) {
    m.part = BODY;
    let flap = 0.25 + wave(t, 5.0, 0.0) * 0.3;
    for side in [-1.0f32, 1.0] {
        let root = [side * 1.2, -3.0, -2.6];
        // swung backwards about the shoulder, mirrored for each side
        let swing = [(Axis::Y, side * flap, root)];
        for (i, &(out, up)) in [(2.5, 1.2), (5.5, 3.0), (8.5, 4.0), (11.5, 3.6), (14.0, 2.2)].iter().enumerate() {
            m.solid([side * (1.2 + out), -3.0 + up, -2.8], [3.2, 1.1, 0.8], 0x8a4a26, false, &swing);
            // plates hang from the strut, longest in the middle
            let drop = [6.0, 8.5, 9.0, 7.5, 5.0][i];
            let rgb = [0xb7652f, 0xa65a2b, 0x94502a, 0x834627, 0x723d22][i];
            m.solid([side * (1.2 + out), -3.0 + up - drop / 2.0 - 0.4, -2.8], [2.6, drop, 0.35], rgb, false, &swing);
            m.solid([side * (1.2 + out), -3.0 + up - drop - 0.6, -2.8], [1.4, 0.9, 0.4], 0xd08a4c, false, &swing);
        }
        // a cog drives each wing
        let cog = [root[0], root[1], -3.1];
        for spoke in 0..4 {
            let spin = side * TAU * 2.0 * t / LOOP + spoke as f32 * TAU / 8.0;
            m.solid(cog, [3.4, 0.8, 0.6], 0x9a9ea6, false, &[(Axis::Z, spin, cog)]);
        }
        m.cube(cog, 1.2, 0x4c4f55, false);
    }
}

/// The cloth hangs in five hinged strips, each leaning a little more than the last.
fn cloak(m: &mut Mesh, t: f32) {
    m.part = BODY;
    let texture = cape_texture();
    let mut top = [0.0, -0.3, -2.3];
    let mut lean = 0.08;
    for strip in 0..5usize {
        lean += 0.035 + wave(t, 4.0, -(strip as f32) * 0.8) * 0.035;
        let (s, c) = lean.sin_cos();
        let down = [0.0, -c, -s];
        let back = [0.0, s, -c];
        let at = |x: f32, row: f32, depth: f32| {
            [x, top[1] + down[1] * row + back[1] * depth, top[2] + down[2] * row + back[2] * depth]
        };
        for row in 0..3 {
            for col in 0..10usize {
                let v = 1 + strip * 3 + row;
                let i = (v * 64 + 1 + col) * 4;
                let rgb = u32::from(texture[i]) << 16 | u32::from(texture[i + 1]) << 8 | u32::from(texture[i + 2]);
                let x = 5.0 - col as f32;
                let (a, b) = (row as f32 * 1.1, row as f32 * 1.1 + 1.1);
                // outer face, seen from behind
                m.quads.push(Quad { part: BODY, normal: back, rgb, glow: false,
                    corners: [at(x - 1.0, a, 0.4), at(x, a, 0.4), at(x, b, 0.4), at(x - 1.0, b, 0.4)] });
                // lining, seen from the front
                m.quads.push(Quad { part: BODY, normal: [0.0, -s, c], rgb: 0x3a1c10, glow: false,
                    corners: [at(x, a, 0.0), at(x - 1.0, a, 0.0), at(x - 1.0, b, 0.0), at(x, b, 0.0)] });
            }
        }
        top = [0.0, top[1] + down[1] * 3.3, top[2] + down[2] * 3.3];
    }
}

fn orbit(m: &mut Mesh, t: f32) {
    m.part = BODY;
    for i in 0..3 {
        let a = TAU * (i as f32 / 3.0 + 2.0 * t / LOOP);
        let c = [a.cos() * 13.0, -7.0 + wave(t, 4.0, i as f32 * 2.0) * 2.0, a.sin() * 13.0];
        let spin = TAU * 6.0 * t / LOOP + i as f32;
        m.solid(c, [1.6, 4.0, 1.6], 0xd8d2cc, false, &[(Axis::Y, spin, c), (Axis::Z, 0.5, c)]);
        m.solid(c, [2.4, 1.6, 2.4], 0xa9a29c, false, &[(Axis::Y, spin + 0.8, c), (Axis::Z, 0.5, c)]);
    }
}

fn aura(m: &mut Mesh, t: f32) {
    m.part = BODY;
    for i in 0..28 {
        let life = (t / LOOP * 4.0 + i as f32 / 28.0).fract();
        let a = i as f32 * 2.4 + TAU * t / LOOP;
        let r = 8.0 + (i % 4) as f32 * 0.8;
        let size = 1.5 * (1.0 - life) + 0.2;
        let rgb = if life < 0.35 { 0xffc04a } else if life < 0.7 { 0xff7a2a } else { 0xb83a1c };
        m.cube([a.cos() * r, -23.0 + life * 30.0, a.sin() * r], size, rgb, true);
    }
}

fn horns(m: &mut Mesh, _t: f32) {
    m.part = HEAD;
    for side in [-1.0f32, 1.0] {
        let pieces = [([3.4, 7.6, 1.0], 2.4, 0x6f737a), ([4.8, 8.6, 1.2], 2.0, 0x80848b),
                      ([5.6, 10.0, 1.6], 1.6, 0x969aa1), ([5.8, 11.3, 2.2], 1.2, 0xb0b4ba),
                      ([5.5, 12.3, 2.9], 0.8, 0xd2d5da)];
        for (c, size, rgb) in pieces {
            m.cube([side * c[0], c[1], c[2]], size, rgb, false);
        }
    }
}

fn fireflies(m: &mut Mesh, t: f32) {
    m.part = BODY;
    for i in 0..5 {
        let n = i as f32;
        let a = TAU * (t / LOOP * if i % 2 == 0 { 1.0 } else { -1.0 } + n * 0.21);
        let c = [a.cos() * (12.0 + n), -8.0 + wave(t, 2.0 + n, n) * 8.0, a.sin() * (11.0 + n)];
        let blink = 0.7 + wave(t, 9.0, n * 1.3) * 0.35;
        m.cube(c, blink, 0xe6ff6a, true);
        let beat = wave(t, 40.0, n) * 0.7;
        for side in [-1.0f32, 1.0] {
            m.solid([c[0] + side * 0.7, c[1] + 0.3, c[2]], [0.9, 0.12, 0.6], 0xbfc4a0, false,
                &[(Axis::Z, side * beat, [c[0], c[1] + 0.3, c[2]])]);
        }
    }
}

fn tail(m: &mut Mesh, t: f32) {
    m.part = BODY;
    let mut p = [0.0, -10.5, -2.4];
    for i in 0..9 {
        let f = i as f32 / 8.0;
        let sway = wave(t, 4.0, -f * 3.0) * 1.1 * f;
        // droops first, then curls up towards the tip
        p = [p[0] + sway, p[1] - 1.5 + f * f * 3.2, p[2] - 1.5];
        let size = 2.2 - f * 1.1;
        m.cube(p, size, if i % 2 == 0 { 0xc9a24a } else { 0x8f7230 }, false);
    }
    for spoke in 0..4 {
        let spin = TAU * 3.0 * t / LOOP + spoke as f32 * TAU / 8.0;
        m.solid(p, [3.6, 0.7, 0.7], 0xe0bd66, false, &[(Axis::Z, spin, p)]);
    }
}

fn tophat(m: &mut Mesh, _t: f32) {
    m.part = HEAD;
    m.solid([0.0, 8.3, 0.0], [11.0, 0.7, 11.0], 0x1f1c1b, false, &[]);
    m.solid([0.0, 9.3, 0.0], [7.4, 1.4, 7.4], 0x8f2a22, false, &[]);
    m.solid([0.0, 12.4, 0.0], [7.0, 4.8, 7.0], 0x2a2624, false, &[]);
    m.cube([2.4, 9.3, 3.7], 1.0, 0xd9a441, false);
}

fn mask(m: &mut Mesh, _t: f32) {
    m.part = HEAD;
    m.solid([0.0, 2.2, 4.35], [8.4, 3.6, 0.6], 0x777b83, false, &[]);
    m.solid([0.0, 4.3, 4.45], [8.6, 0.7, 0.8], 0x9a9ea6, false, &[]);
    for x in [-2.4f32, -0.8, 0.8, 2.4] {
        m.solid([x, 1.7, 4.75], [0.5, 2.0, 0.3], 0x35373c, false, &[]);
    }
    for side in [-1.0f32, 1.0] {
        m.solid([side * 4.25, 3.0, 1.0], [0.4, 1.0, 7.0], 0x4c4f55, false, &[]);
        m.cube([side * 3.7, 3.4, 4.75], 0.7, 0xc9ccd2, false);
    }
}

fn scarf(m: &mut Mesh, t: f32) {
    m.part = BODY;
    for (c, s) in [([0.0, -0.6, 2.5], [9.4, 2.2, 1.0]), ([0.0, -0.6, -2.5], [9.4, 2.2, 1.0]),
                   ([4.2, -0.3, 0.0], [1.0, 1.6, 4.2]), ([-4.2, -0.3, 0.0], [1.0, 1.6, 4.2])] {
        m.solid(c, s, 0xc0262c, false, &[]);
    }
    for i in 0..5 {
        let y = -2.4 - i as f32 * 1.7;
        let lift = 0.05 + (wave(t, 4.0, -(i as f32) * 0.7) + 1.0) * 0.045 * i as f32;
        let rgb = if i % 2 == 0 { 0xa81f26 } else { 0xc0262c };
        m.solid([2.2, y, 3.0], [2.4, 1.7, 0.6], rgb, false, &[(Axis::X, -lift, [2.2, -1.5, 3.0])]);
    }
}

fn moth(m: &mut Mesh, t: f32) {
    m.part = BODY;
    let c = [-11.0 + wave(t, 2.0, 0.0) * 1.5, 2.0 + wave(t, 5.0, 1.0) * 1.6, 0.0];
    m.solid(c, [1.4, 1.4, 3.2], 0x8a6b3e, false, &[]);
    m.cube([c[0], c[1] + 0.3, c[2] + 2.1], 1.4, 0xa9844f, false);
    let beat = wave(t, 10.0, 0.0) * 0.9;
    for side in [-1.0f32, 1.0] {
        let hinge = [c[0] + side * 0.6, c[1] + 0.4, c[2]];
        let flap = [(Axis::Z, side * beat, hinge)];
        m.solid([c[0] + side * 2.8, c[1] + 0.4, c[2] + 0.6], [4.4, 0.25, 2.8], 0xf1ddb0, false, &flap);
        m.solid([c[0] + side * 2.2, c[1] + 0.4, c[2] - 1.7], [3.2, 0.25, 1.9], 0xd9b36c, false, &flap);
        m.solid([c[0] + side * 3.3, c[1] + 0.6, c[2] + 0.6], [1.1, 0.2, 1.1], 0x6e4128, false, &flap);
        m.solid([c[0] + side * 0.6, c[1] + 1.6, c[2] + 3.0], [0.2, 1.8, 0.2], 0x4a3822, false,
            &[(Axis::Z, -side * 0.5, [c[0], c[1] + 0.8, c[2] + 3.0])]);
    }
}

fn frost(m: &mut Mesh, t: f32) {
    m.part = BODY;
    for i in 0..10 {
        let a = TAU * (i as f32 / 10.0 - t / LOOP);
        let c = [a.cos() * 11.0, -22.0 + wave(t, 3.0, i as f32) * 1.2, a.sin() * 11.0];
        let tall = if i % 2 == 0 { 4.5 } else { 2.8 };
        m.solid(c, [1.2, tall, 1.2], 0xa8e8ff, true, &[(Axis::Y, -a, c), (Axis::X, 0.3, c)]);
    }
    for i in 0..14 {
        let life = (t / LOOP * 3.0 + i as f32 / 14.0).fract();
        let a = i as f32 * 2.4;
        m.cube([a.cos() * 9.0, -6.0 - life * 17.0, a.sin() * 9.0], 0.6, 0xeaf9ff, true);
    }
}

type Shape = fn(&mut Mesh, f32);

/// Indexed by the bit in `cosmetics::WORN`; the trail is particles only.
const SHAPES: [Option<Shape>; 15] = [
    Some(halo), Some(crown), Some(wings), None, Some(cloak),
    Some(orbit), Some(aura), Some(horns), Some(fireflies), Some(tail),
    Some(tophat), Some(mask), Some(scarf), Some(moth), Some(frost),
];

pub fn build(mask: u16, ticks: f32) -> Vec<Quad> {
    let mut mesh = Mesh { quads: Vec::new(), part: BODY };
    let t = ticks.rem_euclid(LOOP);
    for (bit, shape) in SHAPES.iter().enumerate() {
        if let Some(shape) = shape.filter(|_| mask & (1 << bit) != 0) {
            shape(&mut mesh, t);
        }
    }
    mesh.quads
}

/// The outer skin layer as raised pixels: for each part, where its box sits and
/// where its overlay is found in the skin.
pub fn skin_layers(rgba: &[u8], slim: bool) -> Vec<Quad> {
    if rgba.len() != 64 * 64 * 4 {
        return Vec::new();
    }
    let arm = if slim { 3 } else { 4 };
    let w = arm as f32;
    // part, box minimum corner, size in pixels, overlay origin, inflation
    let boxes: [(u8, V, [usize; 3], [usize; 2], f32); 6] = [
        (HEAD, [-4.0, 0.0, -4.0], [8, 8, 8], [32, 0], 0.6),
        (BODY, [-4.0, -12.0, -2.0], [8, 12, 4], [16, 32], 0.45),
        (RIGHT_ARM, [1.0 - w, -10.0, -2.0], [arm, 12, 4], [40, 32], 0.45),
        (LEFT_ARM, [-1.0, -10.0, -2.0], [arm, 12, 4], [48, 48], 0.45),
        (RIGHT_LEG, [-2.0, -12.0, -2.0], [4, 12, 4], [0, 32], 0.45),
        (LEFT_LEG, [-2.0, -12.0, -2.0], [4, 12, 4], [0, 48], 0.45),
    ];
    let mut mesh = Mesh { quads: Vec::new(), part: BODY };
    for (part, low, [sx, sy, sz], [u, v], out) in boxes {
        mesh.part = part;
        // where each face starts in the unfolded box, and how its pixels map to space
        type Place = fn(usize, usize, [usize; 3]) -> [usize; 3];
        let faces: [(usize, usize, usize, usize, usize, bool, Place); 6] = [
            (sz, sz, sx, sy, 2, true, |i, j, s| [i, s[1] - 1 - j, s[2]]),
            (sz + sx + sz, sz, sx, sy, 2, false, |i, j, s| [s[0] - 1 - i, s[1] - 1 - j, 0]),
            (0, sz, sz, sy, 0, false, |i, j, s| [0, s[1] - 1 - j, i]),
            (sz + sx, sz, sz, sy, 0, true, |i, j, s| [s[0], s[1] - 1 - j, s[2] - 1 - i]),
            (sz, 0, sx, sz, 1, true, |i, j, s| [i, s[1], j]),
            (sz + sx, 0, sx, sz, 1, false, |i, j, _| [i, 0, j]),
        ];
        for (fu, fv, fw, fh, axis, positive, place) in faces {
            for j in 0..fh {
                for i in 0..fw {
                    let at = ((v + fv + j) * 64 + u + fu + i) * 4;
                    if rgba[at + 3] < 128 {
                        continue;
                    }
                    let rgb = u32::from(rgba[at]) << 16 | u32::from(rgba[at + 1]) << 8 | u32::from(rgba[at + 2]);
                    let cell = place(i, j, [sx, sy, sz]);
                    let mut centre = [0.0; 3];
                    let mut size = [1.0; 3];
                    for k in 0..3 {
                        centre[k] = low[k] + cell[k] as f32 + 0.5;
                    }
                    centre[axis] = low[axis] + cell[axis] as f32 + if positive { out / 2.0 } else { -out / 2.0 };
                    size[axis] = out;
                    mesh.solid(centre, size, rgb, false, &[]);
                }
            }
        }
    }
    mesh.quads
}

/// Where each part's joint sits for someone standing still, feet at the origin.
const JOINTS: [V; 6] = [[0.0, 24.0, 0.0], [0.0, 24.0, 0.0], [-5.0, 22.0, 0.0],
                        [5.0, 22.0, 0.0], [-1.9, 12.0, 0.0], [1.9, 12.0, 0.0]];

/// A sample outer layer, so the preview has something to raise.
fn sample_skin() -> Vec<u8> {
    let mut skin = vec![0u8; 64 * 64 * 4];
    let mut paint = |x0: usize, y0: usize, w: usize, h: usize, rgb: [u8; 3]| {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let at = (y * 64 + x) * 4;
                let shade = ((x * 7 + y * 13) % 5) as u8 * 4;
                skin[at..at + 4].copy_from_slice(&[rgb[0] + shade, rgb[1] + shade, rgb[2] + shade, 255]);
            }
        }
    };
    // hair on top, sides and back, then a jacket and cuffs
    paint(40, 0, 8, 8, [70, 46, 30]);
    paint(32, 8, 8, 3, [70, 46, 30]);
    paint(40, 8, 8, 2, [70, 46, 30]);
    paint(48, 8, 16, 5, [70, 46, 30]);
    paint(20, 36, 2, 12, [40, 90, 92]);
    paint(26, 36, 2, 12, [40, 90, 92]);
    paint(32, 36, 8, 12, [40, 90, 92]);
    paint(40, 36, 16, 4, [40, 90, 92]);
    paint(48, 52, 16, 4, [40, 90, 92]);
    paint(0, 44, 16, 3, [60, 50, 44]);
    paint(0, 60, 16, 3, [60, 50, 44]);
    skin
}

/// A plain standing figure wearing `mask`, everything in one space.
pub fn preview(mask: u16, layers: bool, ticks: f32) -> Vec<Quad> {
    let mut figure = Mesh { quads: Vec::new(), part: HEAD };
    for (part, centre, size, rgb) in [
        (HEAD, [0.0, 4.0, 0.0], [8.0, 8.0, 8.0], 0xc4beb6),
        (BODY, [0.0, -6.0, 0.0], [8.0, 12.0, 4.0], 0x80848a),
        (RIGHT_ARM, [-1.0, -4.0, 0.0], [4.0, 12.0, 4.0], 0xc4beb6),
        (LEFT_ARM, [1.0, -4.0, 0.0], [4.0, 12.0, 4.0], 0xc4beb6),
        (RIGHT_LEG, [0.0, -6.0, 0.0], [4.0, 12.0, 4.0], 0x545860),
        (LEFT_LEG, [0.0, -6.0, 0.0], [4.0, 12.0, 4.0], 0x545860),
    ] {
        figure.part = part;
        figure.solid(centre, size, rgb, false, &[]);
    }
    figure.part = HEAD;
    for x in [-2.0, 2.0] {
        figure.solid([x, 3.5, 4.02], [1.6, 1.2, 0.05], 0x3c3c42, false, &[]);
    }
    let mut quads = figure.quads;
    if layers {
        quads.extend(skin_layers(&sample_skin(), false));
    }
    quads.extend(build(mask, ticks));
    for q in &mut quads {
        let joint = JOINTS[q.part as usize];
        for corner in &mut q.corners {
            for k in 0..3 {
                corner[k] += joint[k];
            }
        }
    }
    if mask & 8 != 0 {
        // the trail stays in the world, so show it as if just walked
        let mut trail = Mesh { quads: Vec::new(), part: BODY };
        for i in 0..6 {
            let age = (i as f32 + ticks / 4.0).rem_euclid(6.0);
            trail.cube([wave(ticks, 6.0, age) * 2.0, 1.5, -5.0 - age * 3.5], 2.2 - age * 0.3, 0xa8481f, true);
        }
        quads.extend(trail.quads);
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward(q: &Quad) -> bool {
        let sub = |a: V, b: V| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (a, b) = (sub(q.corners[1], q.corners[0]), sub(q.corners[2], q.corners[0]));
        let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        n[0] * q.normal[0] + n[1] * q.normal[1] + n[2] * q.normal[2] > 0.0
    }

    #[test]
    fn every_face_points_outwards_and_stays_near_the_player() {
        for bit in 0..15 {
            for t in [0.0, 13.5, 80.0] {
                for q in build(1 << bit, t) {
                    assert!(outward(&q), "bit {bit}");
                    assert!(q.corners.iter().flatten().all(|v| v.abs() < 40.0), "bit {bit}");
                }
            }
        }
    }

    #[test]
    fn only_painted_overlay_pixels_are_raised() {
        let mut skin = vec![0u8; 64 * 64 * 4];
        assert!(skin_layers(&skin, false).is_empty());
        // one pixel on the front of the hat layer
        let at = (8 * 64 + 40) * 4;
        skin[at..at + 4].copy_from_slice(&[255, 0, 0, 255]);
        let quads = skin_layers(&skin, false);
        assert_eq!(quads.len(), 6);
        assert!(quads.iter().all(|q| q.part == HEAD && outward(q)));
    }
}
