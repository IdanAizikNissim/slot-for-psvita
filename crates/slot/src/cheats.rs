//! Game menu > Cheats, after the Android port: the game's cheat files
//! (slot-cheats), each cheat turned on or off. What is on is kept for the
//! game (Cheats/<system>/<game>.cht) and applied again at its next start.
//! Only cheats the running core can apply are offered. Off unless slot is
//! built with the `cheats` feature (the PS Vita).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use slot_cheats::{Cheat, Source};
use slot_store::{Core, Platform};

use crate::networks::Line;

/// The longest cheat name shown; longer ones end in "…".
const NAME_CHARS: usize = 44;

pub const FILE_LABEL: &str = "Cheat File";
pub const ALL_OFF_LABEL: &str = "All Cheats Off";

/// The cheats of the game being played.
#[derive(Default)]
pub struct GameCheats {
    /// Where its cheats turned on are kept: None without a game, or while
    /// cheats are off (link play).
    file: Option<PathBuf>,
    core: Core,
    platform: Platform,
    on: Vec<Cheat>,
    /// Its cheat files, with only the cheats the core can apply.
    sources: Vec<Source>,
    found: Option<Receiver<Vec<Source>>>,
    /// Codes waiting for the session to hand them to the core.
    pending: Option<Vec<String>>,
}

/// The Cheats page: which cheat file is shown, and the row picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheatPage {
    pub source: usize,
    pub row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheatRow {
    /// Which of the game's cheat files is shown (Codes, Game Genie...).
    File,
    Cheat(usize),
    /// Every cheat of the game off, from whichever file (also one kept on
    /// whose file is gone). Shown last while any is on.
    AllOff,
}

fn short(desc: &str) -> String {
    if desc.chars().count() <= NAME_CHARS {
        return desc.to_string();
    }
    let cut: String = desc.chars().take(NAME_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

impl GameCheats {
    /// A game started: the cheats kept for it go to the core at once, and
    /// its cheat files are looked up off the main thread (the ROM's
    /// checksum may have to be read first).
    pub fn start(root: &Path, platform: Platform, core: Core, rom: &Path, stem: &str) -> Self {
        let file = slot_cheats::saved_path(root, platform, stem);
        let on = slot_cheats::read_saved(&file);
        let (tx, rx) = channel();
        let (root, rom, stem) = (root.to_path_buf(), rom.to_path_buf(), stem.to_string());
        let spawned = std::thread::Builder::new()
            .name("slot-cheats".into())
            .spawn(move || {
                let crc = crate::art::rom::cached_crc(&root, &rom).ok();
                let mut sources = slot_cheats::lookup(platform, crc, &stem);
                match slot_cheats::custom(&root, platform, &stem) {
                    Some(Ok(mine)) => sources.insert(0, mine),
                    Some(Err(())) => {
                        eprintln!("slot: cheats: CustomCheats has no cheats for {stem}")
                    }
                    None => {}
                }
                let _ = tx.send(slot_cheats::for_core(sources, core, platform));
            });
        if let Err(e) = &spawned {
            eprintln!("slot: cheats: lookup thread: {e}");
        }
        let mut game = GameCheats {
            file: Some(file),
            core,
            platform,
            on,
            sources: Vec::new(),
            found: spawned.ok().map(|_| rx),
            pending: None,
        };
        if !game.on.is_empty() {
            game.send();
        }
        game
    }

    /// Picks up the lookup's answer.
    pub fn poll(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        match found.try_recv() {
            Ok(sources) => {
                let count: usize = sources.iter().map(|s| s.cheats.len()).sum();
                eprintln!(
                    "slot: cheats: {count} for {:?} in {} files",
                    self.core,
                    sources.len()
                );
                self.sources = sources;
                self.found = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.found = None,
        }
    }

    /// Whether the game menu offers Cheats.
    pub fn offered(&self) -> bool {
        self.file.is_some() && !self.sources.is_empty()
    }

    /// The cheats on that the core applies.
    pub fn applied(&self) -> usize {
        self.codes().len()
    }

    fn codes(&self) -> Vec<String> {
        self.on
            .iter()
            .filter(|c| slot_cheats::applies(self.core, self.platform, &c.code))
            .map(|c| c.code.clone())
            .collect()
    }

    fn send(&mut self) {
        self.pending = Some(self.codes());
    }

    pub fn take_pending(&mut self) -> Option<Vec<String>> {
        self.pending.take()
    }

    /// Link play began: every cheat off in the core, and no Cheats page.
    /// The cheats stay kept for the game's next start.
    pub fn suspend(&mut self) {
        if self.file.take().is_some() && !self.on.is_empty() {
            self.pending = Some(Vec::new());
        }
    }

    fn is_on(&self, cheat: &Cheat) -> bool {
        self.on.iter().any(|c| c.code == cheat.code)
    }

    /// The page as it opens: on the file holding a cheat already on.
    pub fn first_page(&self) -> CheatPage {
        let source = self
            .sources
            .iter()
            .position(|s| s.cheats.iter().any(|c| self.is_on(c)))
            .unwrap_or(0);
        CheatPage { source, row: 0 }
    }

    pub fn rows(&self, page: CheatPage) -> Vec<CheatRow> {
        let mut rows = Vec::new();
        if self.sources.len() > 1 {
            rows.push(CheatRow::File);
        }
        if let Some(source) = self.sources.get(page.source) {
            rows.extend((0..source.cheats.len()).map(CheatRow::Cheat));
        }
        if !self.on.is_empty() {
            rows.push(CheatRow::AllOff);
        }
        rows
    }

    /// The page's lines. Only those in `shown` (first, count) get their
    /// words: a game can have hundreds of cheats, and every line's words
    /// become textures; the rest share a blank one and are not drawn.
    pub fn lines(&self, page: CheatPage, shown: (usize, usize)) -> Vec<Line> {
        let Some(source) = self.sources.get(page.source) else {
            return Vec::new();
        };
        let (first, count) = shown;
        self.rows(page)
            .into_iter()
            .enumerate()
            .map(|(at, row)| match row {
                _ if at < first || at >= first + count => Line::plain(" ", None),
                CheatRow::File => Line::plain(FILE_LABEL, Some(source.label.clone())),
                CheatRow::AllOff => Line::plain(ALL_OFF_LABEL, None),
                CheatRow::Cheat(i) => {
                    let cheat = &source.cheats[i];
                    let value = match self.is_on(cheat) {
                        true => "On",
                        false => "Off",
                    };
                    Line::plain(&short(&cheat.desc), Some(value.to_string()))
                }
            })
            .collect()
    }

    /// The next or previous cheat file, from its top.
    pub fn switch(&self, page: CheatPage, forward: bool) -> CheatPage {
        let n = self.sources.len().max(1);
        let source = match forward {
            true => (page.source + 1) % n,
            false => (page.source + n - 1) % n,
        };
        CheatPage { source, row: 0 }
    }

    /// Turns the picked cheat on or off (or every one off, on All Cheats
    /// Off), keeps the change for the game and hands the cheats to the core.
    pub fn toggle(&mut self, page: CheatPage) -> std::io::Result<()> {
        let mut on = self.on.clone();
        match self.rows(page).get(page.row).copied() {
            Some(CheatRow::Cheat(i)) => {
                let Some(cheat) = self.sources.get(page.source).map(|s| s.cheats[i].clone()) else {
                    return Ok(());
                };
                match on.iter().position(|c| c.code == cheat.code) {
                    Some(at) => {
                        on.remove(at);
                    }
                    None => on.push(cheat),
                }
            }
            Some(CheatRow::AllOff) => on.clear(),
            Some(CheatRow::File) | None => return Ok(()),
        }
        if let Some(file) = &self.file {
            slot_cheats::write_saved(file, &on)?;
        }
        self.on = on;
        self.send();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(dir: &Path) -> GameCheats {
        GameCheats {
            file: Some(slot_cheats::saved_path(dir, Platform::Gb, "Game")),
            core: Core::Gambatte,
            platform: Platform::Gb,
            sources: vec![
                Source {
                    label: "Codes".into(),
                    cheats: vec![Cheat {
                        desc: "Infinite Lives".into(),
                        code: "010963C1".into(),
                    }],
                },
                Source {
                    label: "Game Genie".into(),
                    cheats: vec![
                        Cheat {
                            desc: "Start on level 5".into(),
                            code: "054-3BB-E6E".into(),
                        },
                        Cheat {
                            desc: "x".repeat(80),
                            code: "00A-17B-C49".into(),
                        },
                    ],
                },
            ],
            ..GameCheats::default()
        }
    }

    #[test]
    fn turning_a_cheat_on_keeps_it_and_sends_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = game(dir.path());
        let page = g.switch(g.first_page(), true);
        assert_eq!(g.rows(page)[0], CheatRow::File);
        g.toggle(CheatPage { row: 1, ..page }).unwrap();
        assert_eq!(g.take_pending(), Some(vec!["054-3BB-E6E".to_string()]));
        let all = (0, usize::MAX / 2);
        assert_eq!(g.lines(page, all)[1].value.as_deref(), Some("On"));
        assert!(g.lines(page, all)[2].label.ends_with('…'));
        let window = g.lines(page, (1, 1));
        assert_eq!(window.len(), 4);
        assert_eq!(window[0].label, " ");
        assert_eq!(window[1].value.as_deref(), Some("On"));
        assert_eq!(window[2].label, " ");
        assert_eq!(
            g.first_page().source,
            1,
            "opens on the file with a cheat on"
        );
        assert_eq!(g.rows(page).last(), Some(&CheatRow::AllOff));
        let kept =
            slot_cheats::read_saved(&slot_cheats::saved_path(dir.path(), Platform::Gb, "Game"));
        assert_eq!(kept.len(), 1);
        g.toggle(CheatPage { row: 1, ..page }).unwrap();
        assert_eq!(g.take_pending(), Some(Vec::new()));
        assert!(!slot_cheats::saved_path(dir.path(), Platform::Gb, "Game").exists());
    }

    #[test]
    fn all_off_clears_even_a_cheat_whose_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = game(dir.path());
        g.on = vec![Cheat {
            desc: "from a file since removed".into(),
            code: "01FF11C2".into(),
        }];
        let page = g.first_page();
        let rows = g.rows(page);
        assert_eq!(rows.last(), Some(&CheatRow::AllOff));
        g.toggle(CheatPage {
            row: rows.len() - 1,
            ..page
        })
        .unwrap();
        assert_eq!(g.take_pending(), Some(Vec::new()));
        assert!(!g.rows(page).contains(&CheatRow::AllOff));
    }

    #[test]
    fn link_play_turns_the_cheats_off_and_hides_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = game(dir.path());
        g.toggle(CheatPage { source: 0, row: 1 }).unwrap();
        g.take_pending();
        assert!(g.offered());
        g.suspend();
        assert!(!g.offered());
        assert_eq!(g.take_pending(), Some(Vec::new()));
    }

    #[test]
    fn saved_cheats_go_to_the_core_as_the_game_starts() {
        let dir = tempfile::tempdir().unwrap();
        let path = slot_cheats::saved_path(dir.path(), Platform::Gb, "Game");
        let cheats = [
            Cheat {
                desc: "a".into(),
                code: "010963C1".into(),
            },
            Cheat {
                desc: "a GBA code mGBA would take".into(),
                code: "320375D4+0000".into(),
            },
        ];
        slot_cheats::write_saved(&path, &cheats).unwrap();
        let rom = dir.path().join("Game.gb");
        std::fs::write(&rom, [0u8; 64]).unwrap();
        let mut g = GameCheats::start(dir.path(), Platform::Gb, Core::Gambatte, &rom, "Game");
        assert_eq!(g.take_pending(), Some(vec!["010963C1".to_string()]));
        assert_eq!(g.applied(), 1);
    }
}
