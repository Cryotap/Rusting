//! Choices that apply to every version: how much memory the game gets, which
//! Java runs it, extra Java arguments and how hard downloads may work.

use crate::profile;
use rusting_core::json::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The Java releases the supported game versions need.
pub const JAVAS: [u32; 2] = [25, 21];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// Megabytes, or 0 to size it to the computer.
    pub memory: u64,
    /// The player's own Java for a release; absent means Rusting fetches one.
    pub java: BTreeMap<u32, String>,
    pub args: String,
    pub downloads: u64,
    /// Two letters, or empty to follow the computer.
    pub language: String,
    /// Ask the computer to run the game on its faster graphics card.
    pub gpu: bool,
    /// Let Java and the game use every processor core for background work.
    pub threads: bool,
}

fn is_language(code: &str) -> bool {
    code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase())
}

impl Default for Settings {
    fn default() -> Self {
        Settings { memory: 0, java: BTreeMap::new(), args: String::new(), downloads: 24, language: String::new(), gpu: false, threads: false }
    }
}

fn file() -> Result<PathBuf, String> {
    Ok(profile::home()?.join(".rusting").join("launcher.json"))
}

impl Settings {
    pub fn load() -> Settings {
        let text = file().ok().and_then(|f| std::fs::read_to_string(f).ok());
        text.as_deref().and_then(Json::parse).map_or_else(Settings::default, |j| Settings::from(&j))
    }

    fn from(j: &Json) -> Settings {
        let mut out = Settings::default();
        let number = |key: &str| match j.get(key) {
            Some(Json::Num(n)) if *n >= 0.0 => Some(*n as u64),
            _ => None,
        };
        out.memory = number("memory").map_or(0, clean_memory);
        out.downloads = number("downloads").map_or(out.downloads, |n| n.clamp(1, 50));
        out.args = j.get("args").and_then(Json::str).unwrap_or("").to_string();
        out.language = j.get("language").and_then(Json::str).filter(|l| is_language(l)).unwrap_or("").to_string();
        out.gpu = number("gpu") == Some(1);
        out.threads = number("threads") == Some(1);
        for major in JAVAS {
            if let Some(path) = j.get(&format!("java{major}")).and_then(Json::str) {
                out.java.insert(major, path.to_string());
            }
        }
        out
    }

    fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("memory".to_string(), Json::Num(self.memory as f64));
        map.insert("downloads".to_string(), Json::Num(self.downloads as f64));
        map.insert("gpu".to_string(), Json::Num(f64::from(u8::from(self.gpu))));
        map.insert("threads".to_string(), Json::Num(f64::from(u8::from(self.threads))));
        map.insert("args".to_string(), Json::Str(self.args.clone()));
        map.insert("language".to_string(), Json::Str(self.language.clone()));
        for (major, path) in &self.java {
            map.insert(format!("java{major}"), Json::Str(path.clone()));
        }
        Json::Obj(map)
    }

    /// Changes one setting; refuses anything that would stop the game starting.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        let number = || value.parse::<u64>().map_err(|_| "That is not a number".to_string());
        match key {
            "memory" => self.memory = clean_memory(number()?),
            "downloads" => self.downloads = number()?.clamp(1, 50),
            "gpu" => self.gpu = number()? == 1,
            "threads" => self.threads = number()? == 1,
            "args" => {
                if value.len() > 2000 || value.split_whitespace().any(|a| !a.starts_with('-')) {
                    return Err("Each Java argument has to start with a dash".into());
                }
                self.args = value.to_string();
            }
            "language" if value.is_empty() || is_language(value) => self.language = value.to_string(),
            "java25" | "java21" => {
                let major = if key == "java25" { 25 } else { 21 };
                if value.is_empty() {
                    self.java.remove(&major);
                } else if java_release(Path::new(value)) == Some(major) {
                    self.java.insert(major, value.to_string());
                } else {
                    return Err(format!("That is not Java {major}. Pick the java program inside its bin folder."));
                }
            }
            _ => return Err("No such setting".into()),
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let file = file()?;
        std::fs::create_dir_all(file.parent().ok_or("bad path")?).map_err(|e| e.to_string())?;
        std::fs::write(file, self.to_json().dump()).map_err(|e| e.to_string())
    }
}

/// Keeps a chosen amount within what the game can start with.
fn clean_memory(mb: u64) -> u64 {
    if mb == 0 {
        0
    } else {
        mb.clamp(1024, 65536)
    }
}

/// Which Java release a `java` program belongs to, read from the file every
/// Java carries, so nothing has to be run to find out.
pub fn java_release(program: &Path) -> Option<u32> {
    let name = program.file_name()?.to_str()?.to_ascii_lowercase();
    if !program.is_file() || !matches!(name.as_str(), "java" | "java.exe" | "javaw.exe") {
        return None;
    }
    let text = std::fs::read_to_string(program.parent()?.parent()?.join("release")).ok()?;
    let version = text.lines().find_map(|l| l.strip_prefix("JAVA_VERSION="))?;
    version.trim_matches('"').split(['.', '+', '-']).next()?.parse().ok()
}

/// Looks in the usual places for a Java of the wanted release.
pub fn detect(major: u32) -> Option<PathBuf> {
    let home = profile::home().ok()?;
    let mut roots = vec![home.join(".rusting/store/java"), home.join("ModrinthApp/meta/java_versions")];
    if cfg!(windows) {
        for folder in ["Java", "Eclipse Adoptium", "Zulu", "Microsoft", "BellSoft"] {
            roots.push(Path::new("C:\\Program Files").join(folder));
        }
    } else if cfg!(target_os = "macos") {
        roots.push("/Library/Java/JavaVirtualMachines".into());
    } else {
        roots.push("/usr/lib/jvm".into());
    }
    let program = if cfg!(windows) { "bin/javaw.exe" } else { "bin/java" };
    roots.iter().filter_map(|r| std::fs::read_dir(r).ok()).flatten().flatten().find_map(|entry| {
        [program.to_string(), format!("Contents/Home/{program}"), format!("jre.bundle/Contents/Home/{program}")]
            .iter()
            .map(|tail| entry.path().join(tail))
            .find(|p| java_release(p) == Some(major))
    })
}

/// Removes what can be fetched again: version details and unfinished downloads.
pub fn purge(root: &Path) -> u64 {
    let mut freed = 0;
    let mut folders = vec![root.join("store")];
    while let Some(folder) = folders.pop() {
        let versions = folder.ends_with("versions");
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext == "part" || (versions && ext == "json") {
                let size = entry.metadata().map_or(0, |m| m.len());
                if std::fs::remove_file(&path).is_ok() {
                    freed += size;
                }
            }
        }
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_sensible_choices() {
        let mut s = Settings::default();
        s.set("memory", "100").unwrap();
        assert_eq!(s.memory, 1024);
        s.set("downloads", "900").unwrap();
        assert_eq!(s.downloads, 50);
        s.set("args", "-XX:+UseZGC -Dx=1").unwrap();
        s.set("gpu", "1").unwrap();
        s.set("threads", "1").unwrap();
        assert!(s.gpu && s.threads);
        assert!(s.set("args", "-Xss2M evil.Main").is_err());
        assert!(s.set("java21", "/no/such/java").is_err());
        assert_eq!(Settings::from(&Json::parse(&s.to_json().dump()).unwrap()), s);
    }

    #[test]
    fn reads_a_java_release_without_running_it() {
        let dir = std::env::temp_dir().join(format!("rusting-java-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/java"), "").unwrap();
        std::fs::write(dir.join("release"), "IMPLEMENTOR=\"x\"\nJAVA_VERSION=\"21.0.4\"\n").unwrap();
        assert_eq!(java_release(&dir.join("bin/java")), Some(21));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
