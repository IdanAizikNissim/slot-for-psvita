//! RetroAchievements' faces, built off the render thread: the Achievements
//! page's rows (reading a badge and laying out its words took ~45 ms a row
//! on a PS Vita, so a page turn stalled a frame for ~250 ms) and the
//! banners. The render thread only uploads what comes back.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use slot_ui::{BadgeRgba, UndoFace};

use crate::achievements::{Banner, ListRow};

/// A row face's key: achievement, earned, has a badge.
pub type RowKey = (u32, bool, bool);

pub fn row_key(row: &ListRow) -> RowKey {
    (row.id, row.earned, row.badge.is_some())
}

pub fn row_face(row: &ListRow, width: u32) -> UndoFace {
    let badge = row.badge.as_deref().and_then(slot_ui::decode_png);
    slot_ui::achievement_row(
        badge
            .as_ref()
            .map(|(rgba, w, h)| BadgeRgba { rgba, w: *w, h: *h }),
        &row.title,
        &row.description,
        row.points,
        row.earned,
        width,
    )
}

pub fn banner_face(banner: &Banner) -> UndoFace {
    let badge = banner.badge.as_deref().and_then(slot_ui::decode_png);
    slot_ui::achievement_banner(
        badge
            .as_ref()
            .map(|(rgba, w, h)| BadgeRgba { rgba, w: *w, h: *h }),
        &banner.title,
        &banner.detail,
    )
}

enum Job {
    Row(RowKey, ListRow, u32),
    Highlight(u32),
    Banner(Banner),
}

pub enum Built {
    /// A row's face, or None when it was no longer wanted by its turn.
    Row(RowKey, Option<UndoFace>),
    Highlight(UndoFace),
    Banner(Banner, UndoFace),
}

/// One worker thread, first come first built. Rows the page has moved
/// away from are skipped rather than built.
pub struct RaFaceWorker {
    jobs: Sender<Job>,
    built: Receiver<Built>,
    wanted: Arc<Mutex<HashSet<RowKey>>>,
}

impl RaFaceWorker {
    pub fn spawn() -> Option<Self> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, built) = mpsc::channel();
        let wanted = Arc::new(Mutex::new(HashSet::new()));
        let theirs = wanted.clone();
        let spawned = std::thread::Builder::new()
            .name("slot-ra-faces".into())
            .spawn(move || {
                for job in inbox {
                    let done = match job {
                        Job::Row(key, row, width) => {
                            let still = theirs.lock().is_ok_and(|w| w.contains(&key));
                            Built::Row(key, still.then(|| row_face(&row, width)))
                        }
                        Job::Highlight(width) => {
                            Built::Highlight(slot_ui::achievement_highlight(width))
                        }
                        Job::Banner(banner) => {
                            let face = banner_face(&banner);
                            Built::Banner(banner, face)
                        }
                    };
                    if outbox.send(done).is_err() {
                        return;
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("slot: achievements: face worker failed to start: {e}");
            return None;
        }
        Some(Self {
            jobs,
            built,
            wanted,
        })
    }

    /// The rows still worth building.
    pub fn want(&self, keys: &HashSet<RowKey>) {
        if let Ok(mut wanted) = self.wanted.lock() {
            wanted.clone_from(keys);
        }
    }

    pub fn row(&self, row: &ListRow, width: u32) {
        let _ = self.jobs.send(Job::Row(row_key(row), row.clone(), width));
    }

    pub fn highlight(&self, width: u32) {
        let _ = self.jobs.send(Job::Highlight(width));
    }

    pub fn banner(&self, banner: &Banner) {
        let _ = self.jobs.send(Job::Banner(banner.clone()));
    }

    pub fn take(&self) -> Option<Built> {
        self.built.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn row(id: u32) -> ListRow {
        ListRow {
            id,
            title: format!("Row {id}"),
            description: "Something to do".into(),
            points: 5,
            badge: None,
            earned: false,
        }
    }

    fn next(worker: &RaFaceWorker) -> Built {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(built) = worker.take() {
                return built;
            }
            assert!(Instant::now() < deadline, "the worker answered");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn wanted_rows_are_built_and_the_rest_skipped() {
        let worker = RaFaceWorker::spawn().unwrap();
        worker.want(&HashSet::from([row_key(&row(1))]));
        worker.row(&row(1), 300);
        worker.row(&row(2), 300);
        match next(&worker) {
            Built::Row(key, Some(face)) => {
                assert_eq!(key, row_key(&row(1)));
                assert_eq!(face.w, 300);
            }
            _ => panic!("row 1 built"),
        }
        assert!(matches!(next(&worker), Built::Row(key, None) if key == row_key(&row(2))));
    }

    #[test]
    fn banners_and_the_highlight_come_back() {
        let worker = RaFaceWorker::spawn().unwrap();
        worker.highlight(200);
        let banner = Banner {
            title: "Game".into(),
            detail: "You have 1 of 2 achievements unlocked".into(),
            badge: None,
        };
        worker.banner(&banner);
        assert!(matches!(next(&worker), Built::Highlight(face) if face.w == 200));
        assert!(matches!(next(&worker), Built::Banner(b, _) if b == banner));
    }
}
