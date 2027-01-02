//! Notices streaming software, so details that help a stream sniper can be
//! covered up. A quiet thread looks over the running programs every few seconds.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::Duration;

static WANTED: AtomicBool = AtomicBool::new(false);
static SEEN: AtomicBool = AtomicBool::new(false);
static LOOKING: Once = Once::new();

/// Whether to cover things up: `wanted` is the player's switch.
pub fn hiding(wanted: bool) -> bool {
    WANTED.store(wanted, Ordering::Relaxed);
    if wanted {
        LOOKING.call_once(|| {
            std::thread::spawn(|| loop {
                if WANTED.load(Ordering::Relaxed) {
                    SEEN.store(running().iter().any(|n| broadcasts(n)), Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_secs(5));
            });
        });
    }
    wanted && SEEN.load(Ordering::Relaxed)
}

fn broadcasts(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).trim().to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    // Linux cuts names off at fifteen letters
    ["obs", "obs64", "obs32", "obs-studio", "streamlabs obs", "streamlabs desk", "streamlabs desktop", "xsplit.core",
        "twitchstudio", "prismlivestudio"]
        .contains(&name)
}

#[cfg(target_os = "linux")]
fn running() -> Vec<String> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path().join("comm")).ok())
        .collect()
}

#[cfg(target_os = "macos")]
fn running() -> Vec<String> {
    std::process::Command::new("/bin/ps")
        .args(["-axo", "comm="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect())
        .unwrap_or_default()
}

#[cfg(windows)]
fn running() -> Vec<String> {
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        id: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        file: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> isize;
        fn Process32FirstW(snapshot: isize, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: isize, entry: *mut Entry) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }
    let mut names = Vec::new();
    // SAFETY: the entry is the layout Windows documents, with its size filled in
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(2, 0);
        if snapshot == -1 {
            return names;
        }
        let mut entry: Entry = std::mem::zeroed();
        entry.size = std::mem::size_of::<Entry>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let length = entry.file.iter().position(|&c| c == 0).unwrap_or(entry.file.len());
            names.push(String::from_utf16_lossy(&entry.file[..length]));
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    names
}

// Android hides other apps, but the phone app marks when the screen is recorded.
#[cfg(target_os = "android")]
fn running() -> Vec<String> {
    let recorded = std::env::temp_dir().join("recording").exists();
    recorded.then(|| "obs".to_string()).into_iter().collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "android", windows)))]
fn running() -> Vec<String> {
    Vec::new()
}

/// A channel name as Twitch allows them, in lower case.
pub fn channel(name: &str) -> Option<String> {
    let name = name.trim().trim_start_matches('#').to_ascii_lowercase();
    ((3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_broadcasters_by_name() {
        assert!(broadcasts("obs\n") && broadcasts("obs64.exe") && broadcasts("/Applications/OBS.app/Contents/MacOS/OBS"));
        assert!(!broadcasts("javaw.exe") && !broadcasts("jobs"));
    }

    #[test]
    fn channel_names_are_checked() {
        assert_eq!(channel(" #Some_One ").as_deref(), Some("some_one"));
        assert_eq!(channel("a b"), None);
        assert_eq!(channel("x\r\nJOIN"), None);
    }
}
