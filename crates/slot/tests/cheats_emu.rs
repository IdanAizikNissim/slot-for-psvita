//! Cheats reach the core through the emulator worker, even when they are
//! sent before the game has loaded.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slot::audio::{AudioSink, StubSink};
use slot::emu::{CoreState, EmuHandle};
use slot_retro::{AvInfo, ButtonMask, CoreError, MockCore, RetroCore};

/// Each set_cheats call: whether the game was loaded, and the codes.
type Heard = Arc<Mutex<Vec<(bool, Vec<String>)>>>;

struct CheatCore {
    inner: MockCore,
    loaded: bool,
    heard: Heard,
}

impl RetroCore for CheatCore {
    fn load(&mut self, rom: &Path) -> Result<(), CoreError> {
        std::thread::sleep(Duration::from_millis(50));
        self.loaded = true;
        self.inner.load(rom)
    }
    fn run_frame(&mut self, input: ButtonMask) {
        self.inner.run_frame(input);
    }
    fn set_cheats(&mut self, codes: &[String]) {
        let heard = (self.loaded, codes.to_vec());
        self.heard.lock().expect("the cheat log").push(heard);
    }
    fn video_xrgb8888(&self) -> &[u8] {
        self.inner.video_xrgb8888()
    }
    fn take_audio(&mut self) -> Vec<i16> {
        self.inner.take_audio()
    }
    fn serialize(&mut self) -> Result<Vec<u8>, CoreError> {
        self.inner.serialize()
    }
    fn unserialize(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.inner.unserialize(data)
    }
    fn save_ram(&self) -> Option<Vec<u8>> {
        self.inner.save_ram()
    }
    fn load_save_ram(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.inner.load_save_ram(data)
    }
    fn av_info(&self) -> AvInfo {
        self.inner.av_info()
    }
}

fn wait_for(cond: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

#[test]
fn cheats_sent_while_the_game_loads_reach_the_loaded_core() {
    let mut sink = StubSink::new();
    sink.open(32_768).expect("the stub refused to open");
    let heard = Heard::default();
    let core = Box::new(CheatCore {
        inner: MockCore::new(),
        loaded: false,
        heard: heard.clone(),
    });
    let emu = EmuHandle::spawn(core, PathBuf::from("mock"), sink.ring(), None, None);
    emu.set_cheats(vec!["010963C1".into(), "054-3BB-E6E".into()]);
    assert!(wait_for(|| emu.state() == CoreState::Ready));
    emu.set_cheats(Vec::new());
    assert!(wait_for(|| heard.lock().unwrap().len() == 2));
    let heard = heard.lock().unwrap().clone();
    assert_eq!(
        heard,
        vec![
            (true, vec!["010963C1".into(), "054-3BB-E6E".into()]),
            (true, Vec::new()),
        ]
    );
}
