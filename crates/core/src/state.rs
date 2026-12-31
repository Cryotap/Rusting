//! Settings, persisted as `rusting.json` in the game directory.

use crate::json::Json;
use crate::gear::{Choices, CHOICES};
use crate::{modules, theme, thirdparty};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Config {
    path: PathBuf,
    /// what the player has chosen
    pub on: Vec<bool>,
    /// what is actually running: the choices, less anything barred here
    pub live: Vec<bool>,
    /// other people share the world, so nothing that could get you banned runs
    locked: bool,
    /// the options that are a pick from a list, see `gear`
    pub picks: Choices,
    pub mods: BTreeMap<String, bool>,
    /// index into `theme::ALL`
    pub theme: usize,
    /// for the chat word filter; edit the list in rusting.json
    pub blocked_words: Vec<String>,
    /// the Twitch channel whose chat is shown, empty for none
    pub twitch: String,
}

impl Config {
    pub fn load(dir: &Path) -> Config {
        let path = dir.join("rusting.json");
        let saved = std::fs::read_to_string(&path).ok().and_then(|s| Json::parse(&s));
        let flag = |section: &str, key: &str, fallback: bool| {
            saved
                .as_ref()
                .and_then(|j| j.get(section)?.get(key)?.bool())
                .unwrap_or(fallback)
        };
        let theme = theme::index_of(saved.as_ref().and_then(|j| j.get("theme")?.str()).unwrap_or(""));
        theme::select(theme);
        let mut on: Vec<bool> = modules::ALL.iter().map(|m| flag("modules", m.id, m.default_on)).collect();
        // building for you is asked for afresh every time
        on[modules::SCHEMBUILD] = false;
        Config {
            theme,
            live: on.clone(),
            locked: false,
            picks: std::array::from_fn(|i| {
                let saved = saved.as_ref().and_then(|j| j.get("choices")?.get(CHOICES[i].id)?.str());
                CHOICES[i].values.iter().position(|v| Some(*v) == saved).unwrap_or(0) as u8
            }),
            on,
            mods: thirdparty::ALL
                .iter()
                .map(|m| (m.slug.to_string(), m.library || flag("mods", m.slug, m.default_on)))
                .collect(),
            twitch: saved
                .as_ref()
                .and_then(|j| crate::stream::channel(j.get("twitch")?.str()?))
                .unwrap_or_default(),
            blocked_words: saved
                .as_ref()
                .and_then(|j| j.get("blocked_words"))
                .map(|list| list.arr().iter().filter_map(|w| w.str().map(str::to_string)).collect())
                .unwrap_or_default(),
            path,
        }
    }

    /// On joining a world or server.
    pub fn joined(&mut self) {
        self.on[modules::SCHEMBUILD] = false;
        self.refresh();
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn lock(&mut self, locked: bool) {
        self.locked = locked;
        self.refresh();
    }

    /// Call after changing `on`.
    pub fn refresh(&mut self) {
        let locked = self.locked;
        self.live = self.on.iter().enumerate().map(|(i, &on)| on && !(locked && modules::barred(i))).collect();
    }

    /// Where the translator and its language packs live.
    pub fn packs(&self) -> std::path::PathBuf {
        self.path.with_file_name("translate")
    }

    pub fn save(&self) -> std::io::Result<()> {
        let modules = modules::ALL
            .iter()
            .zip(&self.on)
            .map(|(m, on)| (m.id.to_string(), Json::Bool(*on)))
            .collect();
        let mods = self.mods.iter().map(|(k, v)| (k.clone(), Json::Bool(*v))).collect();
        let choices = CHOICES
            .iter()
            .zip(self.picks)
            .map(|(c, pick)| (c.id.to_string(), Json::Str(c.values[usize::from(pick)].to_string())))
            .collect();
        let root = Json::Obj(BTreeMap::from([
            ("choices".to_string(), Json::Obj(choices)),
            ("modules".to_string(), Json::Obj(modules)),
            ("mods".to_string(), Json::Obj(mods)),
            ("theme".to_string(), Json::Str(theme::ALL[self.theme].id.to_string())),
            ("twitch".to_string(), Json::Str(self.twitch.clone())),
            (
                "blocked_words".to_string(),
                Json::Arr(self.blocked_words.iter().cloned().map(Json::Str).collect()),
            ),
        ]));
        // write then rename, so a crash never leaves half a file
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, root.dump())?;
        std::fs::rename(tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules as m;

    #[test]
    fn nothing_bannable_runs_in_shared_worlds() {
        let dir = std::env::temp_dir().join(format!("rusting-lock-{}", std::process::id()));
        let mut cfg = Config::load(&dir);
        cfg.on[m::ZOOM] = true;
        cfg.refresh();
        assert!(cfg.live[m::ZOOM]);
        cfg.lock(true);
        assert!(!cfg.live[m::ZOOM] && cfg.on[m::ZOOM], "off, but the choice is kept");
        assert!(cfg.live[m::FPS], "harmless ones carry on");
        cfg.lock(false);
        assert!(cfg.live[m::ZOOM]);
        // schematics stay usable among others, but building waits to be asked
        cfg.on[m::SCHEMBUILD] = true;
        cfg.lock(true);
        assert!(cfg.live[m::SCHEMBUILD]);
        cfg.joined();
        assert!(!cfg.live[m::SCHEMBUILD] && !cfg.on[m::SCHEMBUILD]);
    }
}
