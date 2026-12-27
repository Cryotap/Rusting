//! HTTPS through the system `curl`, limited to the hosts we actually need.

use std::path::Path;
use std::process::Command;

const HOSTS: [&str; 3] = ["api.modrinth.com", "cdn.modrinth.com", "meta.fabricmc.net"];
const AGENT: &str = concat!("rusting-client/", env!("CARGO_PKG_VERSION"));

pub fn allowed(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, _)| HOSTS.contains(&host))
}

fn curl(url: &str) -> Result<Command, String> {
    if !allowed(url) {
        return Err(format!("refusing to fetch {url}"));
    }
    let mut c = Command::new("curl");
    c.args(["--fail", "--silent", "--show-error", "--location", "--globoff"])
        .args(["--proto", "=https", "--proto-redir", "=https", "--tlsv1.2"])
        .args(["--max-time", "300", "--max-filesize", "209715200", "--user-agent", AGENT]);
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

/// Downloads next to `dest` and only moves it into place if the hash matches.
pub fn download(url: &str, dest: &Path, sha512: &str) -> Result<(), String> {
    let part = dest.with_extension("part");
    let mut c = curl(url)?;
    c.arg("--output").arg(&part).args(["--", url]);
    run(c)?;
    let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
    if !rusting_core::hash::sha512(&bytes).eq_ignore_ascii_case(sha512) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("checksum mismatch for {url}"));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn only_known_hosts() {
        assert!(allowed("https://cdn.modrinth.com/data/x.jar"));
        for bad in ["http://cdn.modrinth.com/x", "https://cdn.modrinth.com.evil.io/x",
                    "https://evil.io@cdn.modrinth.com/x", "file:///etc/passwd"] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
