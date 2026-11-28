//! Cheats, as in RetroArch, after the Android port (slot-for-android's
//! crates/slot-android/src/cheats.rs): libretro-database's cheat files come
//! packed with slot. (tools/cheats/pack.py, CC BY-SA 4.0), found for a game
//! by its checksum (No-Intro) or, failing that, by its name.
//!
//! The cheats a player turns on are kept per game in a RetroArch .cht file
//! (Cheats/<system>/<game>.cht) holding just those, and are applied again
//! each time the game starts. A player's own cheat file goes in
//! CustomCheats/<system>/<game>.cht.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use slot_store::{Core, Platform};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cheat {
    pub desc: String,
    pub code: String,
}

/// One cheat file of the game: "Game Genie", "GameShark", "Codes"...
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub label: String,
    pub cheats: Vec<Cheat>,
}

/// The label of the player's own cheat file.
pub const MY_CHEATS: &str = "My Cheats";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pack {
    Gb,
    Gbc,
    Gba,
}

#[cfg(feature = "packs")]
fn bytes(pack: Pack) -> &'static [u8] {
    match pack {
        Pack::Gb => include_bytes!("../packs/gb.cht.z"),
        Pack::Gbc => include_bytes!("../packs/gbc.cht.z"),
        Pack::Gba => include_bytes!("../packs/gba.cht.z"),
    }
}

#[cfg(not(feature = "packs"))]
fn bytes(_pack: Pack) -> &'static [u8] {
    &[]
}

/// The packs a game of this shelf may be in, its own first: a Game Boy game
/// can sit on the Game Boy Color shelf and the other way round.
fn packs(platform: Platform) -> &'static [Pack] {
    match platform {
        Platform::Gb => &[Pack::Gb, Pack::Gbc],
        Platform::Gbc => &[Pack::Gbc, Pack::Gb],
        Platform::Gba => &[Pack::Gba],
        _ => &[],
    }
}

fn text(pack: Pack) -> Option<String> {
    let mut text = String::new();
    flate2::read::ZlibDecoder::new(bytes(pack))
        .read_to_string(&mut text)
        .ok()?;
    text.starts_with("slot-cheats 1\n").then_some(text)
}

/// The tags naming a cheat device, after the game's own name.
const DEVICES: [&str; 8] = [
    "Action Replay",
    "Pro Action Replay",
    "Game Genie",
    "GameShark",
    "Code Breaker",
    "Xploder",
    "Game Genie 2",
    "diff",
];

fn strip_devices(mut stem: &str) -> &str {
    'outer: loop {
        for tag in DEVICES {
            if let Some(rest) = stem
                .strip_suffix(')')
                .and_then(|s| s.strip_suffix(tag))
                .and_then(|s| s.strip_suffix(" ("))
            {
                stem = rest;
                continue 'outer;
            }
        }
        return stem;
    }
}

/// The bare title: no tags, lower case, words only.
fn title(name: &str) -> String {
    let mut bare = String::new();
    let mut depth = 0u32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    bare.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c.is_ascii())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The device tag of a cheat file, else "Codes".
fn label_of(stem: &str) -> String {
    DEVICES
        .iter()
        .filter(|tag| **tag != "diff")
        .find(|tag| stem.contains(&format!("({tag})")))
        .map_or("Codes", |tag| tag)
        .to_string()
}

/// The file's own tag for telling it from another of its kind: its last
/// tag that names no device (a region, a revision, "Miyoo Mini Plus").
fn own_tag(stem: &str) -> Option<&str> {
    let mut tags = Vec::new();
    let mut rest = stem;
    while let Some(start) = rest.find('(') {
        let Some(len) = rest[start..].find(')') else {
            break;
        };
        tags.push(&rest[start + 1..start + len]);
        rest = &rest[start + len + 1..];
    }
    tags.into_iter().rev().find(|t| !DEVICES.contains(t))
}

/// RetroArch's file names: the game's name with & and the characters a
/// file name can't hold as "_".
fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| match "&*/:`<>?\\|\"".contains(c) {
            true => '_',
            false => c,
        })
        .collect()
}

/// The files of one pack picked for a game: by checksum, else by name.
fn pick(text: &str, crc: Option<u32>, rom_stem: &str, by_name: bool) -> BTreeSet<usize> {
    let wanted = crc.map(|c| format!("{c:08x}"));
    let mut picked = BTreeSet::new();
    let mut names = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("R ") {
            let Some((sum, files)) = rest.split_once(' ') else {
                continue;
            };
            if wanted.as_deref() == Some(sum) {
                picked.extend(files.split(',').filter_map(|i| i.parse::<usize>().ok()));
            }
        } else if let Some(name) = line.strip_prefix("F ") {
            names.push(name);
        }
    }
    if !picked.is_empty() || !by_name {
        return picked;
    }
    // Not a No-Intro dump: the ROM's own file name, as RetroArch would.
    let stem = file_safe(rom_stem);
    picked.extend(
        names
            .iter()
            .enumerate()
            .filter(|(_, name)| strip_devices(name) == stem)
            .map(|(i, _)| i),
    );
    if picked.is_empty() {
        let bare = title(rom_stem);
        if !bare.is_empty() {
            picked.extend(
                names
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| title(name) == bare)
                    .map(|(i, _)| i),
            );
        }
    }
    picked
}

fn sources(text: &str, picked: &BTreeSet<usize>) -> Vec<(String, Source)> {
    let mut out: Vec<(String, Source)> = Vec::new();
    let mut file = 0usize;
    let mut current = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("F ") {
            current = None;
            if picked.contains(&file) {
                out.push((
                    name.to_string(),
                    Source {
                        label: label_of(name),
                        cheats: Vec::new(),
                    },
                ));
                current = Some(out.len() - 1);
            }
            file += 1;
        } else if let (Some(rest), Some(at)) = (line.strip_prefix("C "), current) {
            if let Some((desc, code)) = rest.split_once('\t') {
                out[at].1.cheats.push(Cheat {
                    desc: desc.to_string(),
                    code: code.to_string(),
                });
            }
        }
    }
    out
}

/// The game's cheat files, best first (the game's own codes, then the
/// devices by name). Empty when there are none. `crc` is the whole ROM's.
pub fn lookup(platform: Platform, crc: Option<u32>, rom_stem: &str) -> Vec<Source> {
    let texts: Vec<String> = packs(platform).iter().filter_map(|p| text(*p)).collect();
    // A checksum anywhere wins; names only in the shelf's own pack.
    let mut found: Vec<(String, Source)> = Vec::new();
    for text in &texts {
        let picked = pick(text, crc, rom_stem, false);
        if !picked.is_empty() {
            found = sources(text, &picked);
            break;
        }
    }
    if found.is_empty() {
        if let Some(own) = texts.first() {
            found = sources(own, &pick(own, None, rom_stem, true));
        }
    }
    // Two files of one kind (two regions, a revision): tell them apart,
    // and number any still alike.
    let labels: Vec<String> = found.iter().map(|(_, s)| s.label.clone()).collect();
    for (name, source) in &mut found {
        if labels.iter().filter(|l| **l == source.label).count() > 1 {
            if let Some(tag) = own_tag(name) {
                source.label = format!("{} ({tag})", source.label);
            }
        }
    }
    let labels: Vec<String> = found.iter().map(|(_, s)| s.label.clone()).collect();
    for (at, (_, source)) in found.iter_mut().enumerate() {
        let before = labels[..at].iter().filter(|l| **l == source.label).count();
        if before > 0 {
            source.label = format!("{} {}", source.label, before + 1);
        }
    }
    found.sort_by_key(|(_, s)| (s.label != "Codes", s.label.clone()));
    found
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| !s.cheats.is_empty())
        .collect()
}

/// The player's own cheat file for a game: CustomCheats/<system>/<game>.cht,
/// named like the ROM, as RetroArch's. `Err` for a file holding no cheat
/// slot. can read.
pub fn custom(root: &Path, platform: Platform, rom_stem: &str) -> Option<Result<Source, ()>> {
    let dir = root.join("CustomCheats").join(platform.dir_name());
    let file = [rom_stem.to_string(), file_safe(rom_stem)]
        .into_iter()
        .map(|name| dir.join(format!("{name}.cht")))
        .find(|path| path.is_file())?;
    let text = std::fs::read_to_string(&file).ok()?;
    let cheats: Vec<Cheat> = parse_cht(&text).into_iter().map(|(c, _)| c).collect();
    Some(match cheats.is_empty() {
        true => Err(()),
        false => Ok(Source {
            label: MY_CHEATS.to_string(),
            cheats,
        }),
    })
}

/// Where a game's cheats turned on are kept.
pub fn saved_path(root: &Path, platform: Platform, rom_stem: &str) -> PathBuf {
    root.join("Cheats")
        .join(platform.dir_name())
        .join(format!("{rom_stem}.cht"))
}

/// The cheats turned on for a game (a RetroArch .cht: only enabled ones).
pub fn read_saved(path: &Path) -> Vec<Cheat> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_cht(&text)
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(c, _)| c)
        .collect()
}

fn parse_cht(text: &str) -> Vec<(Cheat, bool)> {
    let mut entries: std::collections::BTreeMap<usize, (String, String, bool)> = Default::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some((index, field)) = key
            .trim()
            .strip_prefix("cheat")
            .and_then(|r| r.split_once('_'))
        else {
            continue;
        };
        let Ok(index) = index.parse::<usize>() else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_string();
        let entry = entries.entry(index).or_default();
        match field {
            "desc" => entry.0 = value,
            "code" => entry.1 = value,
            "enable" => entry.2 = value == "true",
            _ => {}
        }
    }
    entries
        .into_values()
        .filter(|(_, code, _)| !code.is_empty())
        .map(|(desc, code, on)| (Cheat { desc, code }, on))
        .collect()
}

fn quoted(text: &str) -> String {
    text.replace('"', "'")
}

/// Keeps the cheats turned on; none removes the file.
pub fn write_saved(path: &Path, cheats: &[Cheat]) -> std::io::Result<()> {
    if cheats.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = format!("cheats = {}\n", cheats.len());
    for (i, cheat) in cheats.iter().enumerate() {
        text.push_str(&format!(
            "\ncheat{i}_desc = \"{}\"\ncheat{i}_code = \"{}\"\ncheat{i}_enable = true\n",
            quoted(&cheat.desc),
            quoted(&cheat.code)
        ));
    }
    let partial = path.with_extension("cht.partial");
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, path)
}

fn hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A Game Genie code: ABC-DEF or ABC-DEF-GHI.
fn game_genie(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    matches!(parts.len(), 2 | 3) && parts.iter().all(|p| p.len() == 3 && hex(p))
}

/// A Game Boy GameShark code: eight hex digits.
fn gameshark(s: &str) -> bool {
    s.len() == 8 && hex(s)
}

/// GBA codes as address/value pairs: eight hex digits, then four (Code
/// Breaker) or, where `long` allows, eight (GameShark, Action Replay).
fn gba_pairs(parts: &[&str], long: bool) -> bool {
    parts.chunks(2).all(|pair| match pair {
        [address, value] => {
            address.len() == 8
                && hex(address)
                && hex(value)
                && (value.len() == 4 || (long && value.len() == 8))
        }
        _ => false,
    })
}

/// Whether `core` can apply this code (the parts of a multi-line code are
/// joined by "+", as in the cheat files). Templates for the player to fill
/// in ("01??DCC4", "XXXX") and other devices' formats are left out.
pub fn applies(core: Core, platform: Platform, code: &str) -> bool {
    let parts: Vec<&str> = code.split(['+', ' ']).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return false;
    }
    let gba = platform.hardware() == Platform::Gba;
    match core {
        // All Game Genie or all GameShark: a code with any "-" is read as
        // Game Genie throughout.
        Core::Gambatte if !gba => {
            parts.iter().all(|p| game_genie(p)) || parts.iter().all(|p| gameshark(p))
        }
        Core::Mgba if !gba => parts.iter().all(|p| game_genie(p) || gameshark(p)),
        Core::Mgba => gba_pairs(&parts, true),
        // Unencrypted Code Breaker only (opcode 9 is encryption).
        Core::Gpsp if gba => {
            gba_pairs(&parts, false) && parts.iter().step_by(2).all(|a| !a.starts_with('9'))
        }
        _ => false,
    }
}

/// The sources with only the cheats `core` can apply; empty ones go.
pub fn for_core(sources: Vec<Source>, core: Core, platform: Platform) -> Vec<Source> {
    sources
        .into_iter()
        .map(|mut s| {
            s.cheats.retain(|c| applies(core, platform, &c.code));
            s
        })
        .filter(|s| !s.cheats.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "packs")]
    #[test]
    fn every_pack_opens_with_an_index() {
        for pack in [Pack::Gb, Pack::Gbc, Pack::Gba] {
            let text = text(pack).expect("pack");
            assert!(text.lines().any(|l| l.starts_with("R ")), "{pack:?}");
            assert!(text.lines().any(|l| l.starts_with("C ")), "{pack:?}");
        }
    }

    #[cfg(feature = "packs")]
    #[test]
    fn found_by_name_with_its_devices() {
        let sources = lookup(Platform::Gb, None, "Tetris (World)");
        let labels: Vec<&str> = sources.iter().map(|s| s.label.as_str()).collect();
        assert!(!labels.is_empty());
        assert!(
            labels.iter().any(|l| l.starts_with("Game Genie")),
            "{labels:?}"
        );
        assert!(sources.iter().all(|s| !s.cheats.is_empty()));
    }

    #[cfg(feature = "packs")]
    #[test]
    fn found_by_bare_title_and_not_by_nonsense() {
        assert!(!lookup(Platform::Gba, None, "pokemon emerald version").is_empty());
        assert!(lookup(Platform::Gba, None, "No Such Game At All (USA)").is_empty());
        assert!(lookup(Platform::Gbav, None, "pokemon emerald version").is_empty());
    }

    #[cfg(feature = "packs")]
    #[test]
    fn found_by_checksum_in_the_other_game_boy_pack() {
        let text = text(Pack::Gb).unwrap();
        let crc = text
            .lines()
            .find_map(|l| l.strip_prefix("R ")?.split(' ').next())
            .and_then(|c| u32::from_str_radix(c, 16).ok())
            .unwrap();
        assert!(!lookup(Platform::Gb, Some(crc), "renamed").is_empty());
        assert!(!lookup(Platform::Gbc, Some(crc), "renamed").is_empty());
    }

    #[cfg(feature = "packs")]
    #[test]
    fn files_of_one_kind_are_told_apart() {
        // Crystal (Rev 1) by checksum: two of its four files hold plain codes.
        let sources = lookup(Platform::Gbc, Some(0xee6f5188), "renamed");
        let labels: Vec<&str> = sources.iter().map(|s| s.label.as_str()).collect();
        assert!(labels.contains(&"Codes (USA, Europe)"), "{labels:?}");
        assert!(labels.contains(&"Codes (Miyoo Mini Plus)"), "{labels:?}");
        let mut unique = labels.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), labels.len(), "{labels:?}");
    }

    #[test]
    fn a_files_own_tag_is_its_last_that_names_no_device() {
        assert_eq!(
            own_tag("A (USA, Europe) (Miyoo Mini Plus)"),
            Some("Miyoo Mini Plus")
        );
        assert_eq!(own_tag("A (Europe) (Game Genie)"), Some("Europe"));
        assert_eq!(own_tag("A (World) (Rev 1)"), Some("Rev 1"));
        assert_eq!(own_tag("A"), None);
    }

    #[test]
    fn device_tags_come_off() {
        assert_eq!(
            strip_devices("Tetris (World) (Game Genie)"),
            "Tetris (World)"
        );
        assert_eq!(
            strip_devices("A (USA, Europe) (Action Replay) (diff)"),
            "A (USA, Europe)"
        );
        assert_eq!(
            title("Addams Family, The (USA) (Game Genie)"),
            "addams family the"
        );
    }

    #[test]
    fn each_core_takes_its_own_codes() {
        use Core::*;
        let (gb, gba) = (Platform::Gb, Platform::Gba);
        assert!(applies(Gambatte, gb, "188-86D-6EA"));
        assert!(applies(Gambatte, gb, "0102CBC0+0103CBC0"));
        assert!(!applies(Gambatte, gb, "188-86D-6EA+0102CBC0"));
        assert!(!applies(Gambatte, gb, "01??DCC4"));
        assert!(!applies(Gambatte, gb, "$0D24206E"));
        assert!(applies(Mgba, gb, "188-86D-6EA+0102CBC0"));
        assert!(applies(Mgba, gba, "D8BAE4D9+4864DCE5+A86CDBA5+19BA49B3"));
        assert!(applies(Mgba, gba, "320375D4+0000"));
        assert!(applies(Gpsp, gba, "320375D4+0000"));
        assert!(applies(Gpsp, gba, "00001B17 000A+10000A1C+0001"));
        assert!(!applies(Gpsp, gba, "D8BAE4D9+4864DCE5"));
        assert!(!applies(Gpsp, gba, "9A1B2C3D+0000"));
        assert!(!applies(Mgba, gba, "320375D4+00??"));
        assert!(!applies(Gpsp, gb, "320375D4+0000"));
        assert!(!applies(Gambatte, gba, "0102CBC0"));
    }

    #[test]
    fn a_players_own_cheat_file_reads_like_retroarchs() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("CustomCheats").join("GBA");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Pokemon Emerald (USA).cht"),
            "cheats = 1\ncheat0_desc = \"Rare Candy\"\ncheat0_code = \"ABCD1234\"\ncheat0_enable = false\n",
        )
        .unwrap();
        let found = custom(root.path(), Platform::Gba, "Pokemon Emerald (USA)")
            .unwrap()
            .unwrap();
        assert_eq!(found.label, MY_CHEATS);
        assert_eq!(
            found.cheats,
            vec![Cheat {
                desc: "Rare Candy".into(),
                code: "ABCD1234".into()
            }]
        );
        std::fs::write(dir.join("Broken.cht"), "nothing here").unwrap();
        assert!(custom(root.path(), Platform::Gba, "Broken")
            .unwrap()
            .is_err());
        assert!(custom(root.path(), Platform::Gba, "Missing").is_none());
    }

    #[test]
    fn saved_cheats_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = saved_path(dir.path(), Platform::Gba, "Game (USA)");
        let cheats = vec![
            Cheat {
                desc: "Master Code".into(),
                code: "D8BAE4D9+4864DCE5".into(),
            },
            Cheat {
                desc: "Say \"hi\"".into(),
                code: "320375D4+0000".into(),
            },
        ];
        write_saved(&path, &cheats).unwrap();
        let back = read_saved(&path);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0], cheats[0]);
        assert_eq!(back[1].desc, "Say 'hi'");
        write_saved(&path, &[]).unwrap();
        assert!(!path.exists());
        assert!(read_saved(&path).is_empty());
    }
}
