//! Asks for the faster of two graphics cards. The game already draws on a
//! graphics card; laptops often give it the slower one to save power.

use std::path::Path;
use std::process::Command;

/// Windows keeps this choice per program, under the player's own settings.
#[cfg(windows)]
pub fn prefer(_game: &mut Command, java: &Path, wanted: bool) {
    const KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
    let Some(root) = std::env::var_os("SystemRoot") else { return };
    let mut reg = crate::net::quiet(Path::new(&root).join("System32").join("reg.exe"));
    // a note beside our files, so that turning it off only undoes our own change
    let note = crate::profile::home().map(|h| h.join(".rusting").join("gpu-set")).ok();
    let set = note.as_ref().is_some_and(|n| n.is_file());
    if wanted {
        reg.args(["add", KEY, "/v"]).arg(java).args(["/t", "REG_SZ", "/d", "GpuPreference=2;", "/f"]);
    } else if set {
        reg.args(["delete", KEY, "/v"]).arg(java).arg("/f");
    } else {
        return;
    }
    if reg.output().is_ok_and(|o| o.status.success()) {
        if let Some(note) = note {
            let _ = if wanted { std::fs::write(note, "") } else { std::fs::remove_file(note) };
        }
    }
}

/// Linux takes the choice from the environment the game starts in.
#[cfg(target_os = "linux")]
pub fn prefer(game: &mut Command, _java: &Path, wanted: bool) {
    if !wanted {
        return;
    }
    game.env("DRI_PRIME", "1");
    // naming NVIDIA's driver where it is not installed would stop the game
    if Path::new("/proc/driver/nvidia/version").is_file() {
        game.env("__NV_PRIME_RENDER_OFFLOAD", "1").env("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
    }
}

/// macOS switches to the faster card by itself.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn prefer(_game: &mut Command, _java: &Path, _wanted: bool) {}
