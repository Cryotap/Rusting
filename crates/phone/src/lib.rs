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
pub extern "system" fn Java_dev_rusting_app_GameActivity_show(env: *mut c_void, _this: *mut c_void, surface: *mut c_void) {
    surface::attach(env, surface);
}

/// `GameActivity.touch`.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_app_GameActivity_touch(
    _env: *mut c_void, _this: *mut c_void, x: c_int, y: c_int, down: u8,
) {
    let spot = if down == 0 { -1 } else { i64::from(x.max(0)) << 32 | i64::from(y.max(0)) };
    surface::TOUCH.store(spot, Ordering::Relaxed);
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
    let (jar, own) = (var("RUSTING_GAME_JAR")?, var("RUSTING_GAME_LIBRARY")?);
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
    let tmp = format!("-Djava.io.tmpdir={}", var("TMPDIR")?);
    // the app's own libraries sit together
    let libraries = own.rsplit_once('/').map_or(".", |(folder, _)| folder);
    let renderer = format!("{libraries}/libmobileglues.so");
    std::env::set_var("RUSTING_GAME_GL", &renderer);
    java::run(&home, &[
        "-Xmx256m",
        "-XX:+UseSerialGC",
        "--enable-native-access=ALL-UNNAMED",
        &tmp,
        &format!("-Dorg.lwjgl.librarypath={libraries}"),
        &format!("-Dorg.lwjgl.glfw.libname={own}"),
        &format!("-Dorg.lwjgl.opengl.libname={renderer}"),
        "-Dorg.lwjgl.system.allocator=system",
        "-Dorg.lwjgl.util.Debug=true",
        "-cp",
        &jar,
        "dev.rusting.screen.Screen",
    ])
    .map(drop)
}
