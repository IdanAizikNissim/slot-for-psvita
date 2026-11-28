<p align="center"><img src="platform/vita/sce_sys/livearea/contents/bg.png" alt="slot. on a wooden shelf, the PS Vita LiveArea" width="100%"></p>

# slot. for PS Vita

**A cartridge-first playshell for the PlayStation Vita.**

An unofficial PS Vita port of [slot.](https://slot-cfw.fyi/). Your Game Boy, Game Boy Color and Game Boy Advance games appear as cartridges on a shelf: pick one, insert it and play.

**[Build it](#building)** · **[Original slot.](https://github.com/slot-cfw/slot)** · **[slot. for Android](https://github.com/Baggio94/slot-for-android)**

## About this port

slot. is a Rust frontend written for Anbernic's H700 handhelds. This port runs the same frontend on the Vita: the upstream crates are compiled for `armv7-sony-vita-newlibeabihf`, and a small Vita layer (`crates/slot-vita` plus a C++ shim in `platform/vita`) gives them a screen through vitaGL, the Vita's buttons, touch panels, audio, power, clock and network. The emulation cores are the ones upstream pins, linked into the app.

Upstream changes are kept small and opt-in, so this branch can follow slot.

## Highlights

- **Cartridges first.** Your library is a shelf of cartridges with their real labels, downloaded with **Fetch Missing Art**, plus slot.'s insertion and ejection animations.
- **Game Boy, Game Boy Color and Game Boy Advance.** Gambatte for GB/GBC; gpSP (with its ARM dynarec) and mGBA for GBA, chosen per game in the core picker.
- **Pick up where you left off.** Battery saves, save states with thumbnails, a resume point per game, rewind and fast-forward.
- **Built for the Vita screen.** The interface runs at the native 960×544. Game Boy and Game Boy Color games sit in their console's shell, fitted to the screen; GBA games fill the screen's height or show at a sharp 3×, inside a drawn GBA frame.
- **Copy games from your phone or computer.** **Tools → Gamebit** serves slot.'s web page over Wi-Fi: scan the QR code, then upload games, saves and art from a browser.
- **RomM.** Pair with your [RomM](https://romm.app) server (5.4 or later) and send games to the Vita from it.
- **Cheats.** In a game, tap the screen and choose **Cheats**: libretro-database's Game Genie, GameShark and Code Breaker codes for the game come built in. The ones you turn on stay on for that game.
- **RetroAchievements.** Sign in under **Tools → RetroAchievements** with the on-screen keyboard. Unlocks slide in as banners, the game menu lists the game's achievements with their badges, and unlocks earned without Wi-Fi are sent later (a small icon by the shelf clock shows while they go).
- **Uses the Vita's own settings.** The clock and time zone come from the system (in-game clocks such as Pokémon's follow it), and Wi-Fi is the connection you set up in the Vita's Settings.
- **Quick to start.** About four seconds to the shelf once its caches are warm.

<p align="center">
<img src=".github/resources/psvita/quick-menu.png" width="49%" alt="The slot. menu on the PS Vita">
<img src=".github/resources/psvita/fetch-art.png" width="49%" alt="Fetch Missing Art on the PS Vita">
</p>

## Getting Started

1. You need a PS Vita that runs homebrew ([HENkaku/Ensō](https://vita.hacks.guide/) or similar).
2. Run [ShaRKBR33D](https://github.com/Rinnegatamante/ShaRKBR33D) once. It extracts `libshacccg.suprx`, the shader compiler vitaGL needs.
3. [Build](#building) `slot.vpk` and install it with VitaShell.
4. Launch slot. once so it creates its folders, then copy your games into `ux0:data/slot/Games/GB`, `GBC` and `GBA`, with VitaShell or from a browser with **Tools → Gamebit**. A GBA BIOS (`gba_bios.bin`) is optional and goes in `ux0:data/slot/BIOS`.
5. Pick a cartridge, insert it and play. To give your carts their real labels, connect the Vita to Wi-Fi, tap the screen and choose **Tools → Fetch Missing Art**.

## Essential Controls

The Vita has no Menu button and no L2/R2, so the touch surfaces stand in for them.

| Button | Action |
|---|---|
| **○** | Insert a cartridge, confirm |
| **×** | Back |
| **L** / **R** (on the shelf) | Previous / next shelf |
| **START** (on the shelf) | Choose the core for a game |
| **SELECT** (on the shelf) | Cart Studio |
| Tap the **front screen** | slot. menu (on the shelf, tap the slot at the bottom; in a game: resume, states, achievements, cheats, settings, exit) |
| Hold the **rear touchpad, left half** | Rewind |
| Hold the **rear touchpad, right half** | Fast-forward |
| **SELECT + R** / **SELECT + L** | Save state / load state |
| **Left stick** | Moves like the D-pad |

In games, ○ is the Game Boy's A and × is its B, keeping their positions; L and R are the GBA's shoulder buttons. Shortcuts can be changed in **Controls**.

The shelf also follows your finger:

- **Swipe** to move along the shelf; a quick flick keeps it sliding, and a touch stops it.
- **Tap** a cart at the side to bring it to the middle; tap the middle cart, or **push it down**, to insert it.
- **Pull** a cart **up** to choose its core, or **hold** it to open Cart Studio.

**Gameplay → Touch Shelf** turns this off, and then a tap anywhere opens the menu again.

## Status

Tested on a PS Vita: booting to the shelf, all three cores, battery saves, save states, rewind, fast-forward, in-game clocks, moving a save between gpSP and mGBA, fetching labels over Wi-Fi, the shelf's touch gestures, Gamebit (browsing, uploading, renaming and deleting files from a computer), RomM 5.4 (pairing over HTTP and over HTTPS with a self-signed certificate, receiving games sent from RomM, and disconnecting), cheats on all three cores (Gambatte and mGBA for Game Boy, mGBA and gpSP for Game Boy Advance, including a Code Breaker master code on gpSP), and RetroAchievements (signing in, sets and badges prepared for the library, the start banner, the Achievements page, and tracking Game Boy and Game Boy Color games across relaunches and sleep).

RomM needs version 5.4 or later. If your server uses a self-signed certificate, turn on **Accept Self-Signed** before pairing; otherwise slot. reports that it can't reach the server. Games sent from RomM arrive as wrapped carts on their system's shelf, and slot. only fetches them when no game is running.

Cheats are found by the game's checksum (No-Intro dumps), else by its file name. Only the cheats the game's core can apply are listed: gpSP takes plain Code Breaker codes, so a game can list fewer cheats on gpSP than on mGBA. Your own cheats go in `ux0:data/slot/CustomCheats/<GB|GBC|GBA>/<game>.cht` (a RetroArch cheat file named like the ROM) and are listed first, as **My Cheats**; the ones turned on are kept in `Cheats/`. Not every game has cheats in libretro-database (Pokémon Blue for the USA and Europe has none).

Not ported yet: link cable and wireless play, and in-app updates. Their menu entries are hidden, along with settings for hardware the Vita does not have (lid, rumble, Bluetooth name, slot.-managed Wi-Fi). The Vita's own brightness setting is the brightest slot. goes; its **Brightness** only dims below it. The PlayStation TV is untested.

RetroAchievements runs in softcore: the service lists slot. as an unknown emulator (the **Warning: Unknown Emulator** entry at the top of each list), so hardcore unlocks are not available. Your password is sent once when you sign in and never stored; slot. keeps the login token under `Saves/RetroAchievements/`, and `Config/retroachievements.toml` holds only your username. Game Boy Advance games on the card are prepared in the background (their sets and badges, for playing offline); Game Boy and Game Boy Color games are fetched the first time you play them.

While Gamebit is open, a game is running or RomM pairing waits on your phone, slot. keeps the Vita from going to sleep. On the shelf and in menus, the Vita's own Power Save settings apply.

Known issues:

- gpSP crashed on a modified (scene) dump of Pokémon Emerald that mGBA runs fine; a clean dump has not been tried.
- mGBA is the more accurate GBA core but runs close to the Vita's CPU limit. If a game stutters or crackles, try gpSP.
- RetroAchievements: unlocking is covered by tests, but an achievement earned on a Vita has not been seen yet.

## Building

You need [VitaSDK](https://vitasdk.org) (see [vdpm](https://github.com/vitasdk/vdpm)), Rust with `rustup`, CMake, Ninja and [Bun](https://bun.sh) (for Gamebit's web page).

```sh
export VITASDK=/path/to/vitasdk
export PATH="$VITASDK/bin:$PATH"
vdpm install vitaGL          # brings vitaShaRK, libmathneon, taihen, SceShaccCgExt
rustup toolchain install "$(cat platform/vita/rust-nightly.txt)" --component rust-src

platform/vita/vitagl/build-vitagl.sh   # vitaGL with its shader cache (the package has none)
platform/vita/cores/build-cores.sh     # Gambatte, gpSP and mGBA at upstream's pins
(cd web && bun install --frozen-lockfile && bun run build)   # Gamebit's page, built into the app
cmake -S platform/vita -B build/vita -G Ninja
cmake --build build/vita               # -> build/vita/slot.vpk
```

The Rust code is built with the nightly pinned in `platform/vita/rust-nightly.txt` (`-Z build-std`), because the Vita target is tier 3. The host build and tests are unchanged: `cargo test --workspace` on macOS or Linux.

### Development loop

With [vitacompanion](https://github.com/devnoname120/vitacompanion) on the Vita (FTP on port 1337, commands on 1338), `platform/vita/scripts/vita.py` installs and runs builds over Wi-Fi:

```sh
export VITA_IP=<the Vita's address>
python3 platform/vita/scripts/vita.py install        # first install: build/vita/slot.vpk
python3 platform/vita/scripts/vita.py deploy         # replace eboot.bin and relaunch
python3 platform/vita/scripts/vita.py log            # ux0:data/slot/Logs/vita.log (slot.log for slot's own)
python3 platform/vita/scripts/vita.py press circle   # menu, rewind and ff press the touch stand-ins
python3 platform/vita/scripts/vita.py shot shot.png  # needs udcd_uvc and USB, see below
```

`shot` grabs a frame from [udcd_uvc](https://github.com/xerpi/vita-udcd-uvc), which shows the Vita as a USB webcam. Use the plain `udcd_uvc.skprx`: the `_lcd_off` and `_oled_off` builds turn the Vita's screen off while USB is connected. After a crash, fetch `ux0:data/psp2core-*.psp2dmp` and decode it with `platform/vita/scripts/crashdump.py`.

## How it works

- **Cores.** Each core is built as a static archive whose `retro_*` symbols are renamed (`gpsp_retro_run`, ...) so the three can be linked together. `dlopen`/`dlsym` stand-ins serve them to slot's unchanged libretro loader.
- **gpSP's dynarec.** It gets a VM memory block from the frontend. Because slot opens a core on one thread and runs it on another, every gpSP entry point opens and closes the JIT domain on the calling thread.
- **Graphics.** vitaGL is built with its shader cache, so slot's shaders compile once. Its memory pools are sized to what slot uses, leaving room for slot's threads.
- **Storage.** The Vita's card is slow, so backgrounds rescaled to 960×544, cartridge faces and the wallpaper listing are cached (`Cache/art`) instead of being rebuilt or re-read every boot or frame. Files are read whole, never a byte at a time.
- **RetroAchievements.** Each frame, the game's memory is copied into a short queue for a worker thread that runs rcheevos, and a second thread talks to RetroAchievements over HTTPS, so neither can slow the game. The Achievements page's rows are drawn on a worker as well.
- **Sleep.** Files opened before the Vita sleeps stop working after it wakes, so slot.'s logs are reopened on resume.

## Credits & License

Thanks to **[Brandon Kowalski](https://github.com/BrandonKowalski/slot)**, creator of the original [slot.](https://slot-cfw.fyi/), **[Markus](https://github.com/MarkusMaribu)** for its artwork, and **[Baggio94](https://github.com/Baggio94/slot-for-android)** for the Android port that showed slot. can travel. The port builds on [VitaSDK](https://vitasdk.org), [vitaGL](https://github.com/Rinnegatamante/vitaGL) and [ShaRKBR33D](https://github.com/Rinnegatamante/ShaRKBR33D) by Rinnegatamante, the [mGBA](https://github.com/libretro/mgba), [gpSP](https://github.com/libretro/gpsp) and [Gambatte](https://github.com/libretro/gambatte-libretro) cores, the cheat codes of [libretro-database](https://github.com/libretro/libretro-database) (CC BY-SA 4.0, packed with the Android port's tool), [rcheevos](https://github.com/RetroAchievements/rcheevos) (MIT) for evaluating [RetroAchievements](https://retroachievements.org) with the Android port's achievements service, and on [vitacompanion](https://github.com/devnoname120/vitacompanion) and [udcd_uvc](https://github.com/xerpi/vita-udcd-uvc) for development.

Like upstream slot., this port was written with Claude.

This is an unofficial community port, not affiliated with or endorsed by the original slot. developers or Sony. Bring your own legally obtained games. The slot.-derived source code is distributed under the [GNU GPL-3.0](LICENSE). Third-party components keep their own licenses, listed in [licenses](licenses).
