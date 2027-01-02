//! The phone's game screen. Android gives us a surface; Java, running in this
//! same process, draws on it through us.

#![cfg(target_os = "android")]

mod glfw;
#[path = "../../launcher/src/java.rs"]
#[allow(dead_code)]
mod java;
mod surface;

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use surface::Input;

extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
    fn unsetenv(name: *const c_char) -> c_int;
}

/// Java's own libraries, each after the ones it leans on. Android only looks
/// where it was told to at start-up, so they are loaded ahead of Java.
const LIBRARIES: [&str; 7] =
    ["server/libjvm.so", "libjimage.so", "libverify.so", "libjava.so", "libzip.so", "libnet.so", "libnio.so"];

/// `GameActivity.show`: the surface to draw on.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_show(env: *mut c_void, _this: *mut c_void, surface: *mut c_void, stretch: f32) {
    surface::attach(env, surface, stretch);
}

/// `GameActivity.touch`: the finger on the game.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_touch(
    _env: *mut c_void, _this: *mut c_void, x: c_int, y: c_int, down: u8,
) {
    surface::push(Input::Touch { x: x.into(), y: y.into(), down: down != 0 });
}

/// `GameActivity.key`: a button over the game.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_key(_env: *mut c_void, _this: *mut c_void, key: c_int, down: u8) {
    surface::push(Input::Key { key, down: down != 0 });
}

/// `GameActivity.typed`: a character from the keyboard.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_typed(_env: *mut c_void, _this: *mut c_void, code: c_int) {
    surface::push(Input::Char(code as u32));
}

/// `GameActivity.pad`: the controller; negative buttons mean it has gone.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_pad(
    _env: *mut c_void, _this: *mut c_void, buttons: c_int, lx: f32, ly: f32, rx: f32, ry: f32, lt: f32, rt: f32,
) {
    let now = u16::try_from(buttons).ok().map(|buttons| surface::Pad { buttons, axes: [lx, ly, rx, ry, lt, rt] });
    *surface::PAD.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = now;
}

/// `GameActivity.state`: bit 1 once the game has drawn, 2 while in a world, 4 in
/// the Rusting menu, 8 once when that menu wants the keyboard, and from bit 8
/// up the interface scale.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_state(_env: *mut c_void, _this: *mut c_void) -> c_int {
    c_int::from(surface::SHOWN.load(Ordering::SeqCst))
        | c_int::from(surface::GRABBED.load(Ordering::SeqCst)) << 1
        | c_int::from(surface::OWN_MENU.load(Ordering::SeqCst)) << 2
        | c_int::from(surface::KEYBOARD.swap(false, Ordering::SeqCst)) << 3
        | c_int::from(surface::SCALE.load(Ordering::SeqCst)) << 8
}

/// `GameActivity.run`: becomes Java, and only returns if that fails. The paths
/// come in the environment, which spares us reading Android's strings.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_run(_env: *mut c_void, _this: *mut c_void) {
    if let Err(why) = start() {
        eprintln!("{why}");
    }
}

fn start() -> Result<(), String> {
    let var = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let home = PathBuf::from(var("RUSTING_GAME_HOME")?);
    // what the launcher wants run: the game's folder, then Java's arguments,
    // each ended by a zero byte. It holds the sign-in, so it is read once.
    let plan = PathBuf::from(var("RUSTING_GAME_LAUNCH")?);
    let written = std::fs::read_to_string(&plan).map_err(|e| format!("nothing to start: {e}"))?;
    std::fs::remove_file(&plan).map_err(|e| e.to_string())?;
    let mut parts = written.split_terminator('\0');
    let folder = parts.next().ok_or("nothing to start")?;
    std::env::set_current_dir(folder).map_err(|e| format!("cannot enter {folder}: {e}"))?;
    let arguments: Vec<&str> = parts.collect();
    // with this unset, Java does not try to start itself a second time
    // SAFETY: a C string, and no other thread of ours is reading the environment
    unsafe { unsetenv(c"LD_LIBRARY_PATH".as_ptr()) };
    for name in LIBRARIES {
        let path = CString::new(home.join("lib").join(name).to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        // SAFETY: the path is a C string; 2 is RTLD_NOW and 0x100 RTLD_GLOBAL
        if unsafe { dlopen(path.as_ptr(), 2 | 0x100) }.is_null() {
            eprintln!("could not preload {name}");
        }
    }
    let own = var("RUSTING_GAME_LIBRARY")?;
    // the app's own libraries sit together
    let libraries = own.rsplit_once('/').map_or(".", |(folder, _)| folder);
    std::env::set_var("RUSTING_GAME_GL", format!("{libraries}/libmobileglues.so"));
    match java::run(&home, &arguments)? {
        0 => Ok(()),
        code => Err(format!("Java ended with {code}")),
    }
}
