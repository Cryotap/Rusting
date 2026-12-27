//! Settings, persisted as `rusting.json` in the game directory.

use crate::json::Json;
use crate::{modules, theme, thirdparty};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Config {
    path: PathBuf,
    pub on: Vec<bool>,
    pub mods: BTreeMap<String, bool>,
    pub sync_url: String,
    /// index into `theme::ALL`
    pub theme: usize,
    /// for the chat word filter; edit the list in rusting.json
    pub blocked_words: Vec<String>,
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
        Config {
            theme,
            on: modules::ALL.iter().map(|m| flag("modules", m.id, m.default_on)).collect(),
            mods: thirdparty::ALL
                .iter()
                .map(|m| (m.slug.to_string(), m.library || flag("mods", m.slug, m.default_on)))
                .collect(),
            sync_url: saved
                .as_ref()
                .and_then(|j| j.get("sync_url")?.str())
                .unwrap_or("")
                .to_string(),
            blocked_words: saved
                .as_ref()
                .and_then(|j| j.get("blocked_words"))
                .map(|list| list.arr().iter().filter_map(|w| w.str().map(str::to_string)).collect())
                .unwrap_or_default(),
            path,
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let modules = modules::ALL
            .iter()
            .zip(&self.on)
            .map(|(m, on)| (m.id.to_string(), Json::Bool(*on)))
            .collect();
        let mods = self.mods.iter().map(|(k, v)| (k.clone(), Json::Bool(*v))).collect();
        let root = Json::Obj(BTreeMap::from([
            ("modules".to_string(), Json::Obj(modules)),
            ("mods".to_string(), Json::Obj(mods)),
            ("theme".to_string(), Json::Str(theme::ALL[self.theme].id.to_string())),
            ("sync_url".to_string(), Json::Str(self.sync_url.clone())),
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
