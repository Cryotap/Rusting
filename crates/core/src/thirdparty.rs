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

/// Off by default because something of our own does the same job.
const fn spare(slug: &'static str, name: &'static str) -> Extern {
    Extern { slug, name, library: false, default_on: false, warning: &[] }
}

const fn risky(slug: &'static str, name: &'static str, warning: &'static [&'static str]) -> Extern {
    Extern { slug, name, library: false, default_on: false, warning }
}

pub const ALL: &[Extern] = &[
    lib("fabric-api", "Fabric API"),
    lib("fabric-language-kotlin", "Fabric Language Kotlin"),
    lib("yacl", "YetAnotherConfigLib"),
    lib("ukulib", "ukulib"),
    safe("sodium", "Sodium"),
    safe("iris", "Iris Shaders"),
    safe("lithium", "Lithium"),
    safe("ferrite-core", "FerriteCore"),
    safe("modmenu", "Mod Menu"),
    safe("appleskin", "AppleSkin"),
    spare("crash-assistant", "Crash Assistant"),
    spare("ukus-armor-hud", "uku's Armor HUD"),
    spare("statuseffecttimer", "Status Effect Timer"),
    safe("shulkerboxtooltip", "Shulker Box Tooltip"),
    risky("zoomify", "Zoomify", &["Zoom is banned by some", "competitive/event servers"]),
    risky("betterhurtcam", "BetterHurtCam", &["Less hurt shake is banned on", "PvP servers such as The Hive"]),
    risky("mouse-tweaks", "Mouse Tweaks", &["Reported not allowed on", "Hypixel and anticheat servers"]),
    risky("no-chat-reports", "No Chat Reports", &["Servers requiring signed chat", "may kick or block you"]),
];
