//! The surface Android gives the app, and where a finger is on it.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicI64, AtomicPtr, Ordering::SeqCst};

type Handle = *mut c_void;

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle;
    fn ANativeWindow_getWidth(window: Handle) -> c_int;
    fn ANativeWindow_getHeight(window: Handle) -> c_int;
}

static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// Where a finger is, as `x << 32 | y`, or -1.
pub static TOUCH: AtomicI64 = AtomicI64::new(-1);

pub fn attach(env: Handle, surface: Handle) {
    // SAFETY: Android passed us a live environment and Surface
    let window = unsafe { ANativeWindow_fromSurface(env, surface) };
    WINDOW.store(window, SeqCst);
}

pub fn window() -> Handle {
    WINDOW.load(SeqCst)
}

/// Width and height in pixels.
pub fn size() -> (c_int, c_int) {
    let window = window();
    if window.is_null() {
        return (1280, 720);
    }
    // SAFETY: a window from ANativeWindow_fromSurface, which we never release
    unsafe { (ANativeWindow_getWidth(window), ANativeWindow_getHeight(window)) }
}
