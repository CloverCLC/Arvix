//! Embeds `assets/icon.ico` as the program's icon resource, so Explorer, the taskbar
//! and the window show it. The compiled resource is written directly; MSVC's
//! linker accepts `.res` files as input. gpui embeds the application manifest.
use std::{env, fs, path::PathBuf};

fn resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, language: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend([0xff, 0xff]);
    out.extend(kind.to_le_bytes());
    out.extend([0xff, 0xff]);
    out.extend(id.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(language.to_le_bytes());
    out.extend([0; 8]);
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let ico = fs::read("assets/icon.ico").expect("assets/icon.ico next to Cargo.toml");
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut res = Vec::new();
    resource(&mut res, 0, 0, 0, 0, &[]);
    let mut group = vec![0, 0, 1, 0];
    group.extend(count.to_le_bytes());
    for i in 0..count {
        let entry = &ico[6 + 16 * i as usize..22 + 16 * i as usize];
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        // RT_ICON, moveable and discardable.
        resource(
            &mut res,
            3,
            i + 1,
            0x1010,
            0x0804,
            &ico[offset..offset + size],
        );
        group.extend(&entry[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    // RT_GROUP_ICON; Windows shows the first group as the program's icon.
    resource(&mut res, 14, 1, 0x1030, 0x0804, &group);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("arvix.res");
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
