//! Installs Minecraft, Fabric and Mojang's Java runtime, then starts the game.
//! Libraries, assets and Java are shared between versions; saves are not.

use crate::auth::Session;
use crate::net::{self, Item};
use crate::settings::Settings;
use rusting_core::json::Json;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Stdio};

const VERSIONS: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const RUNTIMES: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "osx",
        "windows" => "windows",
        _ => "linux",
    }
}

fn arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "arm64",
        other => other,
    }
}

fn runtime_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        _ => "linux",
    }
}

/// Mojang's allow / disallow rules. Optional features (demo mode, window size,
/// quick play) are never turned on.
fn allowed(entry: &Json) -> bool {
    let Some(rules) = entry.get("rules") else { return true };
    let mut verdict = false;
    for rule in rules.arr() {
        let os_matches = rule.get("os").is_none_or(|o| {
            o.get("name").and_then(Json::str).is_none_or(|n| n == os())
                && o.get("arch").and_then(Json::str).is_none_or(|a| a == arch())
        });
        if os_matches && rule.get("features").is_none() {
            verdict = rule.get("action").and_then(Json::str) == Some("allow");
        }
    }
    verdict
}

/// A path from a server, accepted only if it cannot leave the folder it is for.
fn inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    let plain = path.components().all(|c| matches!(c, Component::Normal(_)));
    if relative.is_empty() || !plain || relative.contains([':', '\\', '"', '\n']) {
        return Err(format!("unsafe path from server: {relative:?}"));
    }
    Ok(root.join(path))
}

fn maven_path(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    let (group, artifact, version) = (parts.first()?, parts.get(1)?, parts.get(2)?);
    let classifier = parts.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!("{}/{artifact}/{version}/{artifact}-{version}{classifier}.jar", group.replace('.', "/")))
}

fn fetch_json(url: &str) -> Result<Json, String> {
    Json::parse(&net::get(url, &[])?).ok_or_else(|| format!("unreadable reply from {url}"))
}

/// Keeps a copy so that a finished install can still start when a server is down.
fn cached(url: &str, file: &Path) -> Result<Json, String> {
    match net::get(url, &[]) {
        Ok(body) => {
            let json = Json::parse(&body).ok_or_else(|| format!("unreadable reply from {url}"))?;
            std::fs::create_dir_all(file.parent().ok_or("bad cache path")?).map_err(|e| e.to_string())?;
            std::fs::write(file, body).map_err(|e| e.to_string())?;
            Ok(json)
        }
        Err(e) => std::fs::read_to_string(file).ok().and_then(|s| Json::parse(&s)).ok_or(e),
    }
}

fn size(j: &Json) -> u64 {
    match j.get("size") {
        Some(Json::Num(n)) => *n as u64,
        _ => 0,
    }
}

fn string<'a>(j: &'a Json, key: &str) -> Result<&'a str, String> {
    j.get(key).and_then(Json::str).ok_or_else(|| format!("missing {key}"))
}

fn item(download: &Json, dest: PathBuf) -> Result<Item, String> {
    Ok(Item {
        url: string(download, "url")?.to_string(),
        sha1: string(download, "sha1")?.to_string(),
        size: size(download),
        dest,
    })
}

pub struct Install {
    version: Json,
    fabric: Json,
    classpath: Vec<PathBuf>,
    assets: PathBuf,
    libraries: PathBuf,
    pub(crate) java: PathBuf,
}

fn version_json(mc: &str, store: &Path) -> Result<Json, String> {
    let file = store.join("versions").join(format!("{mc}.json"));
    if let Some(v) = std::fs::read_to_string(&file).ok().and_then(|s| Json::parse(&s)) {
        return Ok(v);
    }
    let manifest = fetch_json(VERSIONS)?;
    let entry = manifest
        .get("versions")
        .map(Json::arr)
        .unwrap_or_default()
        .iter()
        .find(|v| v.get("id").and_then(Json::str) == Some(mc))
        .ok_or_else(|| format!("Mojang does not list a version {mc}"))?;
    let body = net::get(string(entry, "url")?, &[])?;
    if rusting_core::hash::sha1(body.as_bytes()) != string(entry, "sha1")? {
        return Err("the version file does not match Mojang's checksum".into());
    }
    std::fs::create_dir_all(store.join("versions")).map_err(|e| e.to_string())?;
    std::fs::write(&file, &body).map_err(|e| e.to_string())?;
    Json::parse(&body).ok_or_else(|| "unreadable version file".into())
}

fn fabric_json(mc: &str, store: &Path) -> Result<Json, String> {
    let file = store.join("versions").join(format!("fabric-{mc}.json"));
    let base = format!("https://meta.fabricmc.net/v2/versions/loader/{mc}");
    let loader = fetch_json(&base).ok().and_then(|list| {
        list.arr()
            .iter()
            .filter_map(|e| e.get("loader"))
            .find(|l| l.get("stable").and_then(Json::bool) == Some(true))
            .and_then(|l| l.get("version")?.str().map(str::to_string))
            .filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '+'))
    });
    cached(&format!("{base}/{}/profile/json", loader.unwrap_or_else(|| "unknown".into())), &file)
}

fn libraries(version: &Json, fabric: &Json, root: &Path) -> Result<Vec<Item>, String> {
    // keyed by group and name so Fabric's choice replaces the game's
    let mut found: BTreeMap<String, Item> = BTreeMap::new();
    let key = |name: &str| {
        let p: Vec<&str> = name.split(':').collect();
        format!("{}:{}:{}", p.first().unwrap_or(&""), p.get(1).unwrap_or(&""), p.get(3).unwrap_or(&""))
    };
    for lib in version.get("libraries").map(Json::arr).unwrap_or_default() {
        let Some(artifact) = lib.get("downloads").and_then(|d| d.get("artifact")) else { continue };
        if allowed(lib) {
            let dest = inside(root, string(artifact, "path")?)?;
            found.insert(key(string(lib, "name")?), item(artifact, dest)?);
        }
    }
    for lib in fabric.get("libraries").map(Json::arr).unwrap_or_default() {
        let name = string(lib, "name")?;
        let path = maven_path(name).ok_or("bad library name from Fabric")?;
        let base = lib.get("url").and_then(Json::str).unwrap_or("https://maven.fabricmc.net/");
        let url = format!("{}/{path}", base.trim_end_matches('/'));
        let sha1 = match lib.get("sha1").and_then(Json::str) {
            Some(s) => s.to_string(),
            None => published_sha1(&url, &inside(root, &format!("{path}.sha1"))?)?,
        };
        found.insert(key(name), Item { dest: inside(root, &path)?, size: size(lib), url, sha1 });
    }
    Ok(found.into_values().collect())
}

/// Maven publishes a digest beside each jar. It is kept, so that later starts
/// need no request for it.
fn published_sha1(url: &str, keep: &Path) -> Result<String, String> {
    let valid = |s: &str| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
    if let Ok(saved) = std::fs::read_to_string(keep) {
        if valid(&saved) {
            return Ok(saved);
        }
    }
    let sha1 = net::get(&format!("{url}.sha1"), &[])?.trim().to_ascii_lowercase();
    if !valid(&sha1) {
        return Err(format!("bad checksum published for {url}"));
    }
    std::fs::create_dir_all(keep.parent().ok_or("bad library path")?).map_err(|e| e.to_string())?;
    std::fs::write(keep, &sha1).map_err(|e| e.to_string())?;
    Ok(sha1)
}

fn java_runtime(component: &str, store: &Path, progress: &mut dyn FnMut(String)) -> Result<PathBuf, String> {
    let root = inside(&store.join("java"), component)?;
    let binary = root.join(if cfg!(windows) {
        "bin/javaw.exe"
    } else if cfg!(target_os = "macos") {
        "jre.bundle/Contents/Home/bin/java"
    } else {
        "bin/java"
    });
    let done = root.join(".complete");
    if done.is_file() && binary.is_file() {
        return Ok(binary);
    }
    let all = fetch_json(RUNTIMES)?;
    let manifest = all
        .get(runtime_platform())
        .and_then(|p| p.get(component)?.arr().first()?.get("manifest")?.get("url")?.str())
        .ok_or_else(|| format!("Mojang has no {component} for {}", runtime_platform()))?;
    let listing = fetch_json(manifest)?;
    let Some(Json::Obj(files)) = listing.get("files") else { return Err("bad Java manifest".into()) };

    let mut items = Vec::new();
    let mut executables = Vec::new();
    let mut links = Vec::new();
    for (name, entry) in files {
        let path = inside(&root, name)?;
        match entry.get("type").and_then(Json::str) {
            Some("directory") => std::fs::create_dir_all(&path).map_err(|e| e.to_string())?,
            Some("file") => {
                let raw = entry.get("downloads").and_then(|d| d.get("raw")).ok_or("bad Java manifest")?;
                if entry.get("executable").and_then(Json::bool) == Some(true) {
                    executables.push(path.clone());
                }
                items.push(item(raw, path)?);
            }
            Some("link") => links.push((name.clone(), path, string(entry, "target")?.to_string())),
            _ => {}
        }
    }
    net::fetch_all(&items, false, |n, of| progress(format!("Downloading Java {n}/{of}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in executables {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        for (name, path, target) in links {
            if !stays_inside(&name, &target) {
                return Err(format!("unsafe link in Java runtime: {name}"));
            }
            let _ = std::fs::remove_file(&path);
            std::os::unix::fs::symlink(target, path).map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(unix))]
    let _ = (executables, links);
    std::fs::write(done, "").map_err(|e| e.to_string())?;
    Ok(binary)
}

/// Whether a relative link placed at `name` still points within the runtime.
#[cfg_attr(not(unix), allow(dead_code))]
fn stays_inside(name: &str, target: &str) -> bool {
    let mut depth = name.split('/').count() as i32 - 1;
    !target.starts_with('/')
        && target.split('/').all(|part| {
            depth += match part {
                ".." => -1,
                "." | "" => 0,
                _ => 1,
            };
            depth >= 0
        })
}

pub fn install(mc: &str, root: &Path, progress: &mut dyn FnMut(String)) -> Result<Install, String> {
    let store = root.join("store");
    net::limit_downloads(Settings::load().downloads);
    progress("Reading version details".into());
    let version = version_json(mc, &store)?;
    let fabric = fabric_json(mc, &store)?;

    let libraries_dir = store.join("libraries");
    let mut jars = libraries(&version, &fabric, &libraries_dir)?;
    let client = version.get("downloads").and_then(|d| d.get("client")).ok_or("no client download")?;
    jars.push(item(client, store.join("versions").join(format!("{mc}.jar")))?);
    // code we are about to run is re-checked on every start
    net::fetch_all(&jars, true, |n, of| progress(format!("Downloading game files {n}/{of}")))?;

    let assets = store.join("assets");
    let index = version.get("assetIndex").ok_or("no asset index")?;
    let index_file = inside(&assets.join("indexes"), &format!("{}.json", string(index, "id")?))?;
    net::fetch_all(&[item(index, index_file.clone())?], true, |_, _| {})?;
    let listing = std::fs::read_to_string(&index_file).ok().and_then(|s| Json::parse(&s));
    let Some(Json::Obj(objects)) = listing.as_ref().and_then(|j| j.get("objects")) else {
        return Err("unreadable asset index".into());
    };
    let mut items = Vec::new();
    for object in objects.values() {
        let hash = string(object, "hash")?;
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("bad asset hash".into());
        }
        items.push(Item {
            url: format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2]),
            dest: assets.join("objects").join(&hash[..2]).join(hash),
            sha1: hash.to_string(),
            size: size(object),
        });
    }
    net::fetch_all(&items, false, |n, of| progress(format!("Downloading assets {n}/{of}")))?;

    let component = version.get("javaVersion").and_then(|j| j.get("component")?.str()).ok_or("no Java version")?;
    let chosen = Settings::load();
    // the player's own Java is used only while it is still the release this version needs
    let major = match version.get("javaVersion").and_then(|j| j.get("majorVersion")) {
        Some(Json::Num(n)) => *n as u32,
        _ => 0,
    };
    let own = chosen.java.get(&major).map(PathBuf::from).filter(|p| crate::settings::java_release(p) == Some(major));
    // a phone runs our own build of Java; Mojang has none for it
    #[cfg(target_os = "android")]
    let java = {
        let _ = (component, own);
        crate::runtime::ensure(progress)?.join("bin").join("java")
    };
    #[cfg(not(target_os = "android"))]
    let java = match own {
        Some(java) => java,
        None => java_runtime(component, &store, progress)?,
    };
    Ok(Install {
        classpath: jars.into_iter().map(|i| i.dest).collect(),
        version,
        fabric,
        assets,
        libraries: libraries_dir,
        java,
    })
}

fn arguments(list: Option<&Json>, out: &mut Vec<String>) {
    for entry in list.map(Json::arr).unwrap_or_default() {
        if let Some(s) = entry.str() {
            out.push(s.to_string());
        } else if allowed(entry) {
            match entry.get("value") {
                Some(Json::Str(s)) => out.push(s.clone()),
                Some(many) => out.extend(many.arr().iter().filter_map(|v| v.str().map(str::to_string))),
                None => {}
            }
        }
    }
}

fn fill(template: &str, values: &[(&str, String)]) -> String {
    values.iter().fold(template.to_string(), |s, (k, v)| s.replace(&format!("${{{k}}}"), v))
}

/// How much the game may use: half of what the computer has, so there is always
/// room for everything else, and never more than it benefits from.
fn heap_limit(installed_mb: Option<u64>) -> u64 {
    installed_mb.map_or(3072, |total| (total / 2).clamp(1536, 4096))
}

#[cfg(windows)]
pub fn installed_memory() -> Option<u64> {
    #[repr(C)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total: u64,
        rest: [u64; 6],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }
    let mut status = MemoryStatus { length: std::mem::size_of::<MemoryStatus>() as u32, load: 0, total: 0, rest: [0; 6] };
    // the structure is ours, sized as Windows documents it
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.total >> 20)
}

#[cfg(target_os = "macos")]
pub fn installed_memory() -> Option<u64> {
    let out = net::quiet("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse::<u64>().ok().map(|bytes| bytes >> 20)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn installed_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb >> 10)
}

fn command_line(install: &Install, mc: &str, game: &Path, who: &Session) -> Result<Vec<String>, String> {
    let separator = if cfg!(windows) { ";" } else { ":" };
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let classpath: Vec<String> = install.classpath.iter().map(|p| text(p)).collect();
    let natives = game.join("natives");
    std::fs::create_dir_all(&natives).map_err(|e| e.to_string())?;
    let values = [
        ("auth_player_name", who.name.clone()),
        ("auth_uuid", who.uuid.clone()),
        ("auth_access_token", who.access_token.clone()),
        ("auth_xuid", "0".into()),
        ("clientid", "0".into()),
        ("user_type", "msa".into()),
        ("version_name", mc.into()),
        ("version_type", "release".into()),
        ("game_directory", text(game)),
        ("assets_root", text(&install.assets)),
        ("assets_index_name", install.version.get("assetIndex").and_then(|i| i.get("id")?.str()).unwrap_or("").into()),
        ("natives_directory", text(&natives)),
        ("library_directory", text(&install.libraries)),
        ("classpath_separator", separator.into()),
        ("classpath", classpath.join(separator)),
        ("launcher_name", "rusting".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
    ];
    let chosen = Settings::load();
    let memory = if chosen.memory == 0 { heap_limit(installed_memory()) } else { chosen.memory };
    let mut args = vec![format!("-Xmx{memory}M")];
    let of = |j: &Json, part: &str, out: &mut Vec<String>| arguments(j.get("arguments").and_then(|a| a.get(part)), out);
    of(&install.version, "jvm", &mut args);
    of(&install.fabric, "jvm", &mut args);
    if chosen.threads {
        args.extend(thread_arguments(std::thread::available_parallelism().map_or(4, |n| n.get())));
    }
    // the player's own come last, so they win over ours
    args.extend(chosen.args.split_whitespace().map(str::to_string));
    args.push(string(&install.fabric, "mainClass")?.to_string());
    of(&install.version, "game", &mut args);
    of(&install.fabric, "game", &mut args);
    Ok(args.iter().map(|a| fill(a, &values)).collect())
}

pub fn start(install: &Install, mc: &str, game: &Path, who: &Session) -> Result<Child, String> {
    std::fs::create_dir_all(game.join("logs")).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(game.join("logs/launcher.log")).map_err(|e| e.to_string())?;
    let errors = log.try_clone().map_err(|e| e.to_string())?;
    let mut java = net::quiet(&install.java);
    crate::graphics::prefer(&mut java, &install.java, Settings::load().gpu);
    java.args(command_line(install, mc, game, who)?)
        .current_dir(game)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .spawn()
        .map_err(|e| format!("could not start Java: {e}"))
}

/// The one LWJGL release the phone app carries libraries for.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const PHONE_LWJGL: &str = "3.3.3";

/// Writes down how to start the game for the screen's process to do: its folder,
/// then Java's arguments, each ended by a zero byte. It holds the sign-in, so the
/// file is the app's alone and the reader removes it.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn hand_over(install: &Install, mc: &str, game: &Path, who: &Session, plan: &Path) -> Result<(), String> {
    let wanted = format!("lwjgl-{PHONE_LWJGL}.jar");
    if !install.classpath.iter().any(|jar| jar.file_name().is_some_and(|n| n == wanted.as_str())) {
        return Err(format!("Minecraft {mc} is not on phones yet. Choose 1.21.1."));
    }
    // the app's native libraries sit beside the launcher
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let libraries = program.parent().ok_or("no app folder")?.display().to_string();
    let home = crate::profile::home()?;
    let mut args = command_line(install, mc, game, who)?;
    let main = args.iter().position(|a| a == string(&install.fabric, "mainClass").unwrap_or("")).ok_or("no main class")?;
    // after the game's own Java arguments, so these win
    // a phone has no /tmp; the app's cache stands in for it
    let (home, temporary) = (home.display().to_string(), std::env::temp_dir().display().to_string());
    args.splice(main..main, phone_arguments(&libraries, &home, &temporary, installed_memory()));
    std::fs::create_dir_all(game.join("logs")).map_err(|e| e.to_string())?;
    gentle_start(game)?;
    let mut text = format!("{}\0", game.display());
    for a in args {
        text.push_str(&a);
        text.push('\0');
    }
    std::fs::write(plan, text).map_err(|e| e.to_string())
}

/// Video settings a phone copes with, written only before the game has any of
/// its own, so a player's choices are never touched.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn gentle_start(game: &Path) -> Result<(), String> {
    let options = game.join("options.txt");
    if options.exists() {
        return Ok(());
    }
    // the first line says which release wrote the rest: 1.21.1
    let text = "version:3955\nrenderDistance:8\nsimulationDistance:5\ngraphicsMode:0\n\
                entityShadows:false\nbiomeBlendRadius:0\nrenderClouds:\"fast\"\n";
    std::fs::write(options, text).map_err(|e| e.to_string())
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn phone_arguments(libraries: &str, home: &str, temporary: &str, installed: Option<u64>) -> Vec<String> {
    // a phone shares its memory with Android and the graphics
    let memory = installed.map_or(1536, |total| (total / 3).clamp(1024, 2048));
    vec![
        format!("-Xmx{memory}M"),
        "-Djava.awt.headless=true".into(),
        format!("-Duser.home={home}"),
        format!("-Djava.io.tmpdir={temporary}"),
        "--enable-native-access=ALL-UNNAMED".into(),
        "--sun-misc-unsafe-memory-access=allow".into(),
        format!("-Dorg.lwjgl.librarypath={libraries}"),
        format!("-Dorg.lwjgl.glfw.libname={libraries}/librusting_phone.so"),
        format!("-Dorg.lwjgl.opengl.libname={libraries}/libmobileglues.so"),
        "-Dorg.lwjgl.system.allocator=system".into(),
        // smaller objects, so less memory and less time collecting it
        "-XX:+IgnoreUnrecognizedVMOptions".into(),
        "-XX:+UseCompactObjectHeaders".into(),
        // short, even pauses matter more than the total on a phone
        "-XX:+UseG1GC".into(),
        "-XX:MaxGCPauseMillis=30".into(),
        "-XX:+ParallelRefProcEnabled".into(),
        format!("-Djna.boot.library.path={libraries}"),
    ]
}

/// The game starts with one background worker fewer than there are cores, and
/// Java holds back too. This lets both use them all.
fn thread_arguments(cores: usize) -> [String; 2] {
    [format!("-Dmax.bg.threads={}", cores.clamp(1, 255)), "-XX:+ParallelRefProcEnabled".into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_paths_cannot_escape() {
        assert!(inside(Path::new("r"), "a/b.jar").is_ok());
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:x", "a\\b", ""] {
            assert!(inside(Path::new("r"), bad).is_err(), "{bad}");
        }
        assert!(stays_inside("lib/a/link", "../b/file"));
        assert!(!stays_inside("lib/link", "../../file"));
        assert!(!stays_inside("link", "/usr/bin/sh"));
    }

    #[test]
    fn game_memory_leaves_room_for_the_computer() {
        assert_eq!(heap_limit(Some(16_000)), 4096);
        assert_eq!(heap_limit(Some(6_000)), 3000);
        assert_eq!(heap_limit(Some(2_000)), 1536);
        assert_eq!(heap_limit(None), 3072);
    }

    #[test]
    fn rules_and_names() {
        let rule = |os: &str| Json::parse(&format!(r#"{{"rules":[{{"action":"allow","os":{{"name":"{os}"}}}}]}}"#)).unwrap();
        assert!(allowed(&rule(super::os())));
        assert!(!allowed(&rule("amiga")));
        let demo = r#"{"rules":[{"action":"allow","features":{"is_demo_user":true}}]}"#;
        assert!(!allowed(&Json::parse(demo).unwrap()));
        assert_eq!(maven_path("a.b:c:1.0").unwrap(), "a/b/c/1.0/c-1.0.jar");
        assert_eq!(fill("--x=${auth_uuid}", &[("auth_uuid", "7".into())]), "--x=7");
    }
}
