//! The surface Android gives the app, and what the player does on it.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::Mutex;

type Handle = *mut c_void;

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle;
    fn ANativeWindow_getWidth(window: Handle) -> c_int;
    fn ANativeWindow_getHeight(window: Handle) -> c_int;
}

static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// Something the player did, kept until the game next asks. A queue, so that a
/// tap shorter than one slow frame is not lost.
pub enum Input {
    /// The finger on the game itself: down or still moving, or lifted.
    Touch { x: f64, y: f64, down: bool },
    /// One of the buttons drawn over the game, by GLFW's key number.
    Key { key: c_int, down: bool },
    /// A character from the keyboard.
    Char(u32),
}

static INPUT: Mutex<Vec<Input>> = Mutex::new(Vec::new());
/// Whether the game has taken the pointer, which means a world is being played.
pub static GRABBED: AtomicBool = AtomicBool::new(false);
/// Whether the Rusting menu is up, and whether one of its boxes was tapped.
pub static OWN_MENU: AtomicBool = AtomicBool::new(false);
pub static KEYBOARD: AtomicBool = AtomicBool::new(false);
/// Whether holding the screen should use what is held, not break.
pub static USABLE: AtomicBool = AtomicBool::new(false);
/// The game's interface scale, for the app to find the hotbar; 0 if not told.
pub static SCALE: AtomicU8 = AtomicU8::new(0);
/// Whether anything has been drawn yet.
pub static SHOWN: AtomicBool = AtomicBool::new(false);

fn queue() -> std::sync::MutexGuard<'static, Vec<Input>> {
    INPUT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn push(input: Input) {
    let mut waiting = queue();
    // nothing is reading while the game loads
    if waiting.len() < 512 {
        waiting.push(input);
    }
}

pub fn take() -> Vec<Input> {
    std::mem::take(&mut *queue())
}

/// A controller as it is now: GLFW's button numbers as bits, then its axes.
#[derive(Clone, Copy)]
pub struct Pad {
    pub buttons: u16,
    pub axes: [f32; 6],
}

/// None while no controller is connected.
pub static PAD: Mutex<Option<Pad>> = Mutex::new(None);

pub fn pad() -> Option<Pad> {
    *PAD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The surface changed size, so the game must be told again.
pub static RESIZED: AtomicBool = AtomicBool::new(false);
/// Screen pixels per game pixel, as the bits of an `f32`.
static STRETCH: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// How much further the finger moved on the glass than in the game's pixels.
pub fn stretch() -> f64 {
    f32::from_bits(STRETCH.load(SeqCst)).into()
}

pub fn attach(env: Handle, surface: Handle, stretch: f32) {
    STRETCH.store(stretch.clamp(1.0, 4.0).to_bits(), SeqCst);
    RESIZED.store(true, SeqCst);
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
