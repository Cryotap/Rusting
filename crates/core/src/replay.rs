//! Ghost replays: where the players around you were, tick by tick.
//! Positions are stored in 1/64 block steps as zig-zag deltas, so a standing
//! player costs a few bytes per tick.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;

const MAGIC: &[u8; 4] = b"RRP1";
const MAX_FILE: u64 = 64 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sample {
    pub id: [u8; 16],
    pub pos: [f64; 3],
}

fn put(out: &mut Vec<u8>, v: i64) {
    let mut z = ((v << 1) ^ (v >> 63)) as u64;
    while z >= 0x80 {
        out.push(z as u8 | 0x80);
        z >>= 7;
    }
    out.push(z as u8);
}

fn get(buf: &[u8], at: &mut usize) -> Option<i64> {
    let mut z = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*at)?;
        *at += 1;
        z |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some((z >> 1) as i64 ^ -((z & 1) as i64));
        }
    }
    None
}

#[derive(Default)]
pub struct Recorder {
    data: Vec<u8>,
    ids: HashMap<[u8; 16], (i64, [i64; 3])>,
}

impl Recorder {
    pub fn push(&mut self, tick: &[Sample]) {
        if self.data.len() as u64 >= MAX_FILE {
            return;
        }
        let tick = &tick[..tick.len().min(64)];
        put(&mut self.data, tick.len() as i64);
        for s in tick {
            let next = self.ids.len() as i64;
            let (index, last) = self.ids.entry(s.id).or_insert((next, [0; 3]));
            put(&mut self.data, *index);
            if *index == next {
                self.data.extend_from_slice(&s.id);
            }
            for (axis, prev) in last.iter_mut().enumerate() {
                let q = (s.pos[axis] * 64.0).round() as i64;
                put(&mut self.data, q.wrapping_sub(*prev));
                *prev = q;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::File::create(path)?;
        f.write_all(MAGIC)?;
        f.write_all(&self.data)
    }
}

pub fn decode(bytes: &[u8]) -> Option<Vec<Vec<Sample>>> {
    let buf = bytes.strip_prefix(MAGIC)?;
    let mut at = 0;
    let mut ids: Vec<([u8; 16], [i64; 3])> = Vec::new();
    let mut ticks = Vec::new();
    while at < buf.len() {
        let count = get(buf, &mut at)?;
        if !(0..=64).contains(&count) {
            return None;
        }
        let mut tick = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let index = usize::try_from(get(buf, &mut at)?).ok()?;
            if index == ids.len() {
                let id = buf.get(at..at + 16)?.try_into().ok()?;
                at += 16;
                ids.push((id, [0; 3]));
            }
            let (id, last) = ids.get_mut(index)?;
            for v in last.iter_mut() {
                *v = v.wrapping_add(get(buf, &mut at)?);
            }
            tick.push(Sample { id: *id, pos: last.map(|v| v as f64 / 64.0) });
        }
        ticks.push(tick);
    }
    Some(ticks)
}

pub fn load(path: &Path) -> Option<Vec<Vec<Sample>>> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE + 4096 {
        return None;
    }
    decode(&std::fs::read(path).ok()?)
}

/// Top-down map of every recorded path.
pub fn to_svg(ticks: &[Vec<Sample>]) -> String {
    let all = ticks.iter().flatten();
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    for s in all {
        for (k, v) in [s.pos[0], s.pos[2]].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
    }
    if lo[0] > hi[0] {
        return "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".into();
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(8.0);
    let mut paths: Vec<([u8; 16], String)> = Vec::new();
    for s in ticks.iter().flatten() {
        let p = format!("{:.1},{:.1} ", (s.pos[0] - lo[0]) / span * 780.0 + 10.0, (s.pos[2] - lo[1]) / span * 780.0 + 10.0);
        match paths.iter_mut().find(|(id, _)| *id == s.id) {
            Some((_, line)) => line.push_str(&p),
            None => paths.push((s.id, p)),
        }
    }
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 800 800\"><rect width=\"800\" height=\"800\" fill=\"#16120f\"/>",
    );
    for (i, (_, points)) in paths.iter().enumerate() {
        let colour = ["#d96b32", "#6fb3b8", "#e8c468", "#b98ad6"][i % 4];
        svg += &format!("<polyline points=\"{points}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"2\"/>");
    }
    svg + "</svg>"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let a = Sample { id: [1; 16], pos: [10.5, 64.0, -3.25] };
        let b = Sample { id: [2; 16], pos: [-30000000.0, -64.0, 0.0] };
        let ticks = vec![vec![a], vec![a, b], vec![], vec![b]];
        let mut rec = Recorder::default();
        ticks.iter().for_each(|t| rec.push(t));
        let mut file = MAGIC.to_vec();
        file.extend_from_slice(&rec.data);
        assert_eq!(decode(&file), Some(ticks));
        assert_eq!(decode(&file[..file.len() - 1]), None);
    }
}
