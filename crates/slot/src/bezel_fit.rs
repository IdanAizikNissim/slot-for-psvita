//! Bezels fitted to the whole panel (App::fit_bezels_to_panel, used by the
//! PS Vita): what to make, and a worker that makes it off the render thread.
//! The images are kept on the card (slot_ui::kept_image), so a game started
//! again shows its bezel straight away.

use std::path::PathBuf;
use std::sync::mpsc;

use slot_ui::BezelArt;

#[derive(Clone, Debug, PartialEq)]
pub enum FittedArt {
    /// The bundled Game Boy / Game Boy Color shell art.
    Default { colour: bool, art: BezelArt },
    /// A generated Game Boy Advance frame in this shell colour.
    GbaFrame([u8; 3]),
    /// The player's own bezel file.
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FittedBezel {
    pub art: FittedArt,
    /// The image size: the whole canvas.
    pub canvas: (u32, u32),
    /// The console's picture on the canvas, where the hole goes.
    pub picture: [f32; 4],
}

impl FittedBezel {
    /// The bezel image (straight RGBA, canvas-sized), or None when it cannot
    /// be made (a broken file), which leaves the bars black.
    pub fn make(&self) -> Option<Vec<u8>> {
        match &self.art {
            FittedArt::Default { colour, art } => {
                slot_ui::fitted_default_bezel(*colour, *art, self.canvas, self.picture)
            }
            FittedArt::GbaFrame(shell) => slot_ui::gba_frame(self.canvas, self.picture, *shell),
            FittedArt::File(path) => slot_ui::fitted_file_bezel(path, self.canvas, self.picture),
        }
    }
}

/// One worker making the newest asked-for bezel; asks it has not started on
/// yet are dropped when a newer one comes in.
pub struct BezelLoader {
    ask: mpsc::Sender<FittedBezel>,
    made: mpsc::Receiver<(FittedBezel, Option<Vec<u8>>)>,
}

impl BezelLoader {
    pub fn new() -> BezelLoader {
        let (ask, asks) = mpsc::channel::<FittedBezel>();
        let (done, made) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("slot-bezel".into())
            .spawn(move || {
                while let Ok(mut want) = asks.recv() {
                    while let Ok(newer) = asks.try_recv() {
                        want = newer;
                    }
                    let began = std::time::Instant::now();
                    let rgba = want.make();
                    eprintln!(
                        "slot: bezel: {} in {} ms",
                        match &want.art {
                            FittedArt::Default { .. } => "fitted art",
                            FittedArt::GbaFrame(_) => "GBA frame",
                            FittedArt::File(_) => "fitted file",
                        },
                        began.elapsed().as_millis()
                    );
                    if done.send((want, rgba)).is_err() {
                        return;
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("slot: bezel worker did not start: {e}");
        }
        BezelLoader { ask, made }
    }

    pub fn request(&self, want: FittedBezel) {
        let _ = self.ask.send(want);
    }

    /// The newest finished bezel, if any came in since the last call.
    pub fn take(&self) -> Option<(FittedBezel, Option<Vec<u8>>)> {
        let mut newest = None;
        while let Ok(made) = self.made.try_recv() {
            newest = Some(made);
        }
        newest
    }
}

impl Default for BezelLoader {
    fn default() -> Self {
        BezelLoader::new()
    }
}
