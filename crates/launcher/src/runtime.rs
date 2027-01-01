//! Fetches the Java the phone runs the game with, and makes sure it starts.
//! It is built from OpenJDK's source by our own `runtime` workflow, and each
//! download is pinned here by its digest.

use crate::{java, net, phone, profile};
use std::path::{Path, PathBuf};

const RELEASE: &str = "https://github.com/Cryotap/Rusting/releases/download/runtime-1/";

/// Java's major version and the SHA-512 of its download. Java 25 runs the
/// year-numbered releases; it stands in for 21 on 1.21 until that build works.
pub const MAJOR: u32 = 25;
const DIGEST: &str = "5ca72fb11c3cd518da9f3af168221754a99bcd59256cb4dc188b47e92dc32de97ea9d6cd3098760bfa22c29c336b7df68b6de8ff6ac83d8e607845c27d815f27";

/// The folder holding Java `major`, downloading and unpacking it if needed.
pub fn ensure(say: &mut dyn FnMut(String)) -> Result<PathBuf, String> {
    let major = MAJOR;
    let root = profile::home()?.join(".rusting").join("java");
    let home = root.join(major.to_string());
    // written last, so a half unpacked folder is never mistaken for a whole one
    let done = home.join("rusting-digest");
    if std::fs::read_to_string(&done).is_ok_and(|d| d == DIGEST) {
        return Ok(home);
    }
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    say(format!("Downloading Java {major}"));
    let archive = root.join(format!("java{major}.zip"));
    net::download(&format!("{RELEASE}java{major}-android-arm64.zip"), &archive, DIGEST)?;
    say(format!("Unpacking Java {major}"));
    let _ = std::fs::remove_dir_all(&home);
    phone::fetch("unzip", &archive.to_string_lossy(), &home.to_string_lossy(), &[], None)?;
    let _ = std::fs::remove_file(&archive);
    std::fs::write(done, DIGEST).map_err(|e| e.to_string())?;
    Ok(home)
}

/// Starts Java and returns the line naming its version.
pub fn check(home: &Path) -> Result<String, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = net::quiet(&own)
        .env(java::HOME, home)
        .env("JAVA_HOME", home)
        // beside us lies the C++ library Java is built against
        .env("LD_LIBRARY_PATH", java::library_path(home, own.parent().unwrap_or(Path::new("/"))))
        .arg("-version")
        .output()
        .map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stderr);
    match said.lines().find(|l| l.contains(" version ")) {
        Some(line) if out.status.success() => Ok(line.to_string()),
        _ => Err(format!("Java did not start ({}): {}", out.status, said.trim().chars().take(300).collect::<String>())),
    }
}
