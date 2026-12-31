//! The Tweaks mods. They change how your own game behaves and show nothing.
//! None of them presses a key, moves you or sends anything you did not type.

use crate::modules as m;
use crate::shield::{has_contact_details, has_secret};

const AWAY_MS: u64 = 180_000;
const HUSH_MS: u64 = 15_000;
const CONFIRM_MS: u64 = 10_000;
/// How long the frame rate has to stay bad, or good, before detail changes.
const SLOW_MS: u64 = 10_000;
const FAST_MS: u64 = 30_000;

/// What the game is doing right now.
#[derive(Default)]
pub struct Now {
    pub ms: u64,
    pub focused: bool,
    /// title, pause or our own screen
    pub menu: bool,
    pub in_world: bool,
    /// position and look direction, to notice an idle player
    pub pose: [f32; 5],
    pub fps: i32,
    pub health: f32,
    pub gliding: bool,
    pub riding: bool,
}

/// Temporary overrides. Anything not asked for goes back to your own setting.
#[derive(Default, Debug, PartialEq)]
pub struct Want {
    /// 0 leaves your frame limit alone
    pub fps_cap: i32,
    pub shorter_view: bool,
    pub fewer_particles: bool,
    pub no_clouds: bool,
    pub mute_all: bool,
    pub mute_weather: bool,
    pub mute_music: bool,
    pub third_person: bool,
}

#[derive(Default)]
pub struct Behave {
    pose: [f32; 5],
    moved_at: Option<u64>,
    health: f32,
    hurt_at: Option<u64>,
    slow_since: Option<u64>,
    fast_since: Option<u64>,
    struggling: bool,
    last_line: String,
    held_back: Option<(String, u64)>,
}

impl Behave {
    pub fn settings(&mut self, on: &[bool], now: &Now) -> Want {
        if self.moved_at.is_none() || now.pose != self.pose {
            self.pose = now.pose;
            self.moved_at = Some(now.ms);
        }
        let away = now.in_world && now.ms.saturating_sub(self.moved_at.unwrap_or(now.ms)) >= AWAY_MS;

        if now.in_world && now.health < self.health {
            self.hurt_at = Some(now.ms);
        }
        self.health = now.health;
        let fighting = self.hurt_at.is_some_and(|t| now.ms.saturating_sub(t) < HUSH_MS);

        let mut cap = 0;
        for (wanted, limit) in [
            (on[m::MENUFPS] && now.menu, 30),
            (on[m::AWAYFPS] && away, 20),
            (on[m::BGFPS] && !now.focused, 10),
        ] {
            if wanted {
                cap = limit;
            }
        }

        // a capped frame rate says nothing about how fast the machine is
        if cap == 0 && now.in_world && !now.menu {
            if now.fps < 30 {
                self.fast_since = None;
                if now.ms.saturating_sub(*self.slow_since.get_or_insert(now.ms)) >= SLOW_MS {
                    self.struggling = true;
                }
            } else {
                self.slow_since = None;
                if now.fps < 55 {
                    self.fast_since = None;
                } else if now.ms.saturating_sub(*self.fast_since.get_or_insert(now.ms)) >= FAST_MS {
                    self.struggling = false;
                }
            }
        }

        Want {
            fps_cap: cap,
            shorter_view: self.struggling && on[m::AUTOVIEW],
            fewer_particles: self.struggling && on[m::AUTOPARTICLES],
            no_clouds: self.struggling && on[m::AUTOCLOUDS],
            mute_all: on[m::BGMUTE] && !now.focused,
            mute_weather: on[m::NORAIN],
            mute_music: on[m::BATTLEHUSH] && fighting,
            third_person: (on[m::GLIDECAM] && now.gliding) || (on[m::RIDECAM] && now.riding),
        }
    }

    /// Returns (hide the line, play the mention sound). `key` is the game's
    /// translation key for system messages and empty for player chat.
    pub fn incoming(&mut self, on: &[bool], blocked: &[String], key: &str, line: &str, me: &str) -> (bool, bool) {
        let lower = line.to_lowercase();
        let joins = key == "multiplayer.player.joined"
            || key == "multiplayer.player.joined.renamed"
            || key == "multiplayer.player.left";
        let repeat = on[m::ANTISPAM] && line == self.last_line;
        self.last_line = line.to_string();
        let hide = repeat
            || (on[m::HIDEJOINS] && joins)
            || (on[m::HIDEADVANCE] && key.starts_with("chat.type.advancement."))
            || (on[m::WORDFILTER]
                && key.is_empty()
                && blocked.iter().any(|w| !w.is_empty() && lower.contains(&w.to_lowercase())));
        let mine = lower.starts_with(&format!("<{}>", me.to_lowercase()));
        let ping = !hide && on[m::MENTION] && !mine && !me.is_empty() && has_word(&lower, &me.to_lowercase());
        (hide, ping)
    }

    /// Why this message should wait, if it should. Sending the same text again
    /// within ten seconds always gets through.
    pub fn guard(&mut self, on: &[bool], text: &str, pos: [f64; 3], in_world: bool, ms: u64) -> Option<&'static str> {
        // a command only reaches the server, but a token has no business in one either
        let command = text.starts_with('/');
        let reason = if on[m::SECRETGUARD] && has_secret(text) {
            "That looks like a login token or key."
        } else if command {
            return None;
        } else if on[m::CONTACTGUARD] && has_contact_details(text) {
            "That looks like an email address or phone number."
        } else if on[m::TYPOGUARD] && mistyped_command(text) {
            "That looks like a mistyped command."
        } else if on[m::PASSGUARD] && mentions_password(text) {
            "That looks like a password or login command."
        } else if on[m::COORDGUARD] && in_world && gives_away(text, pos) {
            "That would tell everyone where you are."
        } else {
            return None;
        };
        let confirmed = self.held_back.as_ref().is_some_and(|(t, at)| t == text && ms.saturating_sub(*at) < CONFIRM_MS);
        if confirmed {
            self.held_back = None;
            return None;
        }
        self.held_back = Some((text.to_string(), ms));
        Some(reason)
    }
}

fn has_word(line: &str, word: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == word)
}

fn mistyped_command(text: &str) -> bool {
    let t = text.trim_start();
    let spaced = text.starts_with(' ') && t.starts_with('/');
    let prefixed = ["./", ".\\", "\\/", "t/", "7/"].iter().any(|p| t.starts_with(p));
    spaced || (prefixed && t.chars().any(char::is_alphabetic))
}

fn mentions_password(text: &str) -> bool {
    let lower = text.to_lowercase();
    ["/login ", "/register ", "password is", "my password", "my pass is"].iter().any(|s| lower.contains(s))
}

/// Two numbers close to your own x and z.
fn gives_away(text: &str, pos: [f64; 3]) -> bool {
    let numbers: Vec<f64> = text
        .split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
        .filter_map(|n| n.trim_matches('.').parse().ok())
        .collect();
    let near = |axis: f64| numbers.iter().position(|n| (n - axis).abs() <= 16.0 && axis.abs() > 100.0);
    matches!((near(pos[0]), near(pos[2])), (Some(a), Some(b)) if a != b)
}

/// Shorthand you type, swapped for the symbol before it is sent.
pub fn expand(text: &str) -> String {
    const PAIRS: [(&str, &str); 6] = [
        (":shrug:", "¯\\_(ツ)_/¯"),
        (":tableflip:", "(╯°□°)╯︵ ┻━┻"),
        (":unflip:", "┬─┬ ノ( ゜-゜ノ)"),
        (":heart:", "❤"),
        (":star:", "★"),
        (":tick:", "✔"),
    ];
    let out = PAIRS.iter().fold(text.to_string(), |s, (from, to)| s.replace(from, to));
    // the game refuses chat longer than 256 characters
    if out.chars().count() > 256 { text.to_string() } else { out }
}

/// Whether a server line announces the end of a round. Anything with a colon
/// before the words is somebody talking, not the server.
pub fn game_over(line: &str) -> bool {
    const ENDINGS: [&str; 7] =
        ["1st killer", "winner -", "winners -", "winning team", "game over!", "you won!", "victory!"];
    let lower = line.to_lowercase();
    ENDINGS.iter().any(|end| lower.find(end).is_some_and(|at| !lower[..at].contains(':')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ALL;

    fn all() -> Vec<bool> {
        vec![true; ALL.len()]
    }

    #[test]
    fn caps_and_restores() {
        let mut b = Behave::default();
        let mut now = Now { focused: true, menu: true, ..Now::default() };
        assert_eq!(b.settings(&all(), &now).fps_cap, 30);
        now.focused = false;
        assert_eq!(b.settings(&all(), &now).fps_cap, 10);
        now = Now { focused: true, in_world: true, fps: 12, ms: 1000, health: 20.0, ..Now::default() };
        assert!(!b.settings(&all(), &now).shorter_view);
        now.ms += SLOW_MS;
        assert!(b.settings(&all(), &now).shorter_view);
        now.fps = 90;
        now.ms += 1;
        assert!(b.settings(&all(), &now).shorter_view);
        now.ms += FAST_MS;
        assert!(!b.settings(&all(), &now).shorter_view);
    }

    #[test]
    fn chat_rules() {
        let mut b = Behave::default();
        let pos = [1200.0, 64.0, -860.0];
        assert!(b.guard(&all(), "base at 1204 -858", pos, true, 0).is_some());
        assert!(b.guard(&all(), "base at 1204 -858", pos, true, 500).is_none());
        assert!(b.guard(&all(), "selling 64 iron for 2", pos, true, 0).is_none());
        assert!(b.guard(&all(), "./spawn", pos, true, 0).is_some());
        assert!(b.guard(&all(), "my password is hunter2", pos, true, 0).is_some());
        assert!(b.guard(&all(), "/msg a 07700 900123", pos, true, 0).is_none());
        assert_eq!(b.incoming(&all(), &[], "", "<a> hi Steve!", "Steve"), (false, true));
        assert_eq!(b.incoming(&all(), &[], "", "<a> hi Steve!", "Steve"), (true, false));
        assert_eq!(b.incoming(&all(), &["spam".into()], "", "<a> SPAM", "Steve"), (true, false));
        assert!(b.incoming(&all(), &[], "multiplayer.player.left", "a left", "Steve").0);
        assert_eq!(expand("ok :heart:"), "ok ❤");
    }

    #[test]
    fn round_endings() {
        assert!(game_over("                 1st Killer - Steve - 5"));
        assert!(game_over("VICTORY!"));
        assert!(!game_over("[VIP] Alex: victory!"));
        assert!(!game_over("The game starts in 5 seconds"));
    }
}
