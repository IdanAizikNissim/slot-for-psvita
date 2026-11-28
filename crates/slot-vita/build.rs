//! Embeds the Wi-Fi file server's web page (web/dist, built by `bun run
//! build` in web/) into the eboot, so a deploy of eboot.bin alone brings it.
//! web.rs copies it onto the card at boot when it changed.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn files(dir: &Path, under: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, under, out);
        } else if let Ok(rel) = path.strip_prefix(under) {
            out.push((rel.to_string_lossy().replace('\\', "/"), path));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dist = manifest.join("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut found = Vec::new();
    files(&dist, &dist, &mut found);
    found.sort();
    let targets_vita = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("vita");
    if targets_vita && found.is_empty() {
        println!(
            "cargo:warning=web/dist is missing (run `bun run build` in web/): the Wi-Fi file server will have no page"
        );
    }
    // FNV-1a over names and contents: the card copy is replaced when it changes.
    let mut stamp: u64 = 0xcbf29ce484222325;
    let mut source = String::from("pub const WEB_FILES: &[(&str, &[u8])] = &[\n");
    for (name, path) in &found {
        let bytes = std::fs::read(path).unwrap_or_default();
        for b in name.bytes().chain([0]).chain(bytes.iter().copied()) {
            stamp = (stamp ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
        let _ = writeln!(
            source,
            "    ({name:?}, include_bytes!({:?})),",
            path.display().to_string()
        );
    }
    source.push_str("];\n");
    let _ = writeln!(source, "pub const WEB_STAMP: &str = \"{stamp:016x}\";");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("web_files.rs");
    std::fs::write(out, source).unwrap();
}
