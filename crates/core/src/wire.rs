//! Little-endian buffers shared with `Bridge.java`.

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }

    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let out = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(out)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(|b| b[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.array().map(f32::from_le_bytes)
    }
    pub fn f64(&mut self) -> Option<f64> {
        self.array().map(f64::from_le_bytes)
    }
    pub fn id(&mut self) -> Option<[u8; 16]> {
        self.array()
    }
    pub fn str(&mut self) -> Option<&'a str> {
        let n = self.u16()? as usize;
        std::str::from_utf8(self.take(n)?).ok()
    }
}

pub const RECT: u8 = 1;
pub const TEXT: u8 = 2;
pub const GRADIENT: u8 = 3;
pub const ITEM: u8 = 4;
pub const PARTICLE: u8 = 5;
pub const ACTION: u8 = 6;
pub const FIELD: u8 = 7;
pub const MODEL: u8 = 8;
pub const ZOOM: u8 = 9;

/// Draw list. A command that would not fit is dropped whole.
pub struct Writer<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> Writer<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Writer { buf, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn raw(&mut self, parts: &[&[u8]]) {
        let total: usize = parts.iter().map(|p| p.len()).sum();
        if self.len + total > self.buf.len() {
            return;
        }
        for p in parts {
            self.buf[self.len..self.len + p.len()].copy_from_slice(p);
            self.len += p.len();
        }
    }

    fn quad(x: i32, y: i32, w: i32, h: i32) -> [u8; 8] {
        let mut out = [0; 8];
        for (i, v) in [x, y, w, h].into_iter().enumerate() {
            let v = v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            out[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        out
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        self.raw(&[&[RECT], &Self::quad(x, y, w, h), &argb.to_le_bytes()]);
    }

    pub fn gradient(&mut self, x: i32, y: i32, w: i32, h: i32, top: u32, bottom: u32) {
        self.raw(&[&[GRADIENT], &Self::quad(x, y, w, h), &top.to_le_bytes(), &bottom.to_le_bytes()]);
    }

    pub fn text(&mut self, x: i32, y: i32, argb: u32, centered: bool, s: &str) {
        let s = clip(s, 200);
        let pos = Self::quad(x, y, 0, 0);
        self.raw(&[
            &[TEXT],
            &pos[..4],
            &argb.to_le_bytes(),
            &[centered as u8],
            &(s.len() as u16).to_le_bytes(),
            s.as_bytes(),
        ]);
    }

    /// Draws whatever the player wears in the given armour slot (0 = head).
    pub fn item(&mut self, slot: u8, x: i32, y: i32) {
        let pos = Self::quad(x, y, 0, 0);
        self.raw(&[&[ITEM, slot], &pos[..4]]);
    }

    pub fn particle(&mut self, p: [f64; 3], rgb: u32, scale: f32) {
        self.raw(&[
            &[PARTICLE],
            &p[0].to_le_bytes(),
            &p[1].to_le_bytes(),
            &p[2].to_le_bytes(),
            &rgb.to_le_bytes(),
            &scale.to_le_bytes(),
        ]);
    }

    /// Somewhere for Java to put a text box: 1 a message, 2 a username.
    pub fn field(&mut self, kind: u8, x: i32, y: i32, w: i32) {
        let pos = Self::quad(x, y, w, 0);
        self.raw(&[&[FIELD, kind], &pos[..6]]);
    }

    /// The live player model, drawn by the game inside this box.
    pub fn model(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let pos = Self::quad(x, y, w, h);
        self.raw(&[&[MODEL], &pos[..]]);
    }

    /// Everything after this is drawn this much larger, as a percentage.
    pub fn zoom(&mut self, percent: u16) {
        self.raw(&[&[ZOOM], &percent.to_le_bytes()]);
    }

    pub fn action(&mut self, code: u8) {
        self.raw(&[&[ACTION, code]]);
    }
}

fn clip(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
