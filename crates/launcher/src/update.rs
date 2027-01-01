//! Replaces the launcher when a newer release is published, and keeps the
//! mod jars up to date inside each profile.
//!
//! A release carries `update.txt`: `build <number>` and then one
//! `<sha512>  <file>` line for each launcher and jar. Everything is checked
//! against its digest before it replaces anything.

use crate::{net, BUILDS};
use std::path::{Path, PathBuf};

/// Set by the release build. A copy built by hand has neither and never updates.
const FEED: Option<&str> = option_env!("RUSTING_FEED");
const BUILD: Option<&str> = option_env!("RUSTING_BUILD");
/// Stops a freshly started copy from updating again straight away.
const DONE: &str = "RUSTING_UPDATED";

/// What this system's launcher is called in a release.
const ASSET: &str = if cfg!(target_os = "android") {
    "Rusting-android.apk"
} else if cfg!(windows) {
    "rusting-windows-x86_64.exe"
} else if cfg!(target_os = "macos") {
    "rusting-macos-aarch64"
} else {
    "rusting-linux-x86_64"
};

pub struct Update {
    feed: &'static str,
    digest: String,
}

/// The new launcher's digest, if the list describes something newer than `own`.
/// Jars are not part of this: they are fetched into a profile when it is played.
fn newer(list: &str, own: u64) -> Option<String> {
    let build: u64 = list.lines().next()?.strip_prefix("build ")?.trim().parse().ok()?;
    if build <= own {
        return None;
    }
    listed(list, ASSET).map(str::to_string)
}

pub fn check() -> Option<Update> {
    if std::env::var_os(DONE).is_some() {
        return None;
    }
    let (feed, own) = (FEED?, BUILD?.parse().ok()?);
    let list = net::get(&format!("{feed}update.txt"), &[]).ok()?;
    newer(&list, own).map(|digest| Update { feed, digest })
}

/// The digest the list gives for `name`.
fn listed<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(digest, file)| file.trim() == name && digest.len() == 128)
        .map(|(digest, _)| digest)
}

/// False for a copy built by hand, which uses the jars lying beside it.
pub fn released() -> bool {
    FEED.is_some()
}

fn matches(file: &Path, digest: &str) -> bool {
    std::fs::read(file).is_ok_and(|bytes| rusting_core::hash::sha512(&bytes).eq_ignore_ascii_case(digest))
}

/// Makes `to` the release's current copy of `name`, downloading only if it differs.
pub fn fetch(name: &str, to: &Path) -> Result<(), String> {
    let feed = FEED.ok_or("this copy was not built from a release")?;
    let list = net::get(&format!("{feed}update.txt"), &[])?;
    let digest = listed(&list, name).ok_or("the release does not have it")?;
    if matches(to, digest) {
        return Ok(());
    }
    net::download(&format!("{feed}{name}"), to, digest)
}

/// Jars that came with a download, or that an older launcher left beside
/// itself, are kept here for playing offline.
pub fn store() -> Result<PathBuf, String> {
    Ok(crate::profile::home()?.join(".rusting").join("jars"))
}

fn gather(from: &Path, into: &Path) {
    for version in BUILDS {
        let name = format!("rusting-{version}.jar");
        let jar = from.join(&name);
        if !jar.is_file() || std::fs::create_dir_all(into).is_err() {
            continue;
        }
        let to = into.join(&name);
        // renaming fails across drives, so copy and remove then
        if std::fs::rename(&jar, &to).is_err() && std::fs::copy(&jar, &to).is_ok() {
            let _ = std::fs::remove_file(&jar);
        }
    }
}

/// Where the old launcher waits to be deleted: a running program can be renamed
/// but not overwritten.
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Puts the checked download where the running launcher is.
fn swap(fresh: &Path, exe: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(fresh, std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = std::fs::remove_file(old(exe));
    std::fs::rename(exe, old(exe))?;
    std::fs::rename(fresh, exe).inspect_err(|_| {
        let _ = std::fs::rename(old(exe), exe);
    })
}

impl Update {
    /// Installs the new launcher and returns it.
    pub fn apply(&self) -> Result<PathBuf, String> {
        // Android installs an app itself: hand it the checked package
        if cfg!(target_os = "android") {
            let package = std::env::temp_dir().join("update.apk");
            net::download(&format!("{}{ASSET}", self.feed), &package, &self.digest)?;
            return Ok(package);
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // beside the launcher, so the swap is a rename on one drive
        let fresh = exe.with_extension("new");
        net::download(&format!("{}{ASSET}", self.feed), &fresh, &self.digest)?;
        swap(&fresh, &exe).map_err(|e| e.to_string())?;
        Ok(exe)
    }
}

pub fn restart(exe: &Path) -> bool {
    net::quiet(exe).env(DONE, "1").spawn().is_ok()
}

/// Clears away what an update left behind, and moves stray jars out of the
/// folder the launcher was downloaded to.
pub fn tidy() {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::remove_file(old(&exe));
    if let (true, Some(folder), Ok(store)) = (released(), exe.parent(), store()) {
        let _ = std::fs::remove_dir_all(folder.join(".update"));
        gather(folder, &store);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_a_newer_launcher() {
        let digest = "a".repeat(128);
        let list = format!("build 12\n{digest}  {ASSET}\n{digest}  rusting-26.4.jar\n{digest}  ../evil\nshort  rusting-1.21.1.jar\n");
        assert_eq!(newer(&list, 11), Some(digest.clone()));
        assert!(newer(&list, 12).is_none());
        assert_eq!(listed(&list, "rusting-26.4.jar").map(str::len), Some(128));
        assert!(listed(&list, "rusting-1.21.1.jar").is_none());
        assert!(newer(&format!("build 99\n{digest}  rusting-26.4.jar\n"), 1).is_none());
        assert!(newer("<html>not found</html>", 1).is_none());
    }

    #[test]
    fn swaps_the_launcher_and_moves_stray_jars() {
        let dir = std::env::temp_dir().join(format!("rusting-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, fresh) = (dir.join("launcher"), dir.join("launcher.new"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&fresh, "new").unwrap();
        swap(&fresh, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(old(&exe)).unwrap(), "old");

        std::fs::write(dir.join("rusting-26.4.jar"), "jar").unwrap();
        std::fs::write(dir.join("holiday.jar"), "theirs").unwrap();
        gather(&dir, &dir.join("store"));
        assert!(!dir.join("rusting-26.4.jar").exists());
        assert_eq!(std::fs::read_to_string(dir.join("store/rusting-26.4.jar")).unwrap(), "jar");
        assert!(dir.join("holiday.jar").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
