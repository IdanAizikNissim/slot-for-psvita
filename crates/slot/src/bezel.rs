use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use slot_store::Platform;

pub const BEZELS: &str = "System/bezels";
pub const GAME_BEZELS: &str = "Bezels";

static LAZY: AtomicBool = AtomicBool::new(false);
/// How old a lazy listing may get before a background refresh.
const RELIST: Duration = Duration::from_secs(3);

/// List Bezels/ off the main thread, as wallpaper::list_lazily does for
/// Wallpapers/: the bezel rows and the game's bezel ask for the listing
/// every frame, and on the PS Vita each listing reaches the memory card
/// (about 3 ms a time, twice a frame in a game). Lazily, `list` answers with
/// the last listing and refreshes it in the background when it is older
/// than RELIST.
pub fn list_lazily() {
    LAZY.store(true, Ordering::Relaxed);
}

struct Listing {
    root: PathBuf,
    platform: Platform,
    files: Vec<String>,
    at: Instant,
    refreshing: bool,
}

static LISTINGS: Mutex<Vec<Listing>> = Mutex::new(Vec::new());

pub fn list(root: &Path, platform: Platform) -> Vec<String> {
    let platform = platform.hardware();
    if !LAZY.load(Ordering::Relaxed) {
        return list_now(root, platform);
    }
    let mut listings = LISTINGS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(l) = listings
        .iter_mut()
        .find(|l| l.root == root && l.platform == platform)
    else {
        let files = list_now(root, platform);
        listings.push(Listing {
            root: root.to_path_buf(),
            platform,
            files: files.clone(),
            at: Instant::now(),
            refreshing: false,
        });
        return files;
    };
    if l.at.elapsed() >= RELIST && !l.refreshing {
        l.refreshing = true;
        let root = root.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("slot-bezels".into())
            .spawn(move || {
                let files = list_now(&root, platform);
                let mut listings = LISTINGS.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(l) = listings
                    .iter_mut()
                    .find(|l| l.root == root && l.platform == platform)
                {
                    (l.files, l.at, l.refreshing) = (files, Instant::now(), false);
                }
            });
        if spawned.is_err() {
            l.refreshing = false;
        }
    }
    l.files.clone()
}

fn list_now(root: &Path, platform: Platform) -> Vec<String> {
    let dir = root.join(GAME_BEZELS).join(platform.dir_name());
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| !slot_store::is_hidden(p))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter_map(|p| Some(p.file_name()?.to_str()?.to_owned()))
        .collect();
    files.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    files
}

fn dims(path: &Path) -> Option<(u32, u32)> {
    if !path.extension()?.eq_ignore_ascii_case("png") {
        return None;
    }
    let (w, h) = path.file_stem()?.to_str()?.split_once('x')?;
    let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

pub fn pick(root: &Path, panel: (u32, u32)) -> Option<PathBuf> {
    let mut fits: Vec<((u32, u32), PathBuf)> = std::fs::read_dir(root.join(BEZELS))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| !slot_store::is_hidden(p))
        .filter_map(|p| Some((dims(&p)?, p)))
        .filter(|((w, h), _)| {
            u64::from(*w) * u64::from(panel.1) == u64::from(*h) * u64::from(panel.0)
        })
        .collect();
    fits.sort_by_key(|((w, _), p)| (w.abs_diff(panel.0), p.clone()));
    fits.into_iter().next().map(|(_, p)| p)
}
