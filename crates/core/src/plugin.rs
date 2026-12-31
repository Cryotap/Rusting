//! Custom Rust mods: shared libraries with a tiny C ABI, loaded only if the
//! user has listed their SHA-256 in `rust-mods/trusted.txt`.
//!
//! A native mod runs with the same rights as the game. The hash list stops
//! files appearing by surprise; it does not sandbox anything.

use crate::hash::sha256;
use std::ffi::{c_char, c_void, CString};
use std::path::Path;

pub const ABI: u32 = 1;

#[repr(C)]
pub struct ModState {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub fps: i32,
}

type AbiFn = unsafe extern "C" fn() -> u32;
type HudFn = unsafe extern "C" fn(*const ModState, *mut u8, usize) -> usize;

#[cfg(unix)]
mod sys {
    use super::*;
    #[link(name = "dl")]
    extern "C" {
        fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    pub unsafe fn open(path: &Path) -> Option<*mut c_void> {
        use std::os::unix::ffi::OsStrExt;
        let c = CString::new(path.as_os_str().as_bytes()).ok()?;
        let lib = dlopen(c.as_ptr(), 2);
        (!lib.is_null()).then_some(lib)
    }
    pub unsafe fn symbol(lib: *mut c_void, name: &str) -> Option<*mut c_void> {
        let c = CString::new(name).ok()?;
        let p = dlsym(lib, c.as_ptr());
        (!p.is_null()).then_some(p)
    }
}

#[cfg(windows)]
mod sys {
    use super::*;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    pub unsafe fn open(path: &Path) -> Option<*mut c_void> {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // only look for dependencies next to the mod and in system32
        let lib = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), 0x100 | 0x800);
        (!lib.is_null()).then_some(lib)
    }
    pub unsafe fn symbol(lib: *mut c_void, name: &str) -> Option<*mut c_void> {
        let c = CString::new(name).ok()?;
        let p = GetProcAddress(lib, c.as_ptr());
        (!p.is_null()).then_some(p)
    }
}

pub struct Plugin {
    hud: HudFn,
}

impl Plugin {
    pub fn line(&self, state: &ModState) -> Option<String> {
        let mut buf = [0u8; 96];
        let n = unsafe { (self.hud)(state, buf.as_mut_ptr(), buf.len()) };
        let text = std::str::from_utf8(buf.get(..n)?).ok()?;
        (!text.is_empty()).then(|| text.to_string())
    }
}

unsafe fn open(path: &Path) -> Option<Plugin> {
    let lib = sys::open(path)?;
    let abi: AbiFn = std::mem::transmute(sys::symbol(lib, "rusting_mod_abi")?);
    if abi() != ABI {
        return None;
    }
    let hud: HudFn = std::mem::transmute(sys::symbol(lib, "rusting_mod_hud")?);
    Some(Plugin { hud })
}

pub fn load_all(dir: &Path) -> Vec<Plugin> {
    let trusted = std::fs::read_to_string(dir.join("trusted.txt")).unwrap_or_default();
    let trusted: Vec<&str> = trusted.lines().filter_map(|l| l.split_whitespace().next()).collect();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let ext = std::env::consts::DLL_EXTENSION;
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .filter(|p| std::fs::read(p).is_ok_and(|b| trusted.contains(&sha256(&b).as_str())))
        .filter_map(|p| unsafe { open(&p) })
        .collect()
}
