//! Built-in features. All of them can be switched while the game is running.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Hud,
    Assist,
    Info,
    Tweaks,
    Safety,
    Cosmetics,
    Replay,
}

pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub tab: Tab,
    pub default_on: bool,
    /// Non-empty means some servers forbid it; shown in red.
    pub warning: &'static [&'static str],
}

impl Module {
    /// Forbidden somewhere, so it never runs while others share the world.
    pub fn bannable(&self) -> bool {
        !self.warning.is_empty()
    }
}

macro_rules! modules {
    ($($konst:ident = $id:literal, $name:literal, $tab:ident, $on:literal, $warn:expr;)*) => {
        pub const ALL: &[Module] = &[
            $(Module { id: $id, name: $name, tab: Tab::$tab, default_on: $on, warning: $warn },)*
        ];
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Index { $($konst,)* }
        $(pub const $konst: usize = Index::$konst as usize;)*
    };
}

modules! {
    FPS = "fps", "FPS counter", Hud, true, &[];
    PING = "ping", "Ping", Hud, true, &[];
    COORDS = "coords", "Coordinates", Hud, true, &[];
    COMPASS = "compass", "Compass", Hud, true, &[];
    CLOCK = "clock", "World clock", Hud, false, &[];
    SESSION = "session", "Session timer", Hud, true, &[];
    KEYS = "keystrokes", "Keystrokes", Hud, false, &[];
    CPS = "cps", "Click speed", Hud, false, &[];
    DURABILITY = "durability", "Low armour alert", Assist, true, &[];
    BREAKS = "breaks", "Break reminder", Assist, true, &[];
    ARMORHUD = "armorhud", "Armour HUD", Hud, true, &[];
    EFFECTS = "effects", "Effect timers", Hud, true, &[];
    SATURATION = "saturation", "Saturation bar", Hud, true, &[];
    ZOOM = "zoom", "Zoom (hold C)", Tweaks, false,
        &["Zoom is banned by some", "competitive/event servers"];
    NOHURT = "nohurt", "No hurt shake", Tweaks, false,
        &["Banned on PvP servers", "such as The Hive"];
    SPEED = "speed", "Speedometer", Hud, false, &[];
    ODOMETER = "odometer", "Odometer", Hud, false, &[];
    HEALTH = "health", "Health numbers", Hud, false, &[];
    TOTEMS = "totems", "Totem counter", Hud, false, &[];
    ARROWS = "arrows", "Arrow counter", Hud, false, &[];
    SLOTS = "slots", "Free slots", Hud, false, &[];
    DAYS = "days", "Day counter", Hud, false, &[];
    DUSK = "dusk", "Dusk timer", Hud, false, &[];
    PORTAL = "portal", "Portal calculator", Hud, false, &[];
    DEATHMARK = "deathmark", "Death marker", Hud, true, &[];
    STOPWATCH = "stopwatch", "Stopwatch (K)", Hud, false, &[];
    REALCLOCK = "realclock", "Real clock", Hud, false, &[];
    VITALS = "vitals", "Danger alerts", Assist, true, &[];
    TOOLWEAR = "toolwear", "Tool break alert", Assist, true, &[];
    READY = "ready", "Ready Check", Assist, true, &[];
    CHRONICLE = "chronicle", "Chronicle (mark: B)", Assist, true, &[];
    XP = "xp", "XP to next level", Info, false, &[];
    XPRATE = "xprate", "XP per hour", Info, false, &[];
    HELDTOTAL = "heldtotal", "Held item total", Info, false, &[];
    TORCHES = "torches", "Torch counter", Info, false, &[];
    PEARLS = "pearls", "Ender pearls", Info, false, &[];
    ROCKETS = "rockets", "Rocket counter", Info, false, &[];
    GAPPLES = "gapples", "Golden apples", Info, false, &[];
    ELYTRA = "elytra", "Elytra flight time", Info, false, &[];
    AIRTIME = "airtime", "Air timer", Info, false, &[];
    EXPIRING = "expiring", "Effect ending alert", Info, false, &[];
    MOON = "moon", "Moon phase", Info, false, &[];
    BEDTIME = "bedtime", "Sleep reminder", Info, false, &[];
    PHANTOM = "phantom", "Phantom warning", Info, false, &[];
    WEATHER = "weather", "Weather", Info, false, &[];
    ORE = "ore", "Ore height guide", Info, false, &[];
    CHUNK = "chunk", "Chunk position", Info, false, &[];
    BIOME = "biome", "Biome name", Info, false, &[];
    BED = "bed", "Bed finder", Info, false, &[];
    OFFHAND = "offhand", "Off hand totem alert", Info, false, &[];
    MEMORY = "memory", "Memory use", Info, false, &[];
    BGFPS = "bgfps", "Background FPS saver", Tweaks, false, &[];
    MENUFPS = "menufps", "Menu FPS saver", Tweaks, false, &[];
    AWAYFPS = "awayfps", "Away FPS saver", Tweaks, false, &[];
    AUTOVIEW = "autoview", "Auto view distance", Tweaks, false, &[];
    AUTOPARTICLES = "autoparticles", "Auto particles", Tweaks, false, &[];
    AUTOCLOUDS = "autoclouds", "Auto clouds off", Tweaks, false, &[];
    BGMUTE = "bgmute", "Mute in background", Tweaks, false, &[];
    NORAIN = "norain", "Silent weather", Tweaks, false, &[];
    BATTLEHUSH = "battlehush", "Battle music hush", Tweaks, false, &[];
    GLIDECAM = "glidecam", "Elytra camera", Tweaks, false, &[];
    RIDECAM = "ridecam", "Riding camera", Tweaks, false, &[];
    WORDFILTER = "wordfilter", "Chat word filter", Tweaks, false, &[];
    ANTISPAM = "antispam", "Anti repeat spam", Tweaks, false, &[];
    HIDEJOINS = "hidejoins", "Hide join messages", Tweaks, false, &[];
    HIDEADVANCE = "hideadvance", "Hide advancements", Tweaks, false, &[];
    MENTION = "mention", "Mention sound", Tweaks, false, &[];
    SHORTHAND = "shorthand", "Chat shorthand", Tweaks, false, &[];
    TYPOGUARD = "typoguard", "Command typo guard", Tweaks, false, &[];
    COORDGUARD = "coordguard", "Coordinate guard", Safety, true, &[];
    PASSGUARD = "passguard", "Password guard", Safety, true, &[];
    LINKWARN = "linkwarn", "Scam link warning", Safety, true, &[];
    SCAMWARN = "scamwarn", "Account scam warning", Safety, true, &[];
    CLICKWARN = "clickwarn", "Hidden action warning", Safety, true, &[];
    SECRETGUARD = "secretguard", "Token guard", Safety, true, &[];
    CONTACTGUARD = "contactguard", "Email and phone guard", Safety, true, &[];
    MODWATCH = "modwatch", "Mod file watch", Safety, true, &[];
    TOOLSAVER = "toolsaver", "Tool saver (keeps last use)", Assist, false, &[];
    PETGUARD = "petguard", "Don't hit my pets", Assist, true, &[];
    VILLAGERGUARD = "villagerguard", "Don't hit villagers", Assist, false, &[];
    CROPGUARD = "cropguard", "Don't break young crops", Assist, false, &[];
    CHESTGUARD = "chestguard", "Chest guard (sneak breaks)", Assist, false, &[];
    COMMANDS = "commands", "Chat tools (type .help)", Assist, true, &[];
    CROSSHAIR = "crosshair", "Custom crosshair", Tweaks, false, &[];
    BORDERLESS = "borderless", "Borderless fullscreen", Tweaks, true, &[];
    HALO = "halo", "Halo", Cosmetics, false, &[];
    CROWN = "crown", "Ember crown", Cosmetics, false, &[];
    WINGS = "wings", "Gear wings", Cosmetics, false, &[];
    TRAIL = "trail", "Rust trail", Cosmetics, false, &[];
    CAPE = "cape", "Rusting cloak", Cosmetics, false, &[];
    SKIN = "skin", "Local skin.png", Cosmetics, false, &[];
    ORBIT = "orbit", "Orbiting shards", Cosmetics, false, &[];
    AURA = "aura", "Ember aura", Cosmetics, false, &[];
    HORNS = "horns", "Iron horns", Cosmetics, false, &[];
    FIREFLIES = "fireflies", "Fireflies", Cosmetics, false, &[];
    TAIL = "tail", "Clockwork tail", Cosmetics, false, &[];
    SHARE = "share", "Show mine to others", Cosmetics, true, &[];
    LAYERS = "layers3d", "3D skin layers", Cosmetics, false, &[];
    TOPHAT = "tophat", "Top hat", Cosmetics, false, &[];
    MASK = "mask", "Iron mask", Cosmetics, false, &[];
    SCARF = "scarf", "Scarlet scarf", Cosmetics, false, &[];
    MOTH = "moth", "Moth pet", Cosmetics, false, &[];
    FROST = "frost", "Frost aura", Cosmetics, false, &[];
    RECORD = "record", "Ghost recorder", Replay, false,
        &["Some servers ban recorders:", "check strict PvP/event rules"];
    PLAYBACK = "playback", "Ghost playback", Replay, false,
        &["Shows past player positions.", "Bannable on PvP/SMP servers"];
    MIRROR = "mirror", "Rust Mirror (live you)", Hud, false, &[];
    TARGET = "target", "Damage indicator", Hud, false,
        &["Shows damage dealt:", "banned on PvP servers"];
    MOBHEALTH = "mobhealth", "Health indicator", Hud, false,
        &["Shows others' health:", "banned on PvP servers"];
    FASTPLACE = "fastplace", "Fast place", Tweaks, false,
        &["No delay between blocks:", "banned on almost all servers"];
    BRIDGE = "bridge", "Speed bridge assist", Tweaks, false,
        &["Sneaks at edges for you:", "banned on PvP servers"];
    SPRINT = "sprint", "Auto sprint", Tweaks, false, &[];
    AUTOGG = "autogg", "Auto GG", Tweaks, false, &[];
    SEARCH = "search", "Inventory search", Tweaks, true, &[];
    MINIMAP = "minimap", "Minimap (terrain)", Hud, false,
        &["Maps are banned on some", "survival and PvP servers"];
    REACH = "reach", "Longer reach (your worlds)", Tweaks, false,
        &["Reaches further:", "banned on every server"];
    TIRELESS = "tireless", "Unlimited sprint (your worlds)", Tweaks, false,
        &["No hunger while on:", "banned on almost all servers"];
    XRAY = "xray", "Ore x-ray (your worlds)", Tweaks, false,
        &["Shows ores through walls:", "banned on almost all servers"];
    AIM = "aim", "Aim assist (your worlds)", Tweaks, false,
        &["Turns you to monsters:", "banned on every server"];
    SCHEMVIEW = "schemview", "Schematic view", Tweaks, false,
        &["Shows schematics:", "some servers ban it"];
    SCHEMBUILD = "schembuild", "Schematic build", Tweaks, false,
        &["Places blocks for you:", "banned on almost all servers"];
    TWITCH = "twitch", "Twitch chat (.twitch name)", Hud, false, &[];
    STREAMGUARD = "streamguard", "Hide details while streaming", Safety, true, &[];
    CONTROLLER = "controller", "Controller support", Tweaks, false, &[];
    TRANSLATE = "translate", "Translate chat (.translate)", Tweaks, false, &[];
    PEEK = "peek", "Shulker box preview", Tweaks, true, &[];
}

/// Whether sharing a world switches this off. Schematics are the player's own
/// call wherever they are, so those two are left alone.
pub fn barred(index: usize) -> bool {
    ALL[index].bannable() && index != SCHEMVIEW && index != SCHEMBUILD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risky_things_start_off() {
        assert!(ALL.iter().all(|m| m.warning.is_empty() || !m.default_on));
        assert_eq!(ALL[PLAYBACK].id, "playback");
    }
}
