//! Builds a Modrinth modpack for Android launchers such as Zalith, which import
//! `.mrpack` files. Other people's mods are listed by their Modrinth address and
//! downloaded by the launcher; only our own jar is packed inside.

use crate::mods;
use rusting_core::json::Json;
use std::collections::BTreeMap;
use std::path::Path;

/// These need desktop OpenGL, and Sodium refuses to run on Pojav-based launchers.
const DESKTOP_ONLY: [&str; 2] = ["sodium", "iris"];

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1)))
    })
}

/// A zip with stored (uncompressed) entries, which every reader understands.
pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        // version, flags, method, time, date (1980-01-01), crc, two sizes, name and extra length
        let mut common = Vec::new();
        for half in [20u16, 0, 0, 0, 0x21] {
            common.extend_from_slice(&half.to_le_bytes());
        }
        for word in [crc32(data), data.len() as u32, data.len() as u32] {
            common.extend_from_slice(&word.to_le_bytes());
        }
        for half in [name.len() as u16, 0] {
            common.extend_from_slice(&half.to_le_bytes());
        }
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        directory.extend_from_slice(b"PK\x01\x02");
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&common);
        // comment length, disk, internal and external attributes
        directory.extend_from_slice(&[0; 10]);
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name.as_bytes());
    }
    let start = out.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&directory);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn text(s: &str) -> Json {
    Json::Str(s.to_string())
}

fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn build(mc: &str, jar: &Path, out: &Path) -> Result<(), String> {
    // must match the loader the jar was built against
    let loader = match mc {
        "1.21.1" => "0.16.14",
        v if !crate::ui::BUILDS.contains(&v) => return Err(format!("there is no Rusting build for {v}")),
        v if v.starts_with("1.") => "0.18.4",
        _ => "0.20.1",
    };
    let client = std::fs::read(jar).map_err(|e| format!("{}: {e}", jar.display()))?;

    let wanted: Vec<&str> = rusting_core::thirdparty::ALL
        .iter()
        .filter(|m| m.default_on && !DESKTOP_ONLY.contains(&m.slug))
        .map(|m| m.slug)
        .collect();
    let files = mods::plan(mc, &wanted)?
        .into_iter()
        .map(|r| {
            object([
                ("path", text(&format!("mods/{}", r.file))),
                ("hashes", object([("sha1", text(&r.sha1)), ("sha512", text(&r.sha512))])),
                ("env", object([("client", text("required")), ("server", text("unsupported"))])),
                ("downloads", Json::Arr(vec![text(&r.url)])),
                ("fileSize", Json::Num(r.size)),
            ])
        })
        .collect();
    let index = object([
        ("formatVersion", Json::Num(1.0)),
        ("game", text("minecraft")),
        ("versionId", text(env!("CARGO_PKG_VERSION"))),
        ("name", text(&format!("Rusting Client {mc} (Android)"))),
        ("files", Json::Arr(files)),
        ("dependencies", object([("minecraft", text(mc)), ("fabric-loader", text(loader))])),
    ])
    .dump();
    let off: BTreeMap<String, Json> = DESKTOP_ONLY.iter().map(|s| (s.to_string(), Json::Bool(false))).collect();
    let settings = object([("mods", Json::Obj(off))]).dump();
    let jar_path = format!("overrides/mods/rusting-{mc}.jar");
    let pack = zip(&[
        ("modrinth.index.json", index.as_bytes()),
        ("overrides/rusting.json", settings.as_bytes()),
        (&jar_path, &client),
    ]);
    std::fs::write(out, pack).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_and_layout() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let z = zip(&[("a.txt", b"hello")]);
        assert!(z.starts_with(b"PK\x03\x04"));
        assert_eq!(z.len(), 30 + 5 + 5 + 46 + 5 + 22);
    }
}
