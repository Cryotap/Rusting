//! The Safety mods: spotting scams in chat, keeping secrets out of it, and
//! noticing when a mod file has changed since you last approved it.

use crate::hash::sha256;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

const LOGGERS: [&str; 5] = ["grabify.link", "iplogger.org", "iplogger.com", "2no.co", "yip.su"];
const BRANDS: [&str; 5] = ["discord", "minecraft", "mojang", "steam", "paypal"];
const BAIT: [&str; 8] = ["gift", "nitro", "free", "verify", "login", "secure", "claim", "reward"];
const TYPOS: [&str; 6] = ["dlscord", "disc0rd", "discrod", "rninecraft", "m0jang", "steamcomrnunity"];
const OFFICIAL: [&str; 8] = [
    "discord.com", "discord.gg", "discordapp.com", "minecraft.net", "mojang.com",
    "steamcommunity.com", "steampowered.com", "paypal.com",
];
const PHRASES: [&str; 9] = [
    "free nitro", "free cape", "free minecon", "send me your password", "your session id",
    "your token", "verify your account", "paste this into", "powershell",
];
const COSTLY: [&str; 12] =
    ["pay", "sell", "trade", "auction", "ah", "deposit", "withdraw", "gift", "transfer", "op", "disband", "delhome"];

/// The host of anything that looks like a web address, lower case.
pub fn host(word: &str) -> Option<String> {
    let rest = word.split_once("://").map_or(word, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next()?;
    // "discord.com@evil.example" goes to evil.example
    let after_user = authority.rsplit('@').next()?;
    let host = after_user.split(':').next()?.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (_, tld) = host.rsplit_once('.')?;
    (tld.len() >= 2 && tld.chars().all(char::is_alphabetic) && !host.contains("..")).then_some(host)
}

fn under(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|front| front.ends_with('.'))
}

fn suspicious_host(host: &str) -> bool {
    if OFFICIAL.iter().any(|d| under(host, d)) {
        return false;
    }
    LOGGERS.iter().any(|d| under(host, d))
        || TYPOS.iter().any(|t| host.contains(t))
        || host.split('.').any(|label| label.starts_with("xn--"))
        || !host.is_ascii()
        || (BRANDS.iter().any(|b| host.contains(b)) && BAIT.iter().any(|b| host.contains(b)))
}

pub fn scam_link(line: &str) -> bool {
    line.split_whitespace().filter_map(host).any(|h| suspicious_host(&h))
}

pub fn scam_talk(line: &str) -> bool {
    let lower = line.to_lowercase();
    PHRASES.iter().any(|p| lower.contains(p))
}

/// `clicks` holds what a message does when clicked, one per line:
/// `U<tab>shown text<tab>address` or `C<tab>command`.
pub fn hidden_action(clicks: &str) -> Option<String> {
    for line in clicks.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["U", shown, url] => {
                let real = host(url)?;
                let claimed = shown.split_whitespace().find_map(host);
                if claimed.is_some_and(|c| !under(&real, &c) && !under(&c, &real)) || suspicious_host(&real) {
                    return Some(format!("A link above really goes to {real}"));
                }
            }
            ["C", command] => {
                let name = command.trim_start_matches('/').split(' ').next().unwrap_or("");
                // plugins can be addressed as "plugin:command"
                let name = name.rsplit(':').next().unwrap_or("").to_lowercase();
                if COSTLY.contains(&name.as_str()) {
                    let shown: String = command.chars().take(60).collect();
                    return Some(format!("Clicking above would run /{}", shown.trim_start_matches('/')));
                }
            }
            _ => {}
        }
    }
    None
}

/// Login tokens, API keys and the like.
pub fn has_secret(text: &str) -> bool {
    text.split_whitespace().any(|w| {
        let plain = w.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        let mixed = w.chars().any(|c| c.is_ascii_digit())
            && w.chars().any(|c| c.is_ascii_lowercase())
            && w.chars().any(|c| c.is_ascii_uppercase());
        plain && ((w.starts_with("eyJ") && w.len() >= 20) || (w.len() >= 32 && mixed))
    })
}

pub fn has_contact_details(text: &str) -> bool {
    let email = text.split_whitespace().any(|w| {
        w.split_once('@').is_some_and(|(name, at)| !name.is_empty() && host(at).is_some())
    });
    let phone = text
        .split(|c: char| !(c.is_ascii_digit() || " +-()".contains(c)))
        .map(str::trim)
        .any(|run| {
            let digits = run.chars().filter(char::is_ascii_digit).count();
            (run.starts_with('+') || run.starts_with('0')) && (10..=15).contains(&digits)
        });
    email || phone
}

type Hashes = BTreeMap<String, String>;

fn scan(mods: &Path) -> Hashes {
    let Ok(dir) = std::fs::read_dir(mods) else {
        return Hashes::new();
    };
    dir.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "jar"))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, sha256(&std::fs::read(e.path()).ok()?))))
        .collect()
}

/// Compares `mods/` with what you approved last time. It runs inside the game,
/// after mods have loaded, so it is a tripwire and not a virus scanner.
#[derive(Default)]
pub struct ModWatch {
    record: PathBuf,
    current: Hashes,
    pending: Option<Receiver<Hashes>>,
    pub changes: Vec<String>,
}

impl ModWatch {
    /// Hashing happens on its own thread so the game does not wait for it.
    pub fn start(game_dir: &Path) -> ModWatch {
        let (send, receive) = channel();
        let mods = game_dir.join("mods");
        std::thread::spawn(move || send.send(scan(&mods)));
        ModWatch { record: game_dir.join("mod-hashes.txt"), pending: Some(receive), ..ModWatch::default() }
    }

    pub fn poll(&mut self) {
        let Some(current) = self.pending.as_ref().and_then(|p| p.try_recv().ok()) else {
            return;
        };
        self.pending = None;
        self.current = current;
        match std::fs::read_to_string(&self.record) {
            Ok(text) => {
                let approved: Hashes = text
                    .lines()
                    .filter_map(|l| l.split_once(' '))
                    .map(|(hash, name)| (name.to_string(), hash.to_string()))
                    .collect();
                self.changes = self
                    .current
                    .iter()
                    .filter_map(|(name, hash)| match approved.get(name) {
                        None => Some(format!("New: {name}")),
                        Some(old) if old != hash => Some(format!("Changed: {name}")),
                        _ => None,
                    })
                    .collect();
            }
            // first run: what is here now is the starting point
            Err(_) => self.approve(),
        }
    }

    pub fn approve(&mut self) {
        let text: String = self.current.iter().map(|(name, hash)| format!("{hash} {name}\n")).collect();
        if std::fs::write(&self.record, text).is_ok() {
            self.changes.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_scams_and_leaves_normal_chat() {
        assert!(scam_link("get it at https://discord-nitro-gift.example/x"));
        assert!(scam_link("look https://discord.com@grabify.link/abc"));
        assert!(!scam_link("join https://discord.gg/abc or play.minecraftsurvival.com"));
        assert!(!scam_link("ok... see you"));
        assert!(hidden_action("U\thttps://discord.gg/a\thttps://evil.example/a").is_some());
        assert!(hidden_action("U\tclick here\thttps://example.com").is_none());
        assert!(hidden_action("C\t/essentials:pay Bob 500").is_some());
        assert!(hidden_action("C\t/tpaccept").is_none());
        assert!(has_secret("eyJhbGciOiJIUzI1NiJ9.abc.def"));
        assert!(!has_secret("supercalifragilisticexpialidocious"));
        assert!(has_contact_details("mail me a.b@example.com"));
        assert!(has_contact_details("ring 07700 900123"));
        assert!(!has_contact_details("base at 1204 -858 64, selling 64 for 100"));
    }

    #[test]
    fn notices_changed_mod_files() {
        let dir = std::env::temp_dir().join(format!("rusting-watch-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::write(dir.join("mods/a.jar"), "one").unwrap();
        let run = || {
            let mut w = ModWatch::start(&dir);
            while w.pending.is_some() {
                w.poll();
                std::thread::yield_now();
            }
            w
        };
        assert!(run().changes.is_empty());
        std::fs::write(dir.join("mods/a.jar"), "two").unwrap();
        std::fs::write(dir.join("mods/b.jar"), "new").unwrap();
        let mut w = run();
        assert_eq!(w.changes, ["Changed: a.jar", "New: b.jar"]);
        w.approve();
        assert!(run().changes.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
