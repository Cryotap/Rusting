//! Adds a Fabric profile to the official launcher. Sign-in stays with Mojang's
//! launcher, so this program never sees an account or a token.

use crate::net;
use rusting_core::json::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn home() -> Result<PathBuf, String> {
    let var = if cfg!(windows) { "APPDATA" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).ok_or(format!("{var} is not set"))
}

pub fn minecraft_dir() -> Result<PathBuf, String> {
    Ok(if cfg!(windows) {
        home()?.join(".minecraft")
    } else if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/minecraft")
    } else {
        home()?.join(".minecraft")
    })
}

pub fn valid_version(mc: &str) -> bool {
    let parts: Vec<u32> = mc.split('.').map_while(|p| p.parse().ok()).collect();
    if parts.len() != mc.split('.').count() || parts.len() < 2 || parts.len() > 3 {
        return false;
    }
    let patch = parts.get(2).copied().unwrap_or(0);
    match (parts[0], parts[1]) {
        (1, 21) => patch >= 1,
        (26, minor) => (1..=4).contains(&minor),
        _ => false,
    }
}

fn fabric_profile(mc: &str, mc_dir: &Path) -> Result<String, String> {
    let base = format!("https://meta.fabricmc.net/v2/versions/loader/{mc}");
    let list = Json::parse(&net::get(&base, &[])?).ok_or("bad loader list")?;
    let loader = list
        .arr()
        .iter()
        .filter_map(|e| e.get("loader"))
        .find(|l| l.get("stable").and_then(Json::bool) == Some(true))
        .and_then(|l| l.get("version")?.str())
        .filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '+'))
        .ok_or("no stable Fabric loader for this version")?;
    let body = net::get(&format!("{base}/{loader}/profile/json"), &[])?;
    let id = Json::parse(&body)
        .and_then(|j| j.get("id")?.str().map(str::to_string))
        .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c)) && !id.starts_with('.'))
        .ok_or("bad profile from Fabric")?;
    let dir = mc_dir.join("versions").join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{id}.json")), body).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn add(mc: &str, instance: &Path) -> Result<(), String> {
    let mc_dir = minecraft_dir()?;
    let file = mc_dir.join("launcher_profiles.json");
    let text = std::fs::read_to_string(&file)
        .map_err(|_| "open the official Minecraft Launcher once, close it, then run this again")?;
    let mut root = match Json::parse(&text) {
        Some(Json::Obj(m)) => m,
        _ => return Err("launcher_profiles.json is not valid JSON; leaving it alone".into()),
    };
    let version = fabric_profile(mc, &mc_dir)?;
    let entry = [
        ("name", format!("Rusting {mc}")),
        ("type", "custom".into()),
        ("lastVersionId", version),
        ("gameDir", instance.to_string_lossy().into_owned()),
        ("icon", "Furnace".into()),
    ];
    let entry = Json::Obj(entry.into_iter().map(|(k, v)| (k.to_string(), Json::Str(v))).collect());
    if let Json::Obj(profiles) = root.entry("profiles".into()).or_insert(Json::Obj(BTreeMap::new())) {
        profiles.insert(format!("rusting-{mc}"), entry);
    }
    std::fs::write(file.with_extension("json.rusting-backup"), text).map_err(|e| e.to_string())?;
    std::fs::write(&file, Json::Obj(root).dump()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::valid_version;

    #[test]
    fn supported_range() {
        for ok in ["1.21.1", "1.21.11", "26.1", "26.1.2", "26.4", "26.4.1"] {
            assert!(valid_version(ok), "{ok}");
        }
        for bad in ["1.21", "1.20.6", "26.5", "1.21.1/..", "26.x", "", "26"] {
            assert!(!valid_version(bad), "{bad}");
        }
    }
}
