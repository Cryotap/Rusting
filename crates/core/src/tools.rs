//! Things typed into chat that never leave the machine: waypoints, a
//! calculator, timers and a to-do list.

use std::path::Path;

#[derive(Default)]
pub struct Tools {
    waypoints: Vec<(String, [f64; 3])>,
    todo: Vec<String>,
    target: Option<usize>,
    /// label and when it rings, in milliseconds
    timers: Vec<(String, u64)>,
    now: u64,
}

const HELP: &str = ".wp add home, .wp home, .wp off, .wp list, .wp del home\n\
.calc 64*27+5\n.timer 10m smelting\n.todo add get wool, .todo done 1, .todo";

impl Tools {
    pub fn load(dir: &Path) -> Tools {
        let mut tools = Tools::default();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        for line in read("waypoints.txt").lines() {
            let mut part = line.split('\t');
            let name = part.next().unwrap_or_default();
            let at: Vec<f64> = part.filter_map(|n| n.parse().ok()).collect();
            if let ([x, y, z], false) = (at.as_slice(), name.is_empty()) {
                tools.waypoints.push((name.to_string(), [*x, *y, *z]));
            }
        }
        tools.todo = read("todo.txt").lines().map(str::to_string).collect();
        tools
    }

    fn save(&self, dir: &Path) {
        let points: String = self.waypoints.iter().map(|(n, [x, y, z])| format!("{n}\t{x}\t{y}\t{z}\n")).collect();
        let todo: String = self.todo.iter().map(|t| format!("{t}\n")).collect();
        // a full disk loses the list, nothing else
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("waypoints.txt"), points);
        let _ = std::fs::write(dir.join("todo.txt"), todo);
    }

    /// The answer to a chat line, or `None` if it was not meant for us.
    pub fn run(&mut self, line: &str, pos: [f64; 3], ms: u64, dir: &Path) -> Option<String> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let (verb, what) = rest.split_once(' ').unwrap_or((rest, ""));
        let what = what.trim();
        let reply = match word {
            ".help" => HELP.to_string(),
            ".calc" => match calculate(rest) {
                Some(n) => format!("{rest} = {}", tidy(n)),
                None => "Try .calc 64*27+5".to_string(),
            },
            ".wp" => match verb {
                "" | "list" if self.waypoints.is_empty() => "No waypoints yet. Stand somewhere and type .wp add home".into(),
                "" | "list" => self.waypoints.iter()
                    .map(|(n, [x, y, z])| format!("{n}: {x:.0} {y:.0} {z:.0}"))
                    .collect::<Vec<_>>().join("\n"),
                "off" => {
                    self.target = None;
                    "Waypoint hidden".into()
                }
                "add" if !what.is_empty() => {
                    let name: String = what.chars().filter(|c| !c.is_control()).take(24).collect();
                    self.waypoints.retain(|(n, _)| *n != name);
                    self.waypoints.push((name.clone(), pos));
                    self.target = None;
                    self.save(dir);
                    format!("Saved {name}")
                }
                "del" => {
                    let before = self.waypoints.len();
                    self.waypoints.retain(|(n, _)| n != what);
                    self.target = None;
                    self.save(dir);
                    if self.waypoints.len() < before { format!("Removed {what}") } else { "No waypoint by that name".into() }
                }
                _ => match self.waypoints.iter().position(|(n, _)| n == rest) {
                    Some(i) => {
                        self.target = Some(i);
                        format!("Following {rest}")
                    }
                    None => "No waypoint by that name".into(),
                },
            },
            ".timer" => match duration(verb) {
                Some(length) if self.timers.len() < 5 => {
                    let label = if what.is_empty() { verb } else { what };
                    self.timers.push((label.chars().take(24).collect(), ms + length));
                    format!("Timer set: {label}")
                }
                Some(_) => "Five timers are already running".into(),
                None => "Try .timer 10m smelting".into(),
            },
            ".todo" => {
                match verb {
                    "add" if !what.is_empty() && self.todo.len() < 20 => {
                        self.todo.push(what.chars().filter(|c| !c.is_control()).take(40).collect());
                    }
                    "done" => {
                        let n: usize = what.parse().unwrap_or(0);
                        if (1..=self.todo.len()).contains(&n) {
                            self.todo.remove(n - 1);
                        }
                    }
                    _ => {}
                }
                self.save(dir);
                if self.todo.is_empty() {
                    "Nothing to do".into()
                } else {
                    self.todo.iter().enumerate().map(|(i, t)| format!("{}. {t}", i + 1)).collect::<Vec<_>>().join("\n")
                }
            }
            _ => return None,
        };
        Some(reply)
    }

    pub fn target(&self) -> Option<[f64; 3]> {
        Some(self.waypoints.get(self.target?)?.1)
    }

    /// Lines for the screen: the waypoint being followed, timers and the next job.
    pub fn lines(&mut self, pos: [f64; 3], yaw: f32, ms: u64) -> Vec<String> {
        self.now = ms;
        let mut lines = Vec::new();
        if let Some((name, at)) = self.target.and_then(|i| self.waypoints.get(i)) {
            let (dx, dz) = (at[0] - pos[0], at[2] - pos[2]);
            // yaw 0 looks towards +z
            let turn = ((-dx).atan2(dz).to_degrees() - f64::from(yaw) + 540.0).rem_euclid(360.0) - 180.0;
            let way = match turn {
                t if t.abs() < 20.0 => "ahead",
                t if t.abs() > 160.0 => "behind you",
                t if t > 0.0 => "to your right",
                _ => "to your left",
            };
            lines.push(format!("{name}: {:.0}m {way}", dx.hypot(dz)));
        }
        // a finished timer stays up for ten seconds
        self.timers.retain(|(_, end)| ms < end + 10_000);
        for (label, end) in &self.timers {
            let left = end.saturating_sub(ms).div_ceil(1000);
            lines.push(if left == 0 { format!("{label}: done!") } else { format!("{label}: {}:{:02}", left / 60, left % 60) });
        }
        if let Some(next) = self.todo.first() {
            lines.push(format!("To do: {next}"));
        }
        lines
    }
}

fn duration(text: &str) -> Option<u64> {
    let unit = text.chars().last()?;
    let number: u64 = text.get(..text.len() - unit.len_utf8())?.parse().ok()?;
    let ms = match unit {
        's' => 1000,
        'm' => 60_000,
        'h' => 3_600_000,
        _ => return None,
    };
    number.checked_mul(ms).filter(|&t| t > 0 && t <= 86_400_000)
}

fn tidy(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.0}")
    } else {
        format!("{n:.4}").trim_end_matches('0').to_string()
    }
}

/// `+ - * /` and brackets.
fn calculate(text: &str) -> Option<f64> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.is_empty() || chars.len() > 100 {
        return None;
    }
    let mut at = 0;
    let value = sum(&chars, &mut at)?;
    (at == chars.len() && value.is_finite()).then_some(value)
}

fn sum(c: &[char], at: &mut usize) -> Option<f64> {
    let mut value = product(c, at)?;
    while let Some(&op @ ('+' | '-')) = c.get(*at) {
        *at += 1;
        let next = product(c, at)?;
        value = if op == '+' { value + next } else { value - next };
    }
    Some(value)
}

fn product(c: &[char], at: &mut usize) -> Option<f64> {
    let mut value = term(c, at)?;
    while let Some(&op @ ('*' | '/' | 'x')) = c.get(*at) {
        *at += 1;
        let next = term(c, at)?;
        value = if op == '/' { value / next } else { value * next };
    }
    Some(value)
}

fn term(c: &[char], at: &mut usize) -> Option<f64> {
    match c.get(*at)? {
        '-' => {
            *at += 1;
            Some(-term(c, at)?)
        }
        '(' => {
            *at += 1;
            let value = sum(c, at)?;
            (c.get(*at) == Some(&')')).then(|| *at += 1)?;
            Some(value)
        }
        _ => {
            let start = *at;
            while c.get(*at).is_some_and(|d| d.is_ascii_digit() || *d == '.') {
                *at += 1;
            }
            c[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_remembers() {
        let dir = std::env::temp_dir().join(format!("rusting-tools-{}", std::process::id()));
        let mut t = Tools::load(&dir);
        assert_eq!(t.run(".calc (64+8)*3/2", [0.0; 3], 0, &dir).unwrap(), "(64+8)*3/2 = 108");
        assert!(t.run(".calc 1/0", [0.0; 3], 0, &dir).unwrap().starts_with("Try"));
        assert!(t.run("hello .wp", [0.0; 3], 0, &dir).is_none());
        t.run(".wp add home", [0.0, 64.0, 10.0], 0, &dir);
        t.run(".timer 2m stew", [0.0; 3], 1000, &dir);
        let mut again = Tools::load(&dir);
        again.run(".wp home", [0.0; 3], 0, &dir);
        assert_eq!(again.lines([0.0, 64.0, 0.0], 0.0, 0), ["home: 10m ahead"]);
        assert_eq!(t.lines([0.0; 3], 0.0, 1000), ["stew: 2:00"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
