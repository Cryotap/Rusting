//! Replaces the launcher and its jars when a newer release is published.
//!
//! A release carries `update.txt`: `build <number>` and then one
//! `<sha512>  <file>` line for each launcher and jar. Everything is downloaded
//! and checked before anything on disk is touched.

use crate::{net, BUILDS};
use std::path::{Path, PathBuf};

/// Set by the release build. A copy built by hand has neither and never updates.
const FEED: Option<&str> = option_env!("RUSTING_FEED");
const BUILD: Option<&str> = option_env!("RUSTING_BUILD");
/// Stops a freshly started copy from updating again straight away.
const DONE: &str = "RUSTING_UPDATED";

/// What this system's launcher is called in a release.
const ASSET: &str = if cfg!(windows) {
    "rusting-windows-x86_64.exe"
} else if cfg!(target_os = "macos") {
    "rusting-macos-aarch64"
} else {
    "rusting-linux-x86_64"
};

pub struct Update {
    feed: &'static str,
    /// name in the release and its digest
    files: Vec<(String, String)>,
}

/// The files to fetch, if the list describes something newer than `own`.
/// Only names we ship are accepted, so a list cannot write anywhere else.
fn newer(list: &str, own: u64) -> Option<Vec<(String, String)>> {
    let mut lines = list.lines();
    let build: u64 = lines.next()?.strip_prefix("build ")?.trim().parse().ok()?;
    if build <= own {
        return None;
    }
    let jars: Vec<String> = BUILDS.iter().map(|v| format!("rusting-{v}.jar")).collect();
    let files: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(char::is_whitespace))
        .map(|(digest, name)| (name.trim().to_string(), digest.to_string()))
        .filter(|(name, digest)| (name == ASSET || jars.contains(name)) && digest.len() == 128)
        .collect();
    // without a launcher in it the list is incomplete
    files.iter().any(|(name, _)| name == ASSET).then_some(files)
}

pub fn check() -> Option<Update> {
    if std::env::var_os(DONE).is_some() {
        return None;
    }
    let (feed, own) = (FEED?, BUILD?.parse().ok()?);
    let list = net::get(&format!("{feed}update.txt"), &[]).ok()?;
    newer(&list, own).map(|files| Update { feed, files })
}

/// The digest the list gives for `name`.
fn listed<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(digest, file)| file.trim() == name && digest.len() == 128)
        .map(|(digest, _)| digest)
}

/// Gets one file from the latest release, for a launcher that arrived without it.
pub fn fetch(name: &str, to: &Path) -> Result<(), String> {
    let feed = FEED.ok_or("this copy was not built from a release")?;
    let list = net::get(&format!("{feed}update.txt"), &[])?;
    let digest = listed(&list, name).ok_or("the release does not have it")?;
    net::download(&format!("{feed}{name}"), to, digest)
}

/// Where the old launcher waits to be deleted: a running program can be renamed
/// but not overwritten.
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Moves checked downloads from `staging` over the installed files.
fn swap(staging: &Path, exe: &Path, names: &[&str]) -> std::io::Result<()> {
    let folder = exe.parent().unwrap_or(Path::new("."));
    for name in names.iter().filter(|n| **n != ASSET) {
        std::fs::rename(staging.join(name), folder.join(name))?;
    }
    let fresh = staging.join(ASSET);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = std::fs::remove_file(old(exe));
    std::fs::rename(exe, old(exe))?;
    std::fs::rename(&fresh, exe).inspect_err(|_| {
        let _ = std::fs::rename(old(exe), exe);
    })
}

impl Update {
    /// Installs the new files and returns the launcher to start.
    pub fn apply(&self, mut progress: impl FnMut(usize, usize)) -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let folder = exe.parent().ok_or("no launcher folder")?;
        let staging = folder.join(".update");
        std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        for (i, (name, digest)) in self.files.iter().enumerate() {
            progress(i + 1, self.files.len());
            net::download(&format!("{}{name}", self.feed), &staging.join(name), digest)?;
        }
        let names: Vec<&str> = self.files.iter().map(|(name, _)| name.as_str()).collect();
        swap(&staging, &exe, &names).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&staging);
        Ok(exe)
    }
}

pub fn restart(exe: &Path) -> bool {
    net::quiet(exe).env(DONE, "1").spawn().is_ok()
}

/// Clears away what the last update left behind.
pub fn tidy() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old(&exe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_newer_lists_of_known_files() {
        let digest = "a".repeat(128);
        let list = format!("build 12\n{digest}  {ASSET}\n{digest}  rusting-26.4.jar\n{digest}  ../evil\nshort  rusting-1.21.1.jar\n");
        let files = newer(&list, 11).unwrap();
        assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), [ASSET, "rusting-26.4.jar"]);
        assert!(newer(&list, 12).is_none());
        assert_eq!(listed(&list, "rusting-26.4.jar").map(str::len), Some(128));
        assert!(listed(&list, "rusting-1.21.1.jar").is_none());
        assert!(newer(&format!("build 99\n{digest}  rusting-26.4.jar\n"), 1).is_none());
        assert!(newer("<html>not found</html>", 1).is_none());
    }

    #[test]
    fn swaps_in_the_new_files() {
        let dir = std::env::temp_dir().join(format!("rusting-update-{}", std::process::id()));
        let staging = dir.join(".update");
        std::fs::create_dir_all(&staging).unwrap();
        let exe = dir.join("launcher");
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(staging.join(ASSET), "new").unwrap();
        std::fs::write(staging.join("rusting-26.4.jar"), "jar").unwrap();
        swap(&staging, &exe, &[ASSET, "rusting-26.4.jar"]).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(dir.join("rusting-26.4.jar")).unwrap(), "jar");
        assert_eq!(std::fs::read_to_string(old(&exe)).unwrap(), "old");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
