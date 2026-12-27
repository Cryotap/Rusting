//! A Rust mod that shows the matching Nether coordinates on the HUD.
//! The layout of `State` must match `rusting_core::plugin::ModState`.

#[repr(C)]
pub struct State {
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    fps: i32,
}

#[no_mangle]
pub extern "C" fn rusting_mod_abi() -> u32 {
    1
}

/// Writes one line of UTF-8 into `out` and returns its length.
///
/// # Safety
/// `state` must be valid and `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn rusting_mod_hud(state: *const State, out: *mut u8, cap: usize) -> usize {
    let s = &*state;
    let line = format!("Nether {} {}", (s.x / 8.0).floor(), (s.z / 8.0).floor());
    let n = line.len().min(cap);
    std::ptr::copy_nonoverlapping(line.as_ptr(), out, n);
    n
}
