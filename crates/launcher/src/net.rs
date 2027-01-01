//! HTTPS through the system `curl`, limited to the hosts we actually need.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const HOSTS: [&str; 14] = [
    // release downloads, for updates
    "github.com",
    "api.modrinth.com",
    "cdn.modrinth.com",
    "meta.fabricmc.net",
    "maven.fabricmc.net",
    "piston-meta.mojang.com",
    "piston-data.mojang.com",
    "libraries.minecraft.net",
    "resources.download.minecraft.net",
    "login.microsoftonline.com",
    "user.auth.xboxlive.com",
    "xsts.auth.xboxlive.com",
    "api.minecraftservices.com",
    "cryotap.github.io",
];
static DOWNLOADS: AtomicUsize = AtomicUsize::new(24);

/// How many files may be fetched at the same time.
pub fn limit_downloads(n: u64) {
    DOWNLOADS.store(n.clamp(1, 50) as usize, Ordering::Relaxed);
}

const AGENT: &str = concat!("rusting-client/", env!("CARGO_PKG_VERSION"));

pub fn allowed(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, _)| HOSTS.contains(&host))
}

/// A child process that never flashes a console window on Windows.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn curl(url: &str) -> Result<Command, String> {
    if !allowed(url) {
        return Err(format!("refusing to fetch {url}"));
    }
    let mut c = quiet("curl");
    c.args(["--fail", "--silent", "--show-error", "--location", "--globoff"])
        .args(["--proto", "=https", "--proto-redir", "=https", "--tlsv1.2"])
        .args(["--connect-timeout", "10", "--max-time", "300", "--max-filesize", "209715200", "--user-agent", AGENT]);
    Ok(c)
}

fn run(mut c: Command) -> Result<Vec<u8>, String> {
    let out = c.output().map_err(|e| format!("could not run curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

pub fn get(url: &str, query: &[(&str, &str)]) -> Result<String, String> {
    #[cfg(target_os = "android")]
    if allowed(url) {
        let mut full = url.to_string();
        for (i, (k, v)) in query.iter().enumerate() {
            let join = if i == 0 && !url.contains('?') { '?' } else { '&' };
            full.push_str(&format!("{join}{}={}", escape(k), escape(v)));
        }
        let data = patiently(|| crate::phone::fetch("get", &full, "", &[], None))?;
        return String::from_utf8(data).map_err(|_| "response was not UTF-8".into());
    }
    let mut c = curl(url)?;
    if !query.is_empty() {
        c.arg("--get");
        for (k, v) in query {
            c.args(["--data-urlencode", &format!("{k}={v}")]);
        }
    }
    c.args(["--", url]);
    String::from_utf8(run(c)?).map_err(|_| "response was not UTF-8".into())
}

#[cfg(not(target_os = "android"))]
fn fetch_file(url: &str, part: &Path) -> Result<(), String> {
    let mut c = curl(url)?;
    // a dropped or stalled transfer is tried again instead of being waited out
    c.args(["--retry", "2", "--speed-limit", "1000", "--speed-time", "30"]);
    c.arg("--output").arg(part).args(["--", url]);
    run(c).map(drop)
}

#[cfg(target_os = "android")]
fn fetch_file(url: &str, part: &Path) -> Result<(), String> {
    if !allowed(url) {
        return Err(format!("refusing to fetch {url}"));
    }
    patiently(|| crate::phone::fetch("file", url, &part.to_string_lossy(), &[], None)).map(drop)
}

/// A value made safe to put in an address.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[cfg(any(target_os = "android", test))]
fn escape(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Downloads next to `dest` and only moves it into place if the hash matches.
pub fn download(url: &str, dest: &Path, sha512: &str) -> Result<(), String> {
    let part = dest.with_extension("part");
    fetch_file(url, &part)?;
    let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
    if !rusting_core::hash::sha512(&bytes).eq_ignore_ascii_case(sha512) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("checksum mismatch for {url}"));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Sends a request whose headers and body may hold secrets. They go to curl on
/// stdin, so they never show up in the process list. Error replies are returned
/// as well, because the sign-in services explain themselves in the body.
pub fn send(url: &str, headers: &[String], body: Option<&str>) -> Result<String, String> {
    if !allowed(url) {
        return Err(format!("refusing to contact {url}"));
    }
    #[cfg(target_os = "android")]
    {
        let data = crate::phone::fetch("send", url, "", headers, body)?;
        return String::from_utf8(data).map_err(|_| "response was not UTF-8".into());
    }
    #[cfg_attr(target_os = "android", allow(unreachable_code))]
    let quoted = |v: &str| v.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], "");
    let mut config = String::new();
    for h in headers {
        config.push_str(&format!("header = \"{}\"\n", quoted(h)));
    }
    if let Some(body) = body {
        config.push_str(&format!("data-raw = \"{}\"\n", quoted(body)));
    }
    let mut child = quiet("curl")
        .args(["--silent", "--show-error", "--proto", "=https", "--tlsv1.2", "--connect-timeout", "10", "--max-time", "60"])
        .args(["--user-agent", AGENT, "--config", "-", "--", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run curl: {e}"))?;
    let mut input = child.stdin.take().ok_or("no pipe to curl")?;
    input.write_all(config.as_bytes()).map_err(|e| e.to_string())?;
    drop(input);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    String::from_utf8(out.stdout).map_err(|_| "response was not UTF-8".into())
}

/// Runs `work` over every input on all cores, keeping the order.
pub fn parallel<T: Sync, R: Send>(inputs: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let share = inputs.len().div_ceil(threads).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        let running: Vec<_> = inputs
            .chunks(share)
            .map(|part| scope.spawn(move || part.iter().map(work).collect::<Vec<R>>()))
            .collect();
        running
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

pub struct Item {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: String,
    pub size: u64,
}

fn verified(path: &Path, sha1: &str) -> bool {
    std::fs::read(path).is_ok_and(|b| sha1.is_empty() || rusting_core::hash::sha1(&b) == sha1)
}

/// Fetches whatever is missing, many files at once. With `rehash` the files
/// already on disk are checked by digest; without it a matching size is enough.
pub fn fetch_all(items: &[Item], rehash: bool, mut progress: impl FnMut(usize, usize)) -> Result<(), String> {
    // hashing the installed game is most of the start-up work, so share it out
    let good = parallel(items, |i| {
        let present = std::fs::metadata(&i.dest).is_ok_and(|m| i.size == 0 || m.len() == i.size);
        present && (!rehash || verified(&i.dest, &i.sha1))
    });
    let mut queued = std::collections::BTreeSet::new();
    let missing: Vec<&Item> = items
        .iter()
        .zip(good)
        .filter(|(i, good)| !good && queued.insert(&i.dest))
        .map(|(i, _)| i)
        .collect();
    for (round, batch) in missing.chunks(64).enumerate() {
        progress(round * 64, missing.len());
        for item in batch {
            if !allowed(&item.url) || item.url.contains(['"', '\\', '\n']) {
                return Err(format!("refusing to fetch {}", item.url));
            }
            if let Some(dir) = item.dest.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
        }
        fetch_batch(batch)?;
        for item in batch {
            let part = part_of(&item.dest);
            if !verified(&part, &item.sha1) {
                let _ = std::fs::remove_file(&part);
                return Err(format!("checksum mismatch for {}", item.url));
            }
            std::fs::rename(&part, &item.dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Fetches each of these to its `.part` file.
#[cfg(not(target_os = "android"))]
fn fetch_batch(batch: &[&Item]) -> Result<(), String> {
    let mut config = String::new();
    for item in batch {
        // curl reads backslashes as escapes inside quotes
        let part = part_of(&item.dest).to_string_lossy().replace('\\', "/");
        config.push_str(&format!("url = \"{}\"\noutput = \"{part}\"\n", item.url));
    }
    let mut child = quiet("curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--globoff", "--parallel"])
        .args(["--parallel-max", &DOWNLOADS.load(Ordering::Relaxed).to_string()])
        .args(["--proto", "=https", "--proto-redir", "=https", "--tlsv1.2", "--retry", "2"])
        // a stalled transfer must not hang the launcher for ever
        .args(["--connect-timeout", "10", "--speed-limit", "1000", "--speed-time", "30"])
        .args(["--user-agent", AGENT, "--config", "-"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run curl: {e}"))?;
    let mut input = child.stdin.take().ok_or("no pipe to curl")?;
    input.write_all(config.as_bytes()).map_err(|e| e.to_string())?;
    drop(input);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

/// A phone loses its network for moments at a time, when it changes from
/// Wi-Fi to mobile data for one, so a failed fetch waits and tries again.
#[cfg(any(target_os = "android", test))]
fn retrying<T>(
    mut attempt: impl FnMut() -> Result<T, String>,
    mut wait: impl FnMut(u64),
) -> Result<T, String> {
    let mut outcome = attempt();
    for seconds in [1, 2, 4, 8, 15, 30] {
        if outcome.is_ok() {
            break;
        }
        wait(seconds);
        outcome = attempt();
    }
    outcome.map_err(|why| format!("The download stopped. Check your connection and press Play to carry on. ({why})"))
}

#[cfg(target_os = "android")]
fn patiently<T>(attempt: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    retrying(attempt, |s| std::thread::sleep(std::time::Duration::from_secs(s)))
}

/// The app does the fetching, a few at a time.
#[cfg(target_os = "android")]
fn fetch_batch(batch: &[&Item]) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    // the app answers two dozen at once, and the launcher's page needs a share
    let workers = DOWNLOADS.load(Ordering::Relaxed).min(16).min(batch.len());
    let one = |item: &Item| {
        let part = part_of(&item.dest);
        patiently(|| crate::phone::fetch("file", &item.url, &part.to_string_lossy(), &[], None)).map(drop)
    };
    std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(item) = batch.get(next.fetch_add(1, Ordering::Relaxed)) {
                        one(item)?;
                    }
                    Ok::<(), String>(())
                })
            })
            .collect();
        running.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a download stopped".into())))
    })
}

fn part_of(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_failed_fetch_is_tried_again() {
        let (mut tries, mut waited) = (0, Vec::new());
        let got = super::retrying(
            || {
                tries += 1;
                if tries < 3 { Err("no address".to_string()) } else { Ok(tries) }
            },
            |s| waited.push(s),
        );
        assert_eq!((got, waited), (Ok(3), vec![1, 2]));
        assert!(super::retrying(|| Err::<(), _>("gone".to_string()), |_| {}).unwrap_err().contains("gone"));
    }

    use super::{allowed, parallel};

    #[test]
    fn parallel_keeps_order() {
        let input: Vec<u32> = (0..100).collect();
        assert_eq!(parallel(&input, |n| n * 2), (0..100).map(|n| n * 2).collect::<Vec<_>>());
        assert!(parallel(&[] as &[u32], |n| *n).is_empty());
    }

    #[test]
    fn only_known_hosts() {
        assert!(allowed("https://cdn.modrinth.com/data/x.jar"));
        for bad in ["http://cdn.modrinth.com/x", "https://cdn.modrinth.com.evil.io/x",
                    "https://evil.io@cdn.modrinth.com/x", "file:///etc/passwd"] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
