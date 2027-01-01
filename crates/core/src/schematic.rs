//! Schematics: reading `.litematic` and `.schem` files, placing one in the
//! world, and drawing what is still to be built. Files come from strangers, so
//! every size in them is checked before it is believed.

use crate::hud::Frame;
use crate::wire::Writer;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MOST_FILE: u64 = 8 << 20;
const MOST_UNPACKED: usize = 48 << 20;
const MOST_VOLUME: i64 = 4_000_000;
/// How far from the player blocks are looked at, and how many at once.
const AROUND: i32 = 51;
const MOST_NEAR: usize = 1024;

/// A non-air block, counted from the schematic's lowest corner.
#[derive(Clone, Copy)]
pub struct Cell {
    pub at: [i32; 3],
    pub kind: u16,
}

#[derive(Default)]
pub struct Schematic {
    pub size: [i32; 3],
    /// block names such as `minecraft:oak_planks`
    pub palette: Vec<String>,
    pub cells: Vec<Cell>,
}

/// The files on offer, the one loaded and where it stands.
#[derive(Default)]
pub struct Work {
    pub folder: PathBuf,
    pub files: Vec<String>,
    pub loaded: Option<(String, Schematic)>,
    /// world position of the lowest corner, once placed
    pub origin: Option<[i32; 3]>,
    pub note: String,
    /// where the player was last seen, and which way they faced
    pub player: ([f64; 3], f32),
    generation: u32,
}

impl Work {
    pub fn refresh(&mut self) {
        let _ = std::fs::create_dir_all(&self.folder);
        self.files = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".litematic") || n.ends_with(".schem"))
            .collect();
        self.files.sort_by_key(|n| n.to_lowercase());
        self.files.truncate(200);
    }

    pub fn load(&mut self, index: usize) {
        let Some(name) = self.files.get(index).cloned() else { return };
        self.generation += 1;
        match read(&self.folder.join(&name)) {
            Some(s) => {
                self.note.clear();
                self.loaded = Some((name, s));
                self.place_here();
            }
            None => {
                self.note = "That file could not be read".into();
                self.unload();
            }
        }
    }

    pub fn unload(&mut self) {
        self.loaded = None;
        self.origin = None;
    }

    /// A new world: what was placed belongs to the last one.
    pub fn leave(&mut self) {
        self.origin = None;
    }

    /// Stands the schematic just in front of the player, centred.
    pub fn place_here(&mut self) {
        let Some((_, s)) = &self.loaded else { return };
        let (pos, yaw) = self.player;
        let [x, y, z] = pos.map(|v| v.floor() as i32);
        let [wide, _, long] = s.size;
        self.origin = Some(match (f64::from(yaw).rem_euclid(360.0) + 45.0) as i32 / 90 % 4 {
            0 => [x - wide / 2, y, z + 2],
            1 => [x - 1 - wide, y, z - long / 2],
            2 => [x - wide / 2, y, z - 1 - long],
            _ => [x + 2, y, z - long / 2],
        });
    }

    pub fn nudge(&mut self, axis: usize, by: i32) {
        if let Some(origin) = &mut self.origin {
            origin[axis] = origin[axis].saturating_add(by);
        }
    }

    /// The reply Java asks for: the block names, then the blocks near `centre`,
    /// closest first. `skip` passes over that many of the closest, so blocks
    /// further out are still reached once the near ones are built.
    pub fn near(&self, centre: [i32; 3], skip: usize, out: &mut Writer) {
        let (palette, cells) = match (&self.loaded, self.origin) {
            (Some((_, s)), Some(origin)) => {
                let mut near: Vec<(i64, [i32; 3], u16)> = s
                    .cells
                    .iter()
                    .filter_map(|c| {
                        let at: [i32; 3] = std::array::from_fn(|i| origin[i].saturating_add(c.at[i]));
                        let d: [i64; 3] = std::array::from_fn(|i| i64::from(at[i]) - i64::from(centre[i]));
                        d.iter()
                            .all(|d| d.abs() <= i64::from(AROUND))
                            .then(|| (d.iter().map(|d| d * d).sum(), at, c.kind))
                    })
                    .collect();
                // only the wanted page is put in order, however big the build is
                let skip = skip.min(near.len());
                if skip > 0 && skip < near.len() {
                    near.select_nth_unstable_by_key(skip, |n| n.0);
                }
                near.drain(..skip);
                if near.len() > MOST_NEAR {
                    near.select_nth_unstable_by_key(MOST_NEAR, |n| n.0);
                    near.truncate(MOST_NEAR);
                }
                near.sort_unstable_by_key(|n| n.0);
                (&s.palette[..], near)
            }
            _ => (&[][..], Vec::new()),
        };
        out.raw(&[&(palette.len() as u16).to_le_bytes()]);
        for name in palette {
            out.raw(&[&(name.len() as u16).to_le_bytes(), name.as_bytes()]);
        }
        out.raw(&[&(cells.len() as u16).to_le_bytes()]);
        for (_, at, kind) in cells {
            out.raw(&[&at[0].to_le_bytes(), &at[1].to_le_bytes(), &at[2].to_le_bytes(), &kind.to_le_bytes()]);
        }
    }

    /// A tinted square where each block belongs, red where the wrong one is.
    /// The lowest unfinished layer stands out, so it is clear what comes next.
    pub fn draw(&self, out: &mut Writer, f: &Frame) {
        let Some((_, s)) = &self.loaded else { return };
        let Some(lowest) = f.ghosts.iter().map(|g| g.at[1]).min() else { return };
        let focal = f64::from(f.height) / 2.0 / (f64::from(f.view.fov.max(30.0)).to_radians() / 2.0).tan();
        let mut aimed: Option<(f64, i32, i32, u16, bool)> = None;
        // far ones first, so the near ones are drawn over them
        for g in f.ghosts.iter().rev() {
            let middle = std::array::from_fn(|i| f64::from(g.at[i]) + 0.5);
            let Some((x, y, depth)) = f.view.project(middle, f.width, f.height) else { continue };
            if x < 0 || x > f.width || y < 0 || y > f.height {
                continue;
            }
            let Some(name) = s.palette.get(usize::from(g.kind)) else { continue };
            let side = ((focal * 0.45 / depth) as i32).clamp(2, 24);
            let strength: u32 = if g.at[1] == lowest { 0xa0 } else { 0x38 };
            let colour = if g.wrong { 0x00ff_3030 } else { tint(name) };
            out.rect(x - side / 2, y - side / 2, side, side, strength << 24 | colour);
            let off = f64::from((x - f.width / 2).pow(2) + (y - f.height / 2).pow(2));
            if off < f64::from(side * side).max(64.0) && aimed.is_none_or(|a| depth < a.0) {
                aimed = Some((depth, x, y, g.kind, g.wrong));
            }
        }
        if let Some((_, _, _, kind, wrong)) = aimed {
            let name = s.palette[usize::from(kind)].trim_start_matches("minecraft:").replace('_', " ");
            let label = if wrong { format!("Should be {name}") } else { name };
            out.text(f.width / 2, f.height / 2 + 12, 0xffff_ffff, true, &label);
        }
    }
}

/// A colour that suggests the block.
fn tint(name: &str) -> u32 {
    const LOOKS: [(&str, u32); 14] = [
        ("glass", 0xa0d8ef), ("leaves", 0x3f8f3a), ("grass", 0x5ba04a), ("dirt", 0x8a5a36), ("sand", 0xdfd29a),
        ("brick", 0xa85040), ("planks", 0xb8894f), ("log", 0x7a5a30), ("wool", 0xe8e8e8), ("deepslate", 0x55555c),
        ("cobble", 0x8a8a8a), ("stone", 0x9a9a9a), ("quartz", 0xf0ece4), ("iron", 0xd8d8d8),
    ];
    LOOKS.iter().find(|(word, _)| name.contains(word)).map_or_else(
        || name.bytes().fold(0x2545_f491u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)) & 0x00ff_ffff | 0x0040_4040,
        |l| l.1,
    )
}

pub fn read(path: &Path) -> Option<Schematic> {
    if std::fs::metadata(path).ok()?.len() > MOST_FILE {
        return None;
    }
    parse(&std::fs::read(path).ok()?)
}

fn parse(file: &[u8]) -> Option<Schematic> {
    let data = gunzip(file)?;
    let mut at = 0;
    // a named compound holds everything
    (byte(&data, &mut at)? == 10).then_some(())?;
    name(&data, &mut at)?;
    let root = tag(&data, &mut at, 10, 0)?;
    let mut out = Schematic::default();
    let mut ids: HashMap<String, u16> = HashMap::new();
    // (position, name) in the file's own coordinates
    let mut found: Vec<([i32; 3], u16)> = Vec::new();
    match root.get("Regions") {
        Some(regions) => {
            for (_, region) in regions.entries()? {
                litematic(region, &mut out.palette, &mut ids, &mut found)?;
            }
        }
        None => sponge(root.get("Schematic").unwrap_or(&root), &mut out.palette, &mut ids, &mut found)?,
    }
    let first = found.first()?.0;
    let (mut low, mut high) = (first, first);
    for (p, _) in &found {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    out.size = std::array::from_fn(|i| high[i] - low[i] + 1);
    out.cells =
        found.into_iter().map(|(p, kind)| Cell { at: std::array::from_fn(|i| p[i] - low[i]), kind }).collect();
    Some(out)
}

/// The palette slot for a block, or `None` for what is never built.
fn kind(full: &str, palette: &mut Vec<String>, ids: &mut HashMap<String, u16>) -> Option<u16> {
    let name = full.split('[').next().unwrap_or(full);
    if ["air", "cave_air", "void_air", "water", "lava"].iter().any(|n| name.strip_prefix("minecraft:") == Some(n))
        || name.len() > 128
    {
        return None;
    }
    if let Some(&id) = ids.get(name) {
        return Some(id);
    }
    let id = u16::try_from(palette.len()).ok().filter(|&id| id < 2000)?;
    palette.push(name.to_string());
    ids.insert(name.to_string(), id);
    Some(id)
}

fn volume(size: [i32; 3]) -> Option<usize> {
    let total = size.iter().try_fold(1i64, |t, &s| t.checked_mul(i64::from(s)).filter(|_| s > 0))?;
    (total <= MOST_VOLUME).then_some(total as usize)
}

fn litematic(
    region: &Tag,
    palette: &mut Vec<String>,
    ids: &mut HashMap<String, u16>,
    found: &mut Vec<([i32; 3], u16)>,
) -> Option<()> {
    let triple = |key: &str| -> Option<[i32; 3]> {
        let t = region.get(key)?;
        Some([t.get("x")?.number()?, t.get("y")?.number()?, t.get("z")?.number()?])
    };
    let (position, signed) = (triple("Position")?, triple("Size")?);
    let size = signed.map(i32::saturating_abs);
    let total = volume(size)?;
    // a negative size runs backwards from the position
    let corner: [i32; 3] = std::array::from_fn(|i| {
        position[i].clamp(-30_000_000, 30_000_000) + if signed[i] < 0 { signed[i] + 1 } else { 0 }
    });
    let kinds: Vec<Option<u16>> = region
        .get("BlockStatePalette")?
        .list()?
        .iter()
        .map(|b| Some(kind(b.get("Name")?.text()?, palette, ids)))
        .collect::<Option<_>>()?;
    let Tag::Longs(longs) = region.get("BlockStates")? else { return None };
    let bits = (usize::BITS - kinds.len().saturating_sub(1).leading_zeros()).max(2) as usize;
    (longs.len() * 64 >= total * bits && bits <= 16).then_some(())?;
    for i in 0..total {
        let (word, off) = (i * bits / 64, i * bits % 64);
        let mut value = longs[word] >> off;
        if off + bits > 64 {
            value |= longs[word + 1] << (64 - off);
        }
        if let Some(kind) = *kinds.get((value & ((1 << bits) - 1)) as usize)? {
            let (x, z) = (i % size[0] as usize, i / size[0] as usize % size[2] as usize);
            let y = i / (size[0] as usize * size[2] as usize);
            (found.len() < MOST_VOLUME as usize).then_some(())?;
            found.push(([corner[0] + x as i32, corner[1] + y as i32, corner[2] + z as i32], kind));
        }
    }
    Some(())
}

/// The `.schem` layout, versions 2 and 3.
fn sponge(
    root: &Tag,
    palette: &mut Vec<String>,
    ids: &mut HashMap<String, u16>,
    found: &mut Vec<([i32; 3], u16)>,
) -> Option<()> {
    let short = |key: &str| Some(root.get(key)?.number()? & 0xffff);
    let size = [short("Width")?, short("Height")?, short("Length")?];
    let total = volume(size)?;
    let blocks = root.get("Blocks");
    let names = blocks.unwrap_or(root).get("Palette")?.entries()?;
    let mut kinds: HashMap<i32, Option<u16>> = HashMap::new();
    for (name, number) in names {
        kinds.insert(number.number()?, kind(name, palette, ids));
    }
    let data = match blocks {
        Some(b) => b.get("Data")?,
        None => root.get("BlockData")?,
    };
    let Tag::Bytes(data) = data else { return None };
    let mut at = 0;
    for i in 0..total {
        let mut value = 0u32;
        for shift in (0..).step_by(7) {
            let b = byte(data, &mut at)?;
            value |= u32::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                break;
            }
            (shift < 21).then_some(())?;
        }
        if let Some(kind) = *kinds.get(&(value as i32))? {
            let (x, z) = (i % size[0] as usize, i / size[0] as usize % size[2] as usize);
            let y = i / (size[0] as usize * size[2] as usize);
            found.push(([x as i32, y as i32, z as i32], kind));
        }
    }
    Some(())
}

/// The parts of NBT that schematics use.
enum Tag<'a> {
    Number(i64),
    Bytes(&'a [u8]),
    Text(&'a str),
    Longs(Vec<u64>),
    List(Vec<Tag<'a>>),
    Compound(Vec<(&'a str, Tag<'a>)>),
    Other,
}

impl<'a> Tag<'a> {
    fn get(&self, key: &str) -> Option<&Tag<'a>> {
        self.entries()?.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn entries(&self) -> Option<&[(&'a str, Tag<'a>)]> {
        match self {
            Tag::Compound(c) => Some(c),
            _ => None,
        }
    }

    fn list(&self) -> Option<&[Tag<'a>]> {
        match self {
            Tag::List(l) => Some(l),
            _ => None,
        }
    }

    fn number(&self) -> Option<i32> {
        match self {
            Tag::Number(n) => i32::try_from(*n).ok(),
            _ => None,
        }
    }

    fn text(&self) -> Option<&'a str> {
        match self {
            Tag::Text(t) => Some(t),
            _ => None,
        }
    }
}

fn take<'a>(data: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let out = data.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(out)
}

fn byte(data: &[u8], at: &mut usize) -> Option<u8> {
    Some(take(data, at, 1)?[0])
}

fn integer(data: &[u8], at: &mut usize, width: usize) -> Option<i64> {
    let raw = take(data, at, width)?;
    let sign = if raw[0] & 0x80 != 0 { -1i64 } else { 0 };
    Some(raw.iter().fold(sign, |n, &b| n << 8 | i64::from(b)))
}

fn name<'a>(data: &'a [u8], at: &mut usize) -> Option<&'a str> {
    let length = integer(data, at, 2)? as u16;
    std::str::from_utf8(take(data, at, usize::from(length))?).ok()
}

fn count(data: &[u8], at: &mut usize, each: usize) -> Option<usize> {
    let n = usize::try_from(integer(data, at, 4)?).ok()?;
    // never more than the data left could hold
    (n.checked_mul(each)? <= data.len() - *at).then_some(n)
}

fn tag<'a>(data: &'a [u8], at: &mut usize, id: u8, depth: u8) -> Option<Tag<'a>> {
    (depth < 24).then_some(())?;
    Some(match id {
        1 => Tag::Number(integer(data, at, 1)?),
        2 => Tag::Number(integer(data, at, 2)?),
        3 => Tag::Number(integer(data, at, 4)?),
        4 => Tag::Number(integer(data, at, 8)?),
        5 => take(data, at, 4).map(|_| Tag::Other)?,
        6 => take(data, at, 8).map(|_| Tag::Other)?,
        7 => {
            let n = count(data, at, 1)?;
            Tag::Bytes(take(data, at, n)?)
        }
        8 => Tag::Text(name(data, at)?),
        9 => {
            let of = byte(data, at)?;
            let n = count(data, at, usize::from(of != 0))?;
            // only compounds are looked inside; other lists are walked over
            let mut list = Vec::new();
            for _ in 0..if of == 0 { 0 } else { n } {
                let item = tag(data, at, of, depth + 1)?;
                if of == 10 && list.len() < 100_000 {
                    list.push(item);
                }
            }
            Tag::List(list)
        }
        10 => {
            let mut entries = Vec::new();
            loop {
                let of = byte(data, at)?;
                if of == 0 {
                    break;
                }
                let key = name(data, at)?;
                let value = tag(data, at, of, depth + 1)?;
                // block entities and the like are of no interest and can be huge
                if entries.len() < 4096 {
                    entries.push((key, value));
                }
            }
            Tag::Compound(entries)
        }
        11 => {
            let n = count(data, at, 4)?;
            take(data, at, n * 4).map(|_| Tag::Other)?
        }
        12 => {
            let n = count(data, at, 8)?;
            let raw = take(data, at, n * 8)?;
            Tag::Longs(raw.chunks_exact(8).map(|c| c.iter().fold(0, |v, &b| v << 8 | u64::from(b))).collect())
        }
        _ => return None,
    })
}

fn gunzip(file: &[u8]) -> Option<Vec<u8>> {
    let mut at = 0;
    let head = take(file, &mut at, 10)?;
    (head[0] == 0x1f && head[1] == 0x8b && head[2] == 8).then_some(())?;
    let flags = head[3];
    if flags & 4 != 0 {
        let n = take(file, &mut at, 2)?;
        take(file, &mut at, usize::from(u16::from_le_bytes([n[0], n[1]])))?;
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            while byte(file, &mut at)? != 0 {}
        }
    }
    if flags & 2 != 0 {
        take(file, &mut at, 2)?;
    }
    inflate(&file[at..])
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn get(&mut self, n: u32) -> Option<u32> {
        let mut v = 0;
        for i in 0..n {
            let b = *self.data.get(self.at / 8)?;
            v |= u32::from(b >> (self.at % 8) & 1) << i;
            self.at += 1;
        }
        Some(v)
    }
}

/// A canonical Huffman code: how many codes of each length, and the symbols in order.
struct Code {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Code {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[usize::from(l.min(15))] += 1;
        }
        counts[0] = 0;
        let mut symbols: Vec<u16> = (0..lengths.len() as u16).filter(|&s| lengths[usize::from(s)] != 0).collect();
        symbols.sort_by_key(|&s| lengths[usize::from(s)]);
        Code { counts, symbols }
    }

    fn read(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for length in 1..16 {
            code |= bits.get(1)? as i32;
            let count = i32::from(self.counts[length]);
            if code - first < count {
                return self.symbols.get(usize::try_from(index + code - first).ok()?).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// DEFLATE (RFC 1951).
fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    const LENGTHS: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99,
        115, 131, 163, 195, 227, 258];
    const DISTANCES: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769,
        1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut bits = Bits { data, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.get(1)? == 1;
        let style = bits.get(2)?;
        if style == 0 {
            bits.at = bits.at.div_ceil(8) * 8;
            let length = bits.get(16)? as usize;
            bits.get(16)?;
            let start = bits.at / 8;
            out.extend_from_slice(data.get(start..start + length)?);
            bits.at += length * 8;
        } else {
            let (literals, distances) = match style {
                1 => {
                    let lengths: [u8; 288] = std::array::from_fn(|i| match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    });
                    (Code::new(&lengths), Code::new(&[5; 30]))
                }
                2 => {
                    let (lit, dist, n) = (bits.get(5)? as usize + 257, bits.get(5)? as usize + 1, bits.get(4)? as usize + 4);
                    let mut meta = [0u8; 19];
                    for &i in &ORDER[..n] {
                        meta[i] = bits.get(3)? as u8;
                    }
                    let meta = Code::new(&meta);
                    let mut lengths = Vec::with_capacity(lit + dist);
                    while lengths.len() < lit + dist {
                        let symbol = meta.read(&mut bits)?;
                        let (value, times) = match symbol {
                            0..=15 => (symbol as u8, 1),
                            16 => (*lengths.last()?, 3 + bits.get(2)?),
                            17 => (0, 3 + bits.get(3)?),
                            _ => (0, 11 + bits.get(7)?),
                        };
                        lengths.extend(std::iter::repeat_n(value, times as usize));
                    }
                    (lengths.len() == lit + dist).then_some(())?;
                    (Code::new(&lengths[..lit]), Code::new(&lengths[lit..]))
                }
                _ => return None,
            };
            loop {
                let symbol = literals.read(&mut bits)?;
                if symbol < 256 {
                    out.push(symbol as u8);
                } else if symbol == 256 {
                    break;
                } else {
                    let i = usize::from(symbol - 257);
                    let extra = if !(8..28).contains(&i) { 0 } else { (i as u32 - 4) / 4 };
                    let length = usize::from(*LENGTHS.get(i)?) + bits.get(extra)? as usize;
                    let d = usize::from(distances.read(&mut bits)?);
                    let extra = if d < 4 { 0 } else { (d as u32 - 2) / 2 };
                    let back = usize::from(*DISTANCES.get(d)?) + bits.get(extra)? as usize;
                    let from = out.len().checked_sub(back)?;
                    for k in 0..length {
                        out.push(out[from + k]);
                    }
                }
                (out.len() <= MOST_UNPACKED).then_some(())?;
            }
        }
        (out.len() <= MOST_UNPACKED).then_some(())?;
        if last {
            return Some(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(file: &[u8]) {
        let s = parse(file).expect("readable");
        // a 20 x 3 x 20 floor and two walls of planks and stone, with gaps of air
        assert_eq!(s.size, [20, 3, 20]);
        assert_eq!(s.cells.len(), 400 + 2 * 40);
        let at = |p: [i32; 3]| s.cells.iter().find(|c| c.at == p).map(|c| s.palette[usize::from(c.kind)].as_str());
        assert_eq!(at([3, 0, 7]), Some("minecraft:stone"));
        assert_eq!(at([0, 2, 7]), Some("minecraft:oak_planks"));
        assert_eq!(at([19, 1, 7]), Some("minecraft:oak_log"));
        assert_eq!(at([5, 1, 5]), None);
    }

    #[test]
    fn reads_both_kinds_of_file() {
        check(include_bytes!("testdata/room.litematic"));
        check(include_bytes!("testdata/room.schem"));
    }

    #[test]
    fn unpacks_what_other_tools_pack() {
        let data = gunzip(include_bytes!("testdata/mixed.gz")).expect("unpacked");
        assert_eq!(crate::hash::sha1(&data), "3dfe81edf25a863454f4a337de499e3d20045e8f");
    }

    #[test]
    fn refuses_rubbish() {
        assert!(parse(b"not a schematic").is_none());
        let good = include_bytes!("testdata/room.schem");
        for cut in [3, 12, good.len() / 2] {
            assert!(parse(&good[..cut]).is_none());
        }
    }

    #[test]
    fn places_in_front_of_the_player() {
        let mut work = Work { player: ([10.5, 64.0, 10.5], 0.0), ..Work::default() };
        work.loaded = parse(include_bytes!("testdata/room.schem")).map(|s| ("room".into(), s));
        work.place_here();
        assert_eq!(work.origin, Some([0, 64, 12]));
        work.nudge(1, -1);
        assert_eq!(work.origin, Some([0, 63, 12]));
        work.leave();
        assert_eq!(work.origin, None);
    }
}
