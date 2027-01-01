//! Draws on the Android surface with OpenGL ES, called from Java.

use std::ffi::{c_int, c_uint, c_void};
use std::sync::atomic::{AtomicI64, AtomicPtr, Ordering};
use std::sync::Mutex;

type Handle = *mut c_void;

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle;
}

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(id: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut c_int, minor: *mut c_int) -> c_uint;
    fn eglChooseConfig(display: Handle, wanted: *const c_int, out: *mut Handle, size: c_int, found: *mut c_int) -> c_uint;
    fn eglCreateWindowSurface(display: Handle, config: Handle, window: Handle, attributes: *const c_int) -> Handle;
    fn eglCreateContext(display: Handle, config: Handle, share: Handle, attributes: *const c_int) -> Handle;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> c_uint;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> c_uint;
    fn eglQuerySurface(display: Handle, surface: Handle, what: c_int, out: *mut c_int) -> c_uint;
    fn eglGetError() -> c_int;
}

#[link(name = "GLESv2")]
extern "C" {
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: c_uint);
    fn glEnable(what: c_uint);
    fn glDisable(what: c_uint);
    fn glScissor(x: c_int, y: c_int, width: c_int, height: c_int);
}

static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// Where a finger is, as `x << 32 | y`, or -1.
pub static TOUCH: AtomicI64 = AtomicI64::new(-1);

/// The display and surface, once made; kept as numbers so they can be shared.
static DRAWING: Mutex<Option<(usize, usize)>> = Mutex::new(None);

pub fn attach(env: Handle, surface: Handle) {
    // SAFETY: Android passed us a live environment and Surface
    let window = unsafe { ANativeWindow_fromSurface(env, surface) };
    WINDOW.store(window, Ordering::SeqCst);
}

/// Makes an OpenGL ES 2 surface and context current on the calling thread.
fn open() -> Result<(usize, usize), String> {
    let window = WINDOW.load(Ordering::SeqCst);
    if window.is_null() {
        return Err("there is no surface to draw on".into());
    }
    // EGL_SURFACE_TYPE window, ES 2, 8 bits each of red, green and blue
    let wanted = [0x3033, 4, 0x3040, 4, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3038];
    let version = [0x3098, 2, 0x3038];
    // SAFETY: every pointer is to a live local or null, and each result is
    // checked before it is used
    unsafe {
        let failed = || format!("the screen could not be opened (EGL {:#x})", eglGetError());
        let display = eglGetDisplay(std::ptr::null_mut());
        if display.is_null() || eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return Err(failed());
        }
        let (mut config, mut found) = (std::ptr::null_mut(), 0);
        if eglChooseConfig(display, wanted.as_ptr(), &mut config, 1, &mut found) == 0 || found < 1 {
            return Err(failed());
        }
        let surface = eglCreateWindowSurface(display, config, window, std::ptr::null());
        let context = eglCreateContext(display, config, std::ptr::null_mut(), version.as_ptr());
        if surface.is_null() || context.is_null() || eglMakeCurrent(display, surface, surface, context) == 0 {
            return Err(failed());
        }
        Ok((display as usize, surface as usize))
    }
}

/// `Screen.frame`: fills the screen with Java's colour, marks the finger, and
/// shows it. False once there is nothing left to draw on.
#[no_mangle]
pub extern "system" fn Java_dev_rusting_screen_Screen_frame(
    _env: Handle, _class: Handle, r: f32, g: f32, b: f32,
) -> u8 {
    let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
    let first = drawing.is_none();
    if first {
        match open() {
            Ok(made) => *drawing = Some(made),
            Err(why) => {
                eprintln!("{why}");
                return 0;
            }
        }
    }
    let Some((display, surface)) = *drawing else { return 0 };
    let (display, surface) = (display as Handle, surface as Handle);
    // SAFETY: the context was made current on this thread, the only one to draw
    unsafe {
        let (mut width, mut height) = (0, 0);
        eglQuerySurface(display, surface, 0x3057, &mut width);
        eglQuerySurface(display, surface, 0x3056, &mut height);
        glViewport(0, 0, width, height);
        glClearColor(r, g, b, 1.0);
        glClear(0x4000);
        let spot = TOUCH.load(Ordering::Relaxed);
        if spot >= 0 {
            let (x, y) = ((spot >> 32) as c_int, spot as c_int);
            let side = height / 6;
            glEnable(0x0C11); // GL_SCISSOR_TEST
            glScissor(x - side / 2, height - y - side / 2, side, side);
            glClearColor(1.0, 1.0, 1.0, 1.0);
            glClear(0x4000);
            glDisable(0x0C11);
        }
        let shown = eglSwapBuffers(display, surface) != 0;
        if shown && first {
            eprintln!("first frame");
        }
        u8::from(shown)
    }
}
