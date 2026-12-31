//! Colour themes shared by the launcher and the in-game menu and HUD.

use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    /// all colours are opaque RGB
    pub accent: u32,
    pub second: u32,
    pub base: u32,
}

const fn theme(id: &'static str, name: &'static str, accent: u32, second: u32, base: u32) -> Theme {
    Theme { id, name, accent, second, base }
}

pub const ALL: [Theme; 6] = [
    theme("rust", "Rust", 0xe07a3f, 0x2f6f73, 0x0e0c0c),
    theme("ocean", "Ocean", 0x3f9be0, 0x2fb3a8, 0x0a0d12),
    theme("forest", "Forest", 0x4fb56a, 0x8a8f3a, 0x0a0e0b),
    theme("violet", "Violet", 0x9b6cf0, 0xd05a9e, 0x0e0b13),
    theme("rose", "Rose", 0xe0567a, 0x7a5ad0, 0x120b0e),
    theme("mono", "Mono", 0xb9b9c0, 0x55555e, 0x0c0c0d),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn index_of(id: &str) -> usize {
    ALL.iter().position(|t| t.id == id).unwrap_or(0)
}

pub fn select(index: usize) {
    CURRENT.store(index % ALL.len(), Ordering::Relaxed);
}

pub fn current() -> &'static Theme {
    &ALL[CURRENT.load(Ordering::Relaxed)]
}

/// The accent as opaque ARGB, ready to draw with.
pub fn accent() -> u32 {
    0xff00_0000 | current().accent
}
