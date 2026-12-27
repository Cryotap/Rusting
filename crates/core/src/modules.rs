//! Built-in features. All of them can be switched while the game is running.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Hud,
    Assist,
    Visual,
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
    SATURATION = "saturation", "Saturation", Hud, true, &[];
    ZOOM = "zoom", "Zoom (hold C)", Visual, false,
        &["Zoom is banned by some", "competitive/event servers"];
    NOHURT = "nohurt", "No hurt shake", Visual, false,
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
    CROSSHAIR = "crosshair", "Rust crosshair", Visual, false, &[];
    HALO = "halo", "Halo", Cosmetics, false, &[];
    CROWN = "crown", "Ember crown", Cosmetics, false, &[];
    WINGS = "wings", "Gear wings", Cosmetics, false, &[];
    TRAIL = "trail", "Rust trail", Cosmetics, false, &[];
    CAPE = "cape", "Rusting cloak (1.21.1)", Cosmetics, false, &[];
    SKIN = "skin", "Local skin.png (1.21.1)", Cosmetics, false, &[];
    ORBIT = "orbit", "Orbiting shards", Cosmetics, false, &[];
    AURA = "aura", "Ember aura", Cosmetics, false, &[];
    HORNS = "horns", "Iron horns", Cosmetics, false, &[];
    FIREFLIES = "fireflies", "Fireflies", Cosmetics, false, &[];
    TAIL = "tail", "Clockwork tail", Cosmetics, false, &[];
    RECORD = "record", "Ghost recorder", Replay, false,
        &["Some servers ban recorders:", "check strict PvP/event rules"];
    PLAYBACK = "playback", "Ghost playback", Replay, false,
        &["Shows past player positions.", "Bannable on PvP/SMP servers"];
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
