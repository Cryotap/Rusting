//! Gives the Windows program its icon. The linker takes a compiled resource
//! file, which is simple enough to write here without a resource compiler.

use std::path::PathBuf;

const ICON: &str = "../../assets/rusting.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let ico = std::fs::read(ICON).expect("the icon is part of the repository");
    let out = PathBuf::from(var("OUT_DIR")).join("rusting.res");
    std::fs::write(&out, resources(&ico)).expect("cannot write the icon resource");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// One entry of a .res file, with a numbered type and name.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    let size = if kind == 0 { 0 } else { data.len() as u32 };
    out.extend(size.to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for value in [0xffff, kind, 0xffff, name] {
        out.extend(u16::to_le_bytes(value));
    }
    let (flags, language): (u16, u16) = if kind == 0 { (0, 0) } else { (0x1030, 0x0409) };
    out.extend(0u32.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(language.to_le_bytes());
    out.extend([0; 8]);
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(4) * 4, 0);
}

/// An .ico file as Windows stores it inside a program: each picture on its
/// own, and a directory naming them.
fn resources(ico: &[u8]) -> Vec<u8> {
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| usize::from(word(at)) | usize::from(word(at + 2)) << 16;
    let count = word(4);
    let mut out = Vec::new();
    entry(&mut out, 0, 0, &[]);
    let mut directory = ico[..6].to_vec();
    for i in 0..count {
        let at = 6 + usize::from(i) * 16;
        let (size, offset) = (long(at + 8), long(at + 12));
        entry(&mut out, 3, i + 1, &ico[offset..offset + size]);
        directory.extend_from_slice(&ico[at..at + 12]);
        directory.extend((i + 1).to_le_bytes());
    }
    entry(&mut out, 14, 1, &directory);
    out
}
