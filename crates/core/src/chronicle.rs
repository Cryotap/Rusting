//! Chronicle: an automatic diary of each play session, saved as Markdown.
//! It holds only your own deaths, close calls, bookmarks and distance.

use crate::extras::dimension_name;
use crate::hud::Frame;
use std::io::{self, Write};
use std::path::Path;

const MAX_EVENTS: usize = 500;

#[derive(Default)]
pub struct Chronicle {
    started_ms: Option<u64>,
    ended_ms: u64,
    last_pos: Option<[f64; 3]>,
    travelled: f64,
    visited: [bool; 3],
    events: Vec<String>,
}

impl Chronicle {
    pub fn observe(&mut self, f: &Frame) {
        self.started_ms.get_or_insert(f.now_ms);
        self.ended_ms = f.now_ms;
        if let Some(last) = self.last_pos {
            let step = (last[0] - f.pos[0]).hypot(last[2] - f.pos[2]);
            if step < 10.0 {
                self.travelled += step;
            }
        }
        self.last_pos = Some(f.pos);
        self.visited[usize::from(f.vitals.dimension.min(2))] = true;
    }

    fn note(&mut self, f: &Frame, what: &str) {
        if self.events.len() >= MAX_EVENTS {
            return;
        }
        let minutes = f.now_ms.saturating_sub(self.started_ms.unwrap_or(f.now_ms)) / 60_000;
        let [x, y, z] = f.pos.map(|v| v.floor() as i64);
        let place = dimension_name(f.vitals.dimension);
        self.events.push(format!("- {minutes} min: {what} at {x} {y} {z} ({place})"));
    }

    pub fn death(&mut self, f: &Frame) {
        self.note(f, "died");
    }

    pub fn close_call(&mut self, f: &Frame) {
        self.note(f, "close call");
    }

    pub fn bookmark(&mut self, f: &Frame) {
        self.note(f, "bookmark");
    }

    fn entry(&self) -> Option<String> {
        let minutes = self.ended_ms.saturating_sub(self.started_ms?) / 60_000;
        if minutes == 0 && self.events.is_empty() {
            return None;
        }
        let places: Vec<&str> = (0..3).filter(|&d| self.visited[usize::from(d)]).map(dimension_name).collect();
        Some(format!(
            "\n## Session ({minutes} min)\n\nTravelled {:.0} blocks. Visited: {}.\n\n{}\n",
            self.travelled,
            places.join(", "),
            self.events.join("\n")
        ))
    }

    /// Appends this session to the day's file and starts a fresh one.
    pub fn save(&mut self, dir: &Path) -> io::Result<()> {
        if let Some(entry) = self.entry() {
            std::fs::create_dir_all(dir)?;
            let (y, m, d) = civil_date(self.ended_ms / 86_400_000);
            let path = dir.join(format!("{y:04}-{m:02}-{d:02}.md"));
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
            file.write_all(entry.as_bytes())?;
        }
        *self = Chronicle::default();
        Ok(())
    }
}

/// Days since 1970-01-01 to (year, month, day), after Howard Hinnant.
pub fn civil_date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::civil_date;

    #[test]
    fn dates() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(11_016), (2000, 2, 29));
        assert_eq!(civil_date(20_814), (2026, 12, 27));
    }
}
