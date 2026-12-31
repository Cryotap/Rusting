//! The Info mods: facts about your own player, pockets and the world clock.
//! None of them reads other players, or blocks you could not see yourself.

use crate::extras::{dimension_name, NETHER};
use crate::hud::Frame;
use crate::modules as m;

/// Ticks without sleep before phantoms can spawn is an hour of play.
const PHANTOM_WARN_MS: u64 = 50 * 60_000;

#[derive(Default)]
pub struct Info {
    awake_since: Option<u64>,
    bed: Option<([i64; 3], u8)>,
    xp: Option<(u64, i64, i64)>,
}

/// Points needed to get from `level` to the next one.
pub fn xp_for_next(level: i32) -> i64 {
    let l = i64::from(level.clamp(0, 100_000));
    match l {
        0..=15 => 2 * l + 7,
        16..=30 => 5 * l - 38,
        _ => 9 * l - 158,
    }
}

/// All the points it takes to reach `level` from nothing.
pub fn xp_total(level: i32) -> i64 {
    let l = i64::from(level.clamp(0, 100_000));
    match l {
        0..=16 => l * l + 6 * l,
        17..=31 => (5 * l * l - 81 * l + 720) / 2,
        _ => (9 * l * l - 325 * l + 4440) / 2,
    }
}

pub fn moon_phase(day: i32) -> &'static str {
    const NAMES: [&str; 8] = [
        "Full moon", "Waning gibbous", "Third quarter", "Waning crescent",
        "New moon", "Waxing crescent", "First quarter", "Waxing gibbous",
    ];
    NAMES[day.rem_euclid(8) as usize]
}

/// The ore that is most common around this height.
pub fn ore_hint(dimension: u8, y: i64) -> &'static str {
    if dimension == NETHER {
        return if (8..=22).contains(&y) { "Ancient debris height" } else { "Ancient debris: Y 15" };
    }
    match y {
        -64..=-50 => "Diamond and redstone height",
        -24..=-8 => "Gold height",
        -7..=7 => "Lapis height",
        8..=24 => "Iron height",
        40..=56 => "Copper height",
        88..=104 => "Coal height",
        _ => "Diamonds: Y -59",
    }
}

impl Info {
    pub fn lines(&mut self, on: &[bool], f: &Frame, out: &mut Vec<String>) {
        let v = &f.vitals;
        let k = &v.kit;
        let [x, y, z] = f.pos.map(|n| n.floor() as i64);

        let need = xp_for_next(k.level);
        let progress = f64::from(k.progress.clamp(0.0, 1.0));
        let points = xp_total(k.level) + (progress * need as f64) as i64;
        // only gains count, so enchanting does not turn the rate negative
        let (start, last, gained) = self.xp.get_or_insert((f.now_ms, points, 0));
        *gained += (points - *last).max(0);
        *last = points;
        if on[m::XP] {
            let left = (((1.0 - progress) * need as f64).ceil()) as i64;
            out.push(format!("{left} XP to level {}", k.level.saturating_add(1)));
        }
        let ran = f.now_ms.saturating_sub(*start);
        if on[m::XPRATE] && ran >= 60_000 {
            out.push(format!("{} XP per hour", *gained * 3_600_000 / ran as i64));
        }

        let counts = [
            (m::HELDTOTAL, "Held item total", k.held),
            (m::TORCHES, "Torches", k.torches),
            (m::PEARLS, "Ender pearls", k.pearls),
            (m::ROCKETS, "Rockets", k.rockets),
            (m::GAPPLES, "Golden apples", k.gapples),
        ];
        for (id, label, n) in counts {
            if on[id] && (id != m::HELDTOTAL || n > 0) {
                out.push(format!("{label} {n}"));
            }
        }
        if on[m::ELYTRA] && k.elytra >= 0 {
            // one durability a second; Unbreaking only makes it last longer
            out.push(format!("Elytra at least {}:{:02}", k.elytra / 60, k.elytra % 60));
        }
        if on[m::AIRTIME] && v.air < v.max_air {
            out.push(format!("Air {}s", v.air.max(0) / 20));
        }
        if on[m::EXPIRING] {
            for (name, secs, _) in &f.effects {
                if (0..=10).contains(secs) {
                    out.push(format!("! {name} ends in {secs}s"));
                }
            }
        }
        if on[m::MOON] && v.dimension == 0 {
            out.push(moon_phase(v.day).to_string());
        }
        let night = (12542..23460).contains(&f.day_time.rem_euclid(24000));
        if on[m::BEDTIME] && v.dimension == 0 && (night || k.thundering) && !k.sleeping {
            out.push("You can sleep now".to_string());
        }

        if k.sleeping || v.health <= 0.0 {
            self.awake_since = Some(f.now_ms);
        }
        let awake = f.now_ms.saturating_sub(*self.awake_since.get_or_insert(f.now_ms));
        if on[m::PHANTOM] && v.dimension == 0 && awake >= PHANTOM_WARN_MS {
            out.push(format!("! Awake {} min: phantoms soon", awake / 60_000));
        }
        if on[m::WEATHER] && v.dimension == 0 {
            let sky = if k.thundering { "Thunderstorm" } else if k.raining { "Raining" } else { "Clear" };
            out.push(sky.to_string());
        }
        if on[m::ORE] && v.dimension != crate::extras::END {
            out.push(ore_hint(v.dimension, y).to_string());
        }
        if on[m::CHUNK] {
            let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
            out.push(format!("Chunk {cx} {cz} (at {} {})", x.rem_euclid(16), z.rem_euclid(16)));
        }
        if on[m::BIOME] && !k.biome.is_empty() {
            out.push(format!("Biome {}", k.biome.replace('_', " ")));
        }
        if k.sleeping {
            self.bed = Some(([x, y, z], v.dimension));
        }
        if let Some(([bx, by, bz], dim)) = self.bed.filter(|_| on[m::BED]) {
            if dim == v.dimension {
                let away = ((bx - x) as f64).hypot((bz - z) as f64);
                out.push(format!("Bed {bx} {by} {bz}, {away:.0} m"));
            } else {
                out.push(format!("Bed is in the {}", dimension_name(dim)));
            }
        }
        if on[m::OFFHAND] && v.totems > 0 && !k.offhand_totem {
            out.push("! No totem in off hand".to_string());
        }
        if on[m::MEMORY] && k.max_mb > 0 {
            out.push(format!("Memory {} / {} MB", k.used_mb, k.max_mb));
        }
    }

    pub fn leave_world(&mut self) {
        *self = Info::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experience_and_sky() {
        assert_eq!(xp_total(16), 352);
        assert_eq!(xp_total(31), 1507);
        assert_eq!(xp_total(30), 1395);
        assert_eq!(xp_total(32), 1628);
        assert_eq!(xp_for_next(30), 112);
        assert_eq!(xp_total(15) + xp_for_next(15), xp_total(16));
        assert_eq!(moon_phase(8), "Full moon");
        assert_eq!(ore_hint(0, -59), "Diamond and redstone height");
    }
}
