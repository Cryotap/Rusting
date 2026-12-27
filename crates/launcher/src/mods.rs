//! Keeps `mods/` in step with the toggles. Only files we installed are ever
//! touched, so anything you drop in yourself stays put.

use crate::net;
use rusting_core::json::Json;
use rusting_core::state::Config;
use rusting_core::thirdparty;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct Release {
    /// the toggle that caused this file to be installed
    owner: &'static str,
    project: String,
    pub file: String,
    pub url: String,
    pub sha512: String,
    pub sha1: String,
    pub size: f64,
    requires: Vec<String>,
}

pub fn safe_file_name(name: &str) -> bool {
    name.ends_with(".jar")
        && !name.starts_with('.')
        && name.len() < 160
        && name.chars().all(|c| c.is_ascii_alphanumeric() || " ._+-()[]".contains(c))
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn pick(list: &Json) -> Option<Release> {
    let v = list
        .arr()
        .iter()
        .find(|v| v.get("version_type").and_then(Json::str) == Some("release"))
        .or_else(|| list.arr().first())?;
    let files = v.get("files")?.arr();
    let f = files
        .iter()
        .find(|f| f.get("primary").and_then(Json::bool) == Some(true))
        .or_else(|| files.first())?;
    Some(Release {
        owner: "",
        project: v.get("project_id")?.str()?.to_string(),
        file: f.get("filename")?.str()?.to_string(),
        url: f.get("url")?.str()?.to_string(),
        sha512: f.get("hashes")?.get("sha512")?.str()?.to_string(),
        sha1: f.get("hashes")?.get("sha1").and_then(Json::str).unwrap_or("").to_string(),
        size: match f.get("size") {
            Some(Json::Num(n)) => *n,
            _ => 0.0,
        },
        requires: v
            .get("dependencies")
            .map(Json::arr)
            .unwrap_or_default()
            .iter()
            .filter(|d| d.get("dependency_type").and_then(Json::str) == Some("required"))
            .filter_map(|d| d.get("project_id")?.str().map(str::to_string))
            .collect(),
    })
}

fn resolve(id: &str, mc: &str, seen: &mut BTreeSet<String>, plan: &mut Vec<Release>) -> Result<(), String> {
    if seen.contains(id) {
        return Ok(());
    }
    if !safe_id(id) {
        return Err("bad project id".into());
    }
    let body = net::get(
        &format!("https://api.modrinth.com/v2/project/{id}/version"),
        &[("loaders", "[\"fabric\"]"), ("game_versions", &format!("[\"{mc}\"]"))],
    )?;
    let release = Json::parse(&body)
        .as_ref()
        .and_then(pick)
        .ok_or_else(|| format!("no Fabric build for {mc} yet"))?;
    if !safe_file_name(&release.file) {
        return Err(format!("unsafe file name from server: {:?}", release.file));
    }
    seen.insert(id.to_string());
    if seen.insert(release.project.clone()) || release.project == id {
        for dep in &release.requires {
            resolve(dep, mc, seen, plan)?;
        }
        plan.push(release);
    }
    Ok(())
}

/// Every file needed for the given mods, or an error if any of them is missing.
pub fn plan(mc: &str, slugs: &[&str]) -> Result<Vec<Release>, String> {
    let (mut plan, mut seen) = (Vec::new(), BTreeSet::new());
    for slug in slugs {
        resolve(slug, mc, &mut seen, &mut plan).map_err(|e| format!("{slug}: {e}"))?;
    }
    if plan.iter().any(|r| !net::allowed(&r.url) || r.sha1.is_empty()) {
        return Err("unexpected download details from Modrinth".into());
    }
    Ok(plan)
}

pub fn sync(instance: &Path, mc: &str) -> Result<(), String> {
    let dir = instance.join("mods");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cfg = Config::load(instance);
    cfg.save().map_err(|e| e.to_string())?;

    let mut plan = Vec::new();
    let mut seen = BTreeSet::new();
    let mut failed = false;
    for m in thirdparty::ALL.iter().filter(|m| cfg.mods[m.slug]) {
        let (mark, mut attempt) = (plan.len(), seen.clone());
        match resolve(m.slug, mc, &mut attempt, &mut plan) {
            Ok(()) => {
                seen = attempt;
                plan[mark..].iter_mut().for_each(|r| r.owner = m.slug);
            }
            Err(e) => {
                // never install a mod whose dependency could not be found
                plan.truncate(mark);
                failed = true;
                println!("  skipped {}: {e}", m.name);
            }
        }
    }

    let record = instance.join("managed-mods.json");
    // managed-mods.json maps each file we installed to the toggle that owns it
    let old = match std::fs::read_to_string(&record).ok().and_then(|s| Json::parse(&s)) {
        Some(Json::Obj(map)) => map,
        _ => BTreeMap::new(),
    };

    let mut managed = BTreeMap::new();
    for r in &plan {
        let dest = dir.join(&r.file);
        let current = std::fs::read(&dest).is_ok_and(|b| rusting_core::hash::sha512(&b) == r.sha512);
        if !current {
            println!("  downloading {}", r.file);
            net::download(&r.url, &dest, &r.sha512)?;
        }
        managed.insert(r.file.clone(), Json::Str(r.owner.into()));
    }
    for (name, owner) in old {
        if !safe_file_name(&name) || managed.contains_key(&name) {
            continue;
        }
        let switched_off = owner.str().and_then(|o| cfg.mods.get(o)) == Some(&false);
        if failed && !switched_off {
            // the API may just be unreachable, so keep what already worked
            managed.insert(name, owner);
        } else {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    std::fs::write(record, Json::Obj(managed).dump()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_tricks() {
        assert!(safe_file_name("sodium-fabric-0.6.0+mc1.21.1.jar"));
        for bad in ["../x.jar", "a/b.jar", "a\\b.jar", ".hidden.jar", "x.exe", "C:x.jar"] {
            assert!(!safe_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn prefers_full_releases() {
        let file = r#"[{"filename":"m.jar","url":"u","hashes":{"sha512":"h"}}]"#;
        let list = Json::parse(&format!(
            r#"[{{"version_type":"beta","project_id":"b","files":{file}}},
                {{"version_type":"release","project_id":"r","files":{file}}}]"#
        ))
        .unwrap();
        assert_eq!(pick(&list).unwrap().project, "r");
    }
}
