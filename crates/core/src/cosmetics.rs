//! Which cosmetics exist, who may wear them, and the colours of the cloak. They
//! are drawn on this machine only; the server never hears about them.

use crate::modules as m;
use crate::wire::Writer;

/// Bit order of the code hidden in a skin and of the published buyer list.
pub const WORN: [usize; 15] = [
    m::HALO, m::CROWN, m::WINGS, m::TRAIL, m::CAPE,
    m::ORBIT, m::AURA, m::HORNS, m::FIREFLIES, m::TAIL,
    m::TOPHAT, m::MASK, m::SCARF, m::MOTH, m::FROST,
];

/// Bits anyone may wear. The rest must be bought.
pub const FREE: u16 = 0x3ff;

/// Paid cosmetics, by name and module. Never capes or cloaks.
pub const PAID: [(&str, usize); 5] =
    [("tophat", m::TOPHAT), ("mask", m::MASK), ("scarf", m::SCARF), ("moth", m::MOTH), ("frost", m::FROST)];

/// Where the list of things on sale and the list of buyers are published.
pub const SHOP_URL: &str = "https://cryotap.github.io/rusting/shop.txt";
pub const OWNED_URL: &str = "https://cryotap.github.io/rusting/owned.txt";

/// `slug pence link` per line.
pub fn parse_shop(text: &str) -> Vec<(String, u32, String)> {
    text.lines()
        .filter_map(|line| {
            let mut part = line.split_whitespace();
            let (slug, pence, url) = (part.next()?, part.next()?.parse().ok()?, part.next()?);
            (paid_bit(slug).is_some() && url.starts_with("https://buy.stripe.com/"))
                .then(|| (slug.to_string(), pence, url.to_string()))
        })
        .collect()
}

/// What `uuid` has bought. Lines are `sha256(uuid without dashes) mask`.
pub fn owned_by(list: &str, uuid: &str) -> u16 {
    let key = crate::hash::sha256(uuid.replace('-', "").to_ascii_lowercase().as_bytes());
    list.lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(hash, _)| *hash == key)
        .and_then(|(_, mask)| mask.trim().parse().ok())
        .unwrap_or(0)
}

pub fn paid_bit(slug: &str) -> Option<u16> {
    let (_, module) = PAID.iter().find(|(s, _)| *s == slug)?;
    WORN.iter().position(|i| i == module).map(|b| b as u16)
}

pub fn mask(on: &[bool]) -> u16 {
    WORN.iter().enumerate().fold(0, |acc, (bit, &i)| acc | (u16::from(on[i]) << bit))
}

/// The one effect that stays behind in the world; everything else is in `model`.
pub fn emit(mask: u16, feet: [f64; 3], yaw: f32, tick: u64, out: &mut Writer) {
    if mask & 8 == 0 || tick % 3 != 0 {
        return;
    }
    let [x, y, z] = feet;
    // Minecraft yaw 0 looks towards +z
    let yaw = (yaw as f64).to_radians();
    let (fx, fz) = (-yaw.sin(), yaw.cos());
    let wobble = (tick as f64 * 0.24).sin() * 0.2;
    out.particle([x - fz * wobble - fx * 0.4, y + 0.15, z + fx * wobble - fz * 0.4], 0xa8481f, 0.8);
}

pub const CAPE_W: usize = 64;
pub const CAPE_H: usize = 32;

/// RGBA pixels for the cloak: oxidised plate with a small gear.
pub fn cape_texture() -> Vec<u8> {
    let mut px = vec![0u8; CAPE_W * CAPE_H * 4];
    // the cape uses a 22x17 box in the top left corner of the sheet
    for y in 0..17 {
        for x in 0..22 {
            let noise = ((x * 37 + y * 91 + x * y * 13) % 23) as i32 - 11;
            let shade = 70 - y as i32 * 2 + noise;
            let mut c = [shade + 55, shade, shade - 25];
            let (dx, dy) = ((x as i32 % 11) - 6, y as i32 - 8);
            let d = dx * dx + dy * dy;
            let tooth = d > 12 && d <= 20 && (dx == 0 || dy == 0 || dx.abs() == dy.abs());
            if (6..=12).contains(&d) || tooth {
                c = [236, 170, 110];
            }
            let i = (y * CAPE_W + x) * 4;
            for k in 0..3 {
                px[i + k] = c[k].clamp(0, 255) as u8;
            }
            px[i + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod shop_tests {
    use super::*;

    #[test]
    fn reads_the_published_lists() {
        let shop = parse_shop("# note\ntophat 149 https://buy.stripe.com/a plink_1\nmask 149 https://evil.example/a x\n");
        assert_eq!(shop.len(), 1);
        let line = format!("{} 1024", crate::hash::sha256(b"0123456789abcdef0123456789abcdef"));
        assert_eq!(owned_by(&line, "01234567-89AB-cdef-0123-456789abcdef"), 1024);
        assert_eq!(owned_by(&line, "f123456789abcdef0123456789abcdef"), 0);
    }
}
