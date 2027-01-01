mod auth;
mod game;
mod graphics;
#[cfg(unix)]
mod java;
mod medic;
mod mods;
mod mrpack;
mod net;
mod online;
#[cfg(any(target_os = "android", test))]
mod phone;
mod profile;
#[cfg(target_os = "android")]
mod runtime;
mod settings;
mod ui;
mod update;

use rusting_core::state::Config;
use rusting_core::{hash, replay, thirdparty};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use ui::BUILDS;

const HELP: &str = "Rusting Client

  rusting                                open the launcher window
  rusting play <version>                 sign in and start the game from a terminal
  rusting signout                        forget the saved sign-in
  rusting install <version>              set up a profile in the Minecraft Launcher
  rusting apply <version>                download / remove mods to match your toggles
  rusting list <version>                 show third-party mods and their state
  rusting enable <version> <mod>         turn a third-party mod on
  rusting disable <version> <mod>        turn a third-party mod off
  rusting trust <version> <mod-file>     allow a custom Rust mod
  rusting replay <file.rrp> <map.svg>    draw the paths in a ghost replay
  rusting medic <version>                explain the last crash
  rusting mrpack <version> <jar> <out>   make the Android (Zalith) modpack

Versions: 1.21.1 to 1.21.11, and 26.1 to 26.4.x";

fn instance(mc: &str) -> Result<PathBuf, String> {
    if !profile::valid_version(mc) {
        return Err(format!("unsupported version {mc}"));
    }
    Ok(profile::home()?.join(".rusting").join(mc))
}

/// Puts this version's jar in the profile's mod folder. A released launcher
/// downloads it from the release; offline it uses the copy already there, or one
/// that came with the download. False when there is none.
fn client_jar(mc: &str, into: &Path) -> Result<bool, String> {
    let name = format!("rusting-{mc}.jar");
    let mods = into.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let kept = mods.join(&name);
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(&name)));
    let spare = if update::released() {
        match update::fetch(&name, &kept) {
            Ok(()) => return Ok(true),
            Err(_) if kept.is_file() => return Ok(true),
            Err(e) => println!("note: could not download {name}: {e}"),
        }
        update::store()?.join(&name)
    } else {
        beside.unwrap_or_default()
    };
    if spare.is_file() {
        std::fs::copy(spare, &kept).map_err(|e| e.to_string())?;
    }
    if !kept.is_file() {
        println!("note: no {name}, so this profile gets the mods");
        println!("      without the Rusting menu, HUD and cosmetics.");
    }
    Ok(kept.is_file())
}

fn set(mc: &str, slug: &str, on: bool) -> Result<(), String> {
    let m = thirdparty::ALL
        .iter()
        .find(|m| m.slug == slug && !m.library)
        .ok_or("unknown mod; see 'rusting list'")?;
    let dir = instance(mc)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut cfg = Config::load(&dir);
    cfg.mods.insert(slug.into(), on);
    cfg.save().map_err(|e| e.to_string())?;
    if on {
        m.warning.iter().for_each(|w| println!("\x1b[31mWARNING: {w}\x1b[0m"));
    }
    println!("saved; run 'rusting apply {mc}' to update the files");
    Ok(())
}

fn list(mc: &str) -> Result<(), String> {
    let cfg = Config::load(&instance(mc)?);
    for m in thirdparty::ALL.iter().filter(|m| !m.library) {
        let state = if cfg.mods[m.slug] { "on " } else { "off" };
        println!("{state}  {:<20} {}", m.slug, m.name);
        if !m.warning.is_empty() {
            println!("     \x1b[31m{}\x1b[0m", m.warning.join(" "));
        }
    }
    Ok(())
}

fn trust(mc: &str, file: &str) -> Result<(), String> {
    let src = Path::new(file);
    let ext = std::env::consts::DLL_EXTENSION;
    if src.extension().is_none_or(|e| e != ext) {
        return Err(format!("expected a .{ext} file"));
    }
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    let name = src.file_name().ok_or("no file name")?;
    let dir = instance(mc)?.join("rust-mods");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    println!("A Rust mod can do anything your user account can. Only continue if you");
    println!("built it yourself or trust whoever did. Type 'yes' to allow it:");
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    if answer.trim() != "yes" {
        return Err("not added".into());
    }
    std::fs::write(dir.join(name), &bytes).map_err(|e| e.to_string())?;
    let list = dir.join("trusted.txt");
    let mut text = std::fs::read_to_string(&list).unwrap_or_default();
    text.push_str(&format!("{} {}\n", hash::sha256(&bytes), name.to_string_lossy()));
    std::fs::write(list, text).map_err(|e| e.to_string())
}

fn play(mc: &str) -> Result<(), String> {
    let dir = instance(mc)?;
    let who = if auth::signed_in() {
        auth::resume()?
    } else {
        auth::browser_login(&Default::default(), &mut |url| {
            println!("Sign in using the window that opens. If none does, visit:\n{url}");
            ui::sign_in_window(url, None)
        })?
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    client_jar(mc, &dir)?;
    mods::sync(&dir, mc)?;
    let root = profile::home()?.join(".rusting");
    let ready = game::install(mc, &root, &mut |m| println!("{m}"))?;
    let status = game::start(&ready, mc, &dir, &who)?.wait().map_err(|e| e.to_string())?;
    status.success().then_some(()).ok_or_else(|| "Minecraft stopped with an error; see logs/launcher.log".into())
}

fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["install", mc] => {
            let dir = instance(mc)?;
            client_jar(mc, &dir)?;
            mods::sync(&dir, mc)?;
            profile::add(mc, &dir)?;
            println!("Done. Pick 'Rusting {mc}' in the Minecraft Launcher.");
            Ok(())
        }
        [] => {
            // started by double click: the console window is not wanted
            #[cfg(windows)]
            unsafe {
                #[link(name = "kernel32")]
                extern "system" {
                    fn FreeConsole() -> i32;
                }
                FreeConsole();
            }
            ui::run()
        }
        ["play", mc] => play(mc),
        ["signout"] => {
            auth::sign_out();
            Ok(())
        }
        ["apply", mc] => mods::sync(&instance(mc)?, mc).map(drop),
        ["list", mc] => list(mc),
        ["enable", mc, slug] => set(mc, slug, true),
        ["disable", mc, slug] => set(mc, slug, false),
        ["trust", mc, file] => trust(mc, file),
        ["mrpack", mc, jar, out] => mrpack::build(mc, Path::new(jar), Path::new(out)),
        ["medic", mc] => medic::report(&instance(mc)?),
        ["replay", file, out] => {
            let ticks = replay::load(Path::new(file)).ok_or("not a readable replay")?;
            std::fs::write(out, replay::to_svg(&ticks)).map_err(|e| e.to_string())?;
            println!("{} seconds drawn to {out}", ticks.len() / 20);
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // how the phone app starts Java: a copy of ourselves becomes it
    #[cfg(unix)]
    let outcome = match std::env::var_os(java::HOME) {
        Some(home) => java::run(Path::new(&home), &args).map(|code| std::process::exit(code)),
        None => run(&args),
    };
    #[cfg(not(unix))]
    let outcome = run(&args);
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
