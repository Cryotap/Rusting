//! GLFW for Android: the window library Minecraft expects, made out of the
//! one surface the app has. LWJGL looks every function up by name, so each is
//! here, and the ones a phone has no use for answer nothing.
//!
//! Contexts and drawing go through the renderer library, which offers EGL and
//! turns Minecraft's OpenGL into the phone's OpenGL ES.

use crate::surface::{self, Input, GRABBED, KEYBOARD, OWN_MENU, SCALE, SHOWN, USABLE};
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

type Handle = *mut c_void;

extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> Handle;
    fn dlsym(library: Handle, name: *const c_char) -> Handle;
}

/// There is one screen, one monitor and one window.
const MONITOR: usize = 1;
const WINDOW: usize = 2;

struct Egl {
    get_display: unsafe extern "C" fn(Handle) -> Handle,
    initialize: unsafe extern "C" fn(Handle, *mut c_int, *mut c_int) -> u32,
    bind_api: unsafe extern "C" fn(u32) -> u32,
    choose_config: unsafe extern "C" fn(Handle, *const c_int, *mut Handle, c_int, *mut c_int) -> u32,
    create_surface: unsafe extern "C" fn(Handle, Handle, Handle, *const c_int) -> Handle,
    create_context: unsafe extern "C" fn(Handle, Handle, Handle, *const c_int) -> Handle,
    make_current: unsafe extern "C" fn(Handle, Handle, Handle, Handle) -> u32,
    swap_buffers: unsafe extern "C" fn(Handle, Handle) -> u32,
    swap_interval: unsafe extern "C" fn(Handle, c_int) -> u32,
    get_error: unsafe extern "C" fn() -> c_int,
    proc_address: unsafe extern "C" fn(*const c_char) -> Handle,
}

static EGL: OnceLock<Option<Egl>> = OnceLock::new();

fn load() -> Option<Egl> {
    let path = CString::new(std::env::var("RUSTING_GAME_GL").ok()?).ok()?;
    // SAFETY: a C string; 2 is RTLD_NOW
    let library = unsafe { dlopen(path.as_ptr(), 2) };
    if library.is_null() {
        return None;
    }
    macro_rules! find {
        ($name:literal) => {{
            // SAFETY: the library is open and the name is a C string
            let found = unsafe { dlsym(library, $name.as_ptr()) };
            if found.is_null() {
                return None;
            }
            // SAFETY: EGL and GLX fix the signature that goes with each name
            unsafe { std::mem::transmute::<Handle, _>(found) }
        }};
    }
    Some(Egl {
        get_display: find!(c"eglGetDisplay"),
        initialize: find!(c"eglInitialize"),
        bind_api: find!(c"eglBindAPI"),
        choose_config: find!(c"eglChooseConfig"),
        create_surface: find!(c"eglCreateWindowSurface"),
        create_context: find!(c"eglCreateContext"),
        make_current: find!(c"eglMakeCurrent"),
        swap_buffers: find!(c"eglSwapBuffers"),
        swap_interval: find!(c"eglSwapInterval"),
        get_error: find!(c"eglGetError"),
        proc_address: find!(c"glXGetProcAddress"),
    })
}

fn egl() -> Option<&'static Egl> {
    EGL.get_or_init(load).as_ref()
}

// the display, surface and context, once the window is made
static DISPLAY: AtomicUsize = AtomicUsize::new(0);
static SURFACE: AtomicUsize = AtomicUsize::new(0);
static CONTEXT: AtomicUsize = AtomicUsize::new(0);
static CURRENT: AtomicUsize = AtomicUsize::new(0);

static CLOSING: AtomicBool = AtomicBool::new(false);
static USER_POINTER: AtomicUsize = AtomicUsize::new(0);
/// The game asks for a window size of its own and believes it got it until told
/// otherwise, which would put every tap in the wrong place.
static UNTOLD: AtomicBool = AtomicBool::new(false);

/// A finger held still this long in a world is the left button held down.
const HOLD: f64 = 0.2;
/// How far, in pixels, a finger may wander and still count as still.
const SLACK: f64 = 30.0;

struct Finger {
    since: f64,
    from: (f64, f64),
    last: (f64, f64),
    wandered: bool,
    /// The mouse button this finger is holding down.
    holds: Option<c_int>,
}

struct Mouse {
    cursor: (f64, f64),
    finger: Option<Finger>,
    buttons: [bool; 2],
}

static MOUSE: Mutex<Mouse> = Mutex::new(Mouse { cursor: (0.0, 0.0), finger: None, buttons: [false; 2] });
static KEYS: [AtomicBool; 349] = [const { AtomicBool::new(false) }; 349];

fn mouse() -> MutexGuard<'static, Mouse> {
    MOUSE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn clock() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}
static TIME_SHIFT: AtomicI64 = AtomicI64::new(0);

/// # Safety
/// `out` is null or points to room for one `T`.
unsafe fn put<T>(out: *mut T, value: T) {
    if !out.is_null() {
        out.write(value);
    }
}

// callbacks LWJGL registers; each setter hands back the one before
macro_rules! callbacks {
    ($($setter:ident => $slot:ident),*) => {$(
        static $slot: AtomicUsize = AtomicUsize::new(0);
        #[no_mangle]
        pub extern "C" fn $setter(_window: usize, callback: usize) -> usize {
            $slot.swap(callback, SeqCst)
        }
    )*};
}

callbacks!(
    glfwSetWindowPosCallback => ON_MOVE,
    glfwSetWindowCloseCallback => ON_CLOSE,
    glfwSetWindowRefreshCallback => ON_REFRESH,
    glfwSetWindowIconifyCallback => ON_ICONIFY,
    glfwSetWindowMaximizeCallback => ON_MAXIMIZE,
    glfwSetFramebufferSizeCallback => ON_FRAMEBUFFER,
    glfwSetWindowContentScaleCallback => ON_SCALE,
    glfwSetKeyCallback => ON_KEY,
    glfwSetCharCallback => ON_CHAR,
    glfwSetCharModsCallback => ON_CHAR_MODS,
    glfwSetMouseButtonCallback => ON_BUTTON,
    glfwSetCursorPosCallback => ON_CURSOR,
    glfwSetCursorEnterCallback => ON_ENTER,
    glfwSetScrollCallback => ON_SCROLL,
    glfwSetDropCallback => ON_DROP
);

// these two are news the game is owed as soon as it listens
macro_rules! news {
    ($($setter:ident => $slot:ident),*) => {$(
        static $slot: AtomicUsize = AtomicUsize::new(0);
        #[no_mangle]
        pub extern "C" fn $setter(_window: usize, callback: usize) -> usize {
            UNTOLD.store(true, SeqCst);
            $slot.swap(callback, SeqCst)
        }
    )*};
}

news!(
    glfwSetWindowSizeCallback => ON_SIZE,
    glfwSetWindowFocusCallback => ON_FOCUS
);

macro_rules! global_callbacks {
    ($($setter:ident => $slot:ident),*) => {$(
        static $slot: AtomicUsize = AtomicUsize::new(0);
        #[no_mangle]
        pub extern "C" fn $setter(callback: usize) -> usize {
            $slot.swap(callback, SeqCst)
        }
    )*};
}

global_callbacks!(
    glfwSetErrorCallback => ON_ERROR,
    glfwSetMonitorCallback => ON_MONITOR,
    glfwSetJoystickCallback => ON_JOYSTICK
);

/// What a phone has nothing to do for. Returning zero in the integer register
/// is harmless whatever the caller passed or expects back.
macro_rules! nothing {
    ($($name:ident),*) => {$(
        #[no_mangle]
        pub extern "C" fn $name() -> usize {
            0
        }
    )*};
}

nothing!(
    glfwInitHint, glfwInitAllocator, glfwSetMonitorUserPointer, glfwGetMonitorUserPointer, glfwSetGamma,
    glfwGetGammaRamp, glfwSetGammaRamp, glfwDefaultWindowHints, glfwWindowHint, glfwWindowHintString,
    glfwSetWindowTitle, glfwGetWindowTitle, glfwSetWindowIcon, glfwSetWindowPos, glfwSetWindowSizeLimits,
    glfwSetWindowAspectRatio, glfwSetWindowOpacity, glfwIconifyWindow, glfwRestoreWindow,
    glfwMaximizeWindow, glfwShowWindow, glfwHideWindow, glfwFocusWindow, glfwRequestWindowAttention,
    glfwGetWindowMonitor, glfwPostEmptyEvent,
    glfwRawMouseMotionSupported, glfwGetKeyName, glfwDestroyCursor,
    glfwSetCursor, glfwGetJoystickName, glfwGetJoystickGUID, glfwSetJoystickUserPointer,
    glfwGetJoystickUserPointer, glfwUpdateGamepadMappings, glfwGetGamepadName,
    glfwSetClipboardString, glfwExtensionSupported, glfwTerminate, glfwDestroyWindow
);

#[no_mangle]
pub extern "C" fn glfwInit() -> c_int {
    clock();
    let ready = egl().is_some();
    if !ready {
        eprintln!("the renderer library could not be loaded");
    }
    c_int::from(ready)
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetVersion(major: *mut c_int, minor: *mut c_int, revision: *mut c_int) {
    put(major, 3);
    put(minor, 4);
    put(revision, 0);
}

#[no_mangle]
pub extern "C" fn glfwGetVersionString() -> *const c_char {
    c"3.4.0 Rusting Android".as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetError(description: *mut *const c_char) -> c_int {
    put(description, std::ptr::null());
    0
}

/// Says it is X11, which Minecraft treats as an ordinary desktop.
#[no_mangle]
pub extern "C" fn glfwGetPlatform() -> c_int {
    0x60004
}

#[no_mangle]
pub extern "C" fn glfwPlatformSupported(platform: c_int) -> c_int {
    c_int::from(platform == 0x60004)
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetMonitors(count: *mut c_int) -> *const usize {
    static ALL: [usize; 1] = [MONITOR];
    put(count, 1);
    ALL.as_ptr()
}

#[no_mangle]
pub extern "C" fn glfwGetPrimaryMonitor() -> usize {
    MONITOR
}

#[no_mangle]
pub extern "C" fn glfwGetMonitorName(_monitor: usize) -> *const c_char {
    c"Phone".as_ptr()
}

#[repr(C)]
pub struct VideoMode {
    width: c_int,
    height: c_int,
    red: c_int,
    green: c_int,
    blue: c_int,
    refresh: c_int,
}

fn video_mode() -> &'static VideoMode {
    static MODE: OnceLock<VideoMode> = OnceLock::new();
    MODE.get_or_init(|| {
        let (width, height) = surface::size();
        VideoMode { width, height, red: 8, green: 8, blue: 8, refresh: 60 }
    })
}

#[no_mangle]
pub extern "C" fn glfwGetVideoMode(_monitor: usize) -> *const VideoMode {
    video_mode()
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetVideoModes(_monitor: usize, count: *mut c_int) -> *const VideoMode {
    put(count, 1);
    video_mode()
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetMonitorPos(_monitor: usize, x: *mut c_int, y: *mut c_int) {
    put(x, 0);
    put(y, 0);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetMonitorWorkarea(
    _monitor: usize, x: *mut c_int, y: *mut c_int, width: *mut c_int, height: *mut c_int,
) {
    put(x, 0);
    put(y, 0);
    put(width, surface::size().0);
    put(height, surface::size().1);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetMonitorPhysicalSize(_monitor: usize, width: *mut c_int, height: *mut c_int) {
    // millimetres; only used to guess a pixel density
    put(width, 140);
    put(height, 65);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetMonitorContentScale(_monitor: usize, x: *mut f32, y: *mut f32) {
    put(x, 1.0);
    put(y, 1.0);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetWindowContentScale(_window: usize, x: *mut f32, y: *mut f32) {
    put(x, 1.0);
    put(y, 1.0);
}

#[no_mangle]
pub extern "C" fn glfwCreateWindow(
    _width: c_int, _height: c_int, _title: *const c_char, _monitor: usize, _share: usize,
) -> usize {
    match open() {
        Ok(()) => WINDOW,
        Err(why) => {
            eprintln!("{why}");
            0
        }
    }
}

/// An OpenGL 3.3 context on the app's surface. The window is always the whole
/// screen, whatever size was asked for.
fn open() -> Result<(), String> {
    if CONTEXT.load(SeqCst) != 0 {
        return Ok(());
    }
    let egl = egl().ok_or("there is no renderer")?;
    let window = surface::window();
    if window.is_null() {
        return Err("there is no surface to draw on".into());
    }
    // window surfaces that can hold ES 3, 8 bits a colour, 24 of depth
    let wanted = [0x3033, 4, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3025, 24, 0x3038];
    let version = [0x3098, 3, 0x30FB, 3, 0x3038];
    // SAFETY: every pointer is to a live local or null, and each result is
    // checked before it is used
    unsafe {
        let failed = |what: &str| format!("the screen could not be opened: {what} (EGL {:#x})", (egl.get_error)());
        let display = (egl.get_display)(std::ptr::null_mut());
        if display.is_null() || (egl.initialize)(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return Err(failed("no display"));
        }
        // EGL_OPENGL_API: the desktop kind, which the renderer provides
        (egl.bind_api)(0x30A2);
        let (mut config, mut found) = (std::ptr::null_mut(), 0);
        if (egl.choose_config)(display, wanted.as_ptr(), &mut config, 1, &mut found) == 0 || found < 1 {
            return Err(failed("no configuration"));
        }
        let surface = (egl.create_surface)(display, config, window, std::ptr::null());
        if surface.is_null() {
            return Err(failed("no surface"));
        }
        let context = (egl.create_context)(display, config, std::ptr::null_mut(), version.as_ptr());
        if context.is_null() {
            return Err(failed("no context"));
        }
        DISPLAY.store(display as usize, SeqCst);
        SURFACE.store(surface as usize, SeqCst);
        CONTEXT.store(context as usize, SeqCst);
    }
    Ok(())
}

#[no_mangle]
pub extern "C" fn glfwMakeContextCurrent(window: usize) {
    let Some(egl) = egl() else { return };
    let (surface, context) = match window {
        0 => (0, 0),
        _ => (SURFACE.load(SeqCst), CONTEXT.load(SeqCst)),
    };
    let surface = surface as Handle;
    // SAFETY: these are the handles made in open, or all null to let go
    let done = unsafe { (egl.make_current)(DISPLAY.load(SeqCst) as Handle, surface, surface, context as Handle) };
    if done == 0 {
        eprintln!("the context could not be made current");
    }
    CURRENT.store(window, SeqCst);
}

#[no_mangle]
pub extern "C" fn glfwGetCurrentContext() -> usize {
    CURRENT.load(SeqCst)
}

#[no_mangle]
pub extern "C" fn glfwSwapBuffers(_window: usize) {
    let Some(egl) = egl() else { return };
    // SAFETY: the display and surface made in open
    let shown = unsafe { (egl.swap_buffers)(DISPLAY.load(SeqCst) as Handle, SURFACE.load(SeqCst) as Handle) };
    if shown == 0 {
        // Android took the surface away
        CLOSING.store(true, SeqCst);
    } else if !SHOWN.swap(true, SeqCst) {
        eprintln!("first frame");
    }
}

#[no_mangle]
pub extern "C" fn glfwSwapInterval(interval: c_int) {
    if let Some(egl) = egl() {
        // SAFETY: the display made in open
        unsafe { (egl.swap_interval)(DISPLAY.load(SeqCst) as Handle, interval) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetProcAddress(name: *const c_char) -> Handle {
    match egl() {
        Some(egl) => (egl.proc_address)(name),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn glfwWindowShouldClose(_window: usize) -> c_int {
    c_int::from(CLOSING.load(SeqCst))
}

#[no_mangle]
pub extern "C" fn glfwSetWindowShouldClose(_window: usize, close: c_int) {
    CLOSING.store(close != 0, SeqCst);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetWindowPos(_window: usize, x: *mut c_int, y: *mut c_int) {
    put(x, 0);
    put(y, 0);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetWindowSize(_window: usize, width: *mut c_int, height: *mut c_int) {
    let size = surface::size();
    put(width, size.0);
    put(height, size.1);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetFramebufferSize(window: usize, width: *mut c_int, height: *mut c_int) {
    glfwGetWindowSize(window, width, height);
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetWindowFrameSize(
    _window: usize, left: *mut c_int, top: *mut c_int, right: *mut c_int, bottom: *mut c_int,
) {
    for side in [left, top, right, bottom] {
        put(side, 0);
    }
}

#[no_mangle]
pub extern "C" fn glfwGetWindowOpacity(_window: usize) -> f32 {
    1.0
}

#[no_mangle]
pub extern "C" fn glfwGetWindowAttrib(_window: usize, attribute: c_int) -> c_int {
    match attribute {
        // focused, visible
        0x20001 | 0x20004 => 1,
        // the context's major and minor version
        0x22002 | 0x22003 => 3,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn glfwSetWindowUserPointer(_window: usize, pointer: usize) {
    USER_POINTER.store(pointer, SeqCst);
}

#[no_mangle]
pub extern "C" fn glfwGetWindowUserPointer(_window: usize) -> usize {
    USER_POINTER.load(SeqCst)
}

// Callbacks are only ever run from the thread that polls, as GLFW does, and
// never with the mouse locked, since the game may call back into us.

fn moved(x: f64, y: f64) {
    mouse().cursor = (x, y);
    let callback = ON_CURSOR.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a cursor position callback
        let callback: unsafe extern "C" fn(usize, f64, f64) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, x, y) };
    }
}

fn button(which: c_int, down: bool) {
    let Some(index) = usize::try_from(which).ok().filter(|&i| i < 2) else { return };
    mouse().buttons[index] = down;
    let callback = ON_BUTTON.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a mouse button callback
        let callback: unsafe extern "C" fn(usize, c_int, c_int, c_int) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, which, c_int::from(down), 0) };
    }
}

fn key(code: c_int, down: bool) {
    let Some(state) = usize::try_from(code).ok().and_then(|i| KEYS.get(i)) else { return };
    state.store(down, SeqCst);
    let callback = ON_KEY.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a key callback
        let callback: unsafe extern "C" fn(usize, c_int, c_int, c_int, c_int) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, code, code, c_int::from(down), 0) };
    }
}

fn typed(code: u32) {
    let callback = ON_CHAR.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a character callback
        let callback: unsafe extern "C" fn(usize, u32) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, code) };
    }
    // the one Minecraft listens to
    let callback = ON_CHAR_MODS.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a character-with-modifiers callback
        let callback: unsafe extern "C" fn(usize, u32, c_int) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, code, 0) };
    }
}

/// On a menu the finger is the mouse. In a world, dragging looks around, a tap
/// is the right button, and holding still is the left one, or the right one if
/// what is held is something to use.
fn touched(x: f64, y: f64, down: bool) {
    let grabbed = GRABBED.load(SeqCst);
    let now = clock();
    let mut state = mouse();
    match (state.finger.take(), down) {
        (None, true) => {
            let holds = (!grabbed).then_some(0);
            state.finger = Some(Finger { since: now, from: (x, y), last: (x, y), wandered: false, holds });
            drop(state);
            if !grabbed {
                moved(x, y);
                button(0, true);
            }
        }
        (Some(mut finger), true) => {
            let step = (x - finger.last.0, y - finger.last.1);
            finger.last = (x, y);
            finger.wandered |= (x - finger.from.0).hypot(y - finger.from.1) > SLACK;
            let cursor = state.cursor;
            state.finger = Some(finger);
            drop(state);
            if grabbed {
                // as far as the finger really moved, however few pixels are drawn
                let stretch = surface::stretch();
                moved(cursor.0 + step.0 * stretch, cursor.1 + step.1 * stretch);
            } else {
                moved(x, y);
            }
        }
        (Some(finger), false) => {
            drop(state);
            if !grabbed {
                moved(x, y);
            }
            match finger.holds {
                Some(which) => button(which, false),
                None if grabbed && !finger.wandered && now - finger.since < HOLD => {
                    button(1, true);
                    button(1, false);
                }
                None => {}
            }
        }
        (None, false) => {}
    }
}

/// Starts the left button once a finger has rested long enough.
fn resting() {
    if !GRABBED.load(SeqCst) {
        return;
    }
    let now = clock();
    let mut state = mouse();
    let Some(finger) = state.finger.as_mut() else { return };
    if finger.holds.is_none() && !finger.wandered && now - finger.since >= HOLD {
        // food, a bow or a shield is used; anything else breaks and hits
        let which = c_int::from(USABLE.load(SeqCst));
        finger.holds = Some(which);
        drop(state);
        button(which, true);
    }
}

/// Says how big the window really is, and that it is the one in front.
fn announce() {
    let (width, height) = surface::size();
    for slot in [&ON_SIZE, &ON_FRAMEBUFFER] {
        let callback = slot.load(SeqCst);
        if callback != 0 {
            // SAFETY: LWJGL registered this as a size callback
            let callback: unsafe extern "C" fn(usize, c_int, c_int) = unsafe { std::mem::transmute(callback) };
            // SAFETY: as above
            unsafe { callback(WINDOW, width, height) };
        }
    }
    let callback = ON_FOCUS.load(SeqCst);
    if callback != 0 {
        // SAFETY: LWJGL registered this as a focus callback
        let callback: unsafe extern "C" fn(usize, c_int) = unsafe { std::mem::transmute(callback) };
        // SAFETY: as above
        unsafe { callback(WINDOW, 1) };
    }
}

/// The game resizing or moving its window changes nothing here, but it must
/// hear the real size again afterwards.
#[no_mangle]
pub extern "C" fn glfwSetWindowSize() {
    UNTOLD.store(true, SeqCst);
}

#[no_mangle]
pub extern "C" fn glfwSetWindowMonitor() {
    UNTOLD.store(true, SeqCst);
}

/// The Rusting mod's word to the app, under numbers GLFW does not use.
#[no_mangle]
pub extern "C" fn glfwSetWindowAttrib(_window: usize, attribute: c_int, value: c_int) {
    match attribute {
        0x5255_0001 => OWN_MENU.store(value != 0, SeqCst),
        0x5255_0002 => KEYBOARD.store(true, SeqCst),
        0x5255_0003 => USABLE.store(value != 0, SeqCst),
        0x5255_0004 => SCALE.store(value.clamp(0, 255) as u8, SeqCst),
        _ => {}
    }
}

fn deliver() {
    if UNTOLD.swap(false, SeqCst) | surface::RESIZED.swap(false, SeqCst) {
        announce();
    }
    for input in surface::take() {
        match input {
            Input::Touch { x, y, down } => touched(x, y, down),
            Input::Key { key: code, down } => key(code, down),
            Input::Char(code) => typed(code),
        }
    }
    resting();
    if WARPED.swap(false, SeqCst) && !GRABBED.load(SeqCst) {
        let (x, y) = mouse().cursor;
        moved(x, y);
    }
}

#[no_mangle]
pub extern "C" fn glfwPollEvents() {
    deliver();
}

#[no_mangle]
pub extern "C" fn glfwWaitEvents() {
    glfwWaitEventsTimeout(0.05);
}

#[no_mangle]
pub extern "C" fn glfwWaitEventsTimeout(seconds: f64) {
    std::thread::sleep(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 0.05)));
    deliver();
}

#[no_mangle]
pub extern "C" fn glfwGetInputMode(_window: usize, mode: c_int) -> c_int {
    match mode {
        // the cursor: disabled or normal
        0x33001 if GRABBED.load(SeqCst) => 0x34003,
        0x33001 => 0x34001,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn glfwSetInputMode(_window: usize, mode: c_int, value: c_int) {
    if mode != 0x33001 {
        return;
    }
    let grab = value == 0x34003;
    if GRABBED.swap(grab, SeqCst) != grab {
        // a finger that was down across the change lets go of what it held
        let held = mouse().finger.take().and_then(|f| f.holds);
        if let Some(which) = held {
            button(which, false);
        }
    }
}

#[no_mangle]
pub extern "C" fn glfwGetKeyScancode(key: c_int) -> c_int {
    key
}

#[no_mangle]
pub extern "C" fn glfwGetKey(_window: usize, code: c_int) -> c_int {
    let state = usize::try_from(code).ok().and_then(|i| KEYS.get(i));
    c_int::from(state.is_some_and(|s| s.load(SeqCst)))
}

#[no_mangle]
pub extern "C" fn glfwGetMouseButton(_window: usize, which: c_int) -> c_int {
    let state = usize::try_from(which).ok().and_then(|i| mouse().buttons.get(i).copied());
    c_int::from(state == Some(true))
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetCursorPos(_window: usize, x: *mut f64, y: *mut f64) {
    let cursor = mouse().cursor;
    put(x, cursor.0);
    put(y, cursor.1);
}

#[no_mangle]
pub extern "C" fn glfwSetCursorPos(_window: usize, x: f64, y: f64) {
    mouse().cursor = (x, y);
    // a controller moves the pointer this way, and the game only hears callbacks
    WARPED.store(true, SeqCst);
}

static WARPED: AtomicBool = AtomicBool::new(false);

/// GLFW's `GLFWgamepadstate`.
#[repr(C)]
pub struct GamepadState {
    buttons: [u8; 15],
    axes: [f32; 6],
}

#[no_mangle]
pub extern "C" fn glfwJoystickPresent(stick: c_int) -> c_int {
    c_int::from(stick == 0 && surface::pad().is_some())
}

#[no_mangle]
pub extern "C" fn glfwJoystickIsGamepad(stick: c_int) -> c_int {
    glfwJoystickPresent(stick)
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetGamepadState(stick: c_int, state: *mut GamepadState) -> c_int {
    let Some(pad) = surface::pad().filter(|_| stick == 0 && !state.is_null()) else { return 0 };
    let buttons = std::array::from_fn(|i| u8::from(pad.buttons & 1 << i != 0));
    // SAFETY: the caller's structure, checked for null above
    unsafe { state.write(GamepadState { buttons, axes: pad.axes }) };
    1
}

#[no_mangle]
pub extern "C" fn glfwCreateCursor(_image: Handle, _x: c_int, _y: c_int) -> usize {
    3
}

#[no_mangle]
pub extern "C" fn glfwCreateStandardCursor(_shape: c_int) -> usize {
    3
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetJoystickAxes(_stick: c_int, count: *mut c_int) -> *const f32 {
    put(count, 0);
    std::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetJoystickButtons(_stick: c_int, count: *mut c_int) -> *const u8 {
    put(count, 0);
    std::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn glfwGetJoystickHats(_stick: c_int, count: *mut c_int) -> *const u8 {
    put(count, 0);
    std::ptr::null()
}

#[no_mangle]
pub extern "C" fn glfwGetClipboardString(_window: usize) -> *const c_char {
    c"".as_ptr()
}

#[no_mangle]
pub extern "C" fn glfwGetTime() -> f64 {
    clock() + f64::from_bits(TIME_SHIFT.load(SeqCst) as u64)
}

#[no_mangle]
pub extern "C" fn glfwSetTime(time: f64) {
    TIME_SHIFT.store((time - clock()).to_bits() as i64, SeqCst);
}

#[no_mangle]
pub extern "C" fn glfwGetTimerValue() -> u64 {
    (clock() * 1e9) as u64
}

#[no_mangle]
pub extern "C" fn glfwGetTimerFrequency() -> u64 {
    1_000_000_000
}
