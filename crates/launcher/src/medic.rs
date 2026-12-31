//! Rusting Medic: reads the latest log and crash report and says, in plain
//! words, what most likely went wrong. Nothing is uploaded.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const TAIL: u64 = 512 * 1024;

/// (any of these in the log, what it means, what to do)
const RULES: &[(&[&str], &str, &str)] = &[
    (&["java.lang.OutOfMemoryError"], "The game ran out of memory.",
     "In the Minecraft Launcher, edit the profile and raise -Xmx (try -Xmx4G)."),
    (&["UnsupportedClassVersionError"], "A file needs a newer Java than the one running.",
     "Use the Java bundled with the Minecraft Launcher: clear any custom Java path."),
    (&["Incompatible mods found", "ModResolutionException", "Some of your mods are incompatible"],
     "Fabric refused to start: a mod is missing something or two mods clash.",
     "Run 'rusting apply <version>', and remove mods you added by hand."),
    (&["MixinApplyError", "Mixin apply failed", "MixinTransformerError", "InvalidInjectionException"],
     "A mod failed to patch the game, usually a version mismatch.",
     "Update or remove the mod named in the lines below."),
    (&["NoSuchMethodError", "NoSuchFieldError", "NoClassDefFoundError"],
     "A mod was built for a different version of the game or another mod.",
     "Run 'rusting apply <version>' to fetch matching builds."),
    (&["EXCEPTION_ACCESS_VIOLATION", "atio6axx", "nvoglv64", "ig9icd64", "GLFW error 65542", "Pixel format not accelerated"],
     "The graphics driver crashed or is missing.",
     "Update your graphics driver, then try with shaders off."),
    (&["Rust core failed to load"], "The Rusting Rust library did not load.",
     "Delete the 'rusting-natives' folder in the instance and start again."),
    (&["No space left on device", "There is not enough space on the disk"], "The disk is full.",
     "Free some space."),
];

pub struct Finding {
    pub problem: &'static str,
    pub advice: &'static str,
    pub evidence: String,
}

pub fn diagnose(log: &str) -> Vec<Finding> {
    RULES
        .iter()
        .filter_map(|(needles, problem, advice)| {
            let line = log.lines().find(|l| needles.iter().any(|n| l.contains(n)))?;
            // strip control characters so a hostile log cannot drive the terminal
            let evidence = line.trim().chars().filter(|c| !c.is_control()).take(160).collect();
            Some(Finding { problem, advice, evidence })
        })
        .collect()
}

fn tail(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn newest(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

pub fn report(instance: &Path) -> Result<(), String> {
    let mut text = tail(&instance.join("logs/latest.log")).unwrap_or_default();
    let crash = newest(&instance.join("crash-reports"));
    if let Some(report) = crash.as_deref().and_then(tail) {
        text.push_str(&report);
    }
    if text.is_empty() {
        return Err("no logs yet; start the game once first".into());
    }
    let findings = diagnose(&text);
    if findings.is_empty() {
        println!("No known cause found. Look at logs/latest.log in {}", instance.display());
    }
    for f in findings {
        println!("* {}\n  Try: {}\n  Seen: {}\n", f.problem, f.advice, f.evidence);
    }
    if let Some(path) = crash {
        println!("Newest crash report: {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::diagnose;

    #[test]
    fn spots_common_crashes() {
        let found = diagnose("x\n[main] java.lang.OutOfMemoryError: Java heap space\u{1b}[2J\n");
        assert_eq!(found.len(), 1);
        assert!(found[0].problem.contains("memory"));
        assert!(!found[0].evidence.contains('\u{1b}'));
        assert!(diagnose("all good").is_empty());
    }
}
