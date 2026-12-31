//! Mods we download from Modrinth on the user's behalf. Nothing is bundled.

pub struct Extern {
    pub slug: &'static str,
    pub name: &'static str,
    pub library: bool,
    pub default_on: bool,
    pub warning: &'static [&'static str],
}

const fn lib(slug: &'static str, name: &'static str) -> Extern {
    Extern { slug, name, library: true, default_on: true, warning: &[] }
}

const fn safe(slug: &'static str, name: &'static str) -> Extern {
    Extern { slug, name, library: false, default_on: true, warning: &[] }
}

const fn risky(slug: &'static str, name: &'static str, warning: &'static [&'static str]) -> Extern {
    Extern { slug, name, library: false, default_on: false, warning }
}

/// Once downloaded for players, now done by our own features; their files are
/// cleared out of the mods folder.
pub const RETIRED: &[&str] = &[
    "ukulib", "ukus-armor-hud", "zoomify", "betterhurtcam", "fabric-language-kotlin", "yacl",
    "modmenu", "appleskin", "crash-assistant", "statuseffecttimer", "shulkerboxtooltip",
];

pub const ALL: &[Extern] = &[
    lib("fabric-api", "Fabric API"),
    safe("sodium", "Sodium"),
    safe("iris", "Iris Shaders"),
    safe("lithium", "Lithium"),
    safe("ferrite-core", "FerriteCore"),
    risky("mouse-tweaks", "Mouse Tweaks", &["Reported not allowed on", "Hypixel and anticheat servers"]),
    risky("no-chat-reports", "No Chat Reports", &["Servers requiring signed chat", "may kick or block you"]),
];
