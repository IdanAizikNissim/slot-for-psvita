//! The Wi-Fi file server's web page. slot serves it from
//! `<root>/System/web`; the eboot carries a copy (build.rs), written there at
//! boot whenever the page in the eboot differs from the card's.

use std::fs;
use std::path::Path;

use crate::ffi;

include!(concat!(env!("OUT_DIR"), "/web_files.rs"));

/// Names the page on the card; the server never serves dot files.
const STAMP: &str = ".slot-web";

pub fn install(root: &Path) {
    if WEB_FILES.is_empty() {
        return;
    }
    let dir = root.join("System").join("web");
    if fs::read_to_string(dir.join(STAMP)).is_ok_and(|s| s == WEB_STAMP) {
        return;
    }
    // Asset names change with every build: clear the old page first.
    let _ = fs::remove_dir_all(&dir);
    for (name, bytes) in WEB_FILES {
        let path = dir.join(name);
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&path, bytes));
        if let Err(e) = written {
            ffi::log(&format!("rust: web page {name}: {e}"));
            return;
        }
    }
    if let Err(e) = fs::write(dir.join(STAMP), WEB_STAMP) {
        ffi::log(&format!("rust: web page stamp: {e}"));
    }
    ffi::log(&format!(
        "rust: web page installed ({} files)",
        WEB_FILES.len()
    ));
}
