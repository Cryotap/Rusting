//! Java on a phone. Android will not run a program the app downloaded, but it
//! will load one of its libraries, so we start a second copy of ourselves and
//! have it load Java's launcher library, as the `java` command does.

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;

extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Set for the copy that is to become Java. Java sometimes starts itself again
/// with only its own arguments, so this travels in the environment.
pub const HOME: &str = "RUSTING_JVM";

const NOW: c_int = 2;
const GLOBAL: c_int = if cfg!(target_os = "android") { 2 } else { 0x100 };

/// `JLI_Launch` from the JDK's `libjli`.
type Launch = unsafe extern "C" fn(
    c_int, *const *const c_char, c_int, *const *const c_char, c_int, *const *const c_char,
    *const c_char, *const c_char, *const c_char, *const c_char, u8, u8, u8, c_int,
) -> c_int;

/// Runs Java from `home` in this process, and returns what `java` would have.
pub fn run(home: &Path, arguments: &[&str]) -> Result<i32, String> {
    let library = home.join("lib").join("libjli.so");
    let text = |v: &str| CString::new(v).map_err(|_| "an argument held a zero byte".to_string());
    let path = text(&library.to_string_lossy())?;
    // SAFETY: the path is a C string, and the handle is only used if it is there
    let handle = unsafe { dlopen(path.as_ptr(), NOW | GLOBAL) };
    if handle.is_null() {
        return Err(format!("Java could not be loaded from {}", home.display()));
    }
    // SAFETY: as above
    let symbol = unsafe { dlsym(handle, c"JLI_Launch".as_ptr()) };
    if symbol.is_null() {
        return Err("this Java has no launcher in it".into());
    }
    // SAFETY: every JDK since 9 exports JLI_Launch with this signature
    let launch: Launch = unsafe { std::mem::transmute(symbol) };
    let mut owned = vec![text(&home.join("bin").join("java").to_string_lossy())?];
    for a in arguments {
        owned.push(text(a)?);
    }
    let mut pointers: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
    pointers.push(std::ptr::null());
    let count = c_int::try_from(owned.len()).map_err(|_| "too many arguments")?;
    let none = std::ptr::null();
    // SAFETY: the arguments outlive the call and end with a null pointer
    Ok(unsafe {
        launch(
            count, pointers.as_ptr(), 0, none, 0, none,
            c"".as_ptr(), c"".as_ptr(), c"java".as_ptr(), c"openjdk".as_ptr(), 0, 1, 0, 0,
        )
    })
}

/// Where Java looks for its own libraries; it has to be set before we start.
/// Naming the folder with the virtual machine in it would make Java start over.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn library_path(home: &Path, app: &Path) -> String {
    format!("{}:{}", home.join("lib").display(), app.display())
}
