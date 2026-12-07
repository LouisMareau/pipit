//! Games Pipit recognises in a folder the user picked, so it can find the
//! program to start itself. One so far: Pokémon Infinite Fusion 2, an RPG
//! Maker XP game run by mkxp-z, which starts without its launcher.
//!
//! Detection only reads: a few directory listings and `Game.ini`. It never
//! writes into the folder, never searches deeper than one level, and never
//! picks a launcher. Design: the vault note "Pokémon Infinite Fusion 2 entry
//! kind design".

use std::fs;
use std::path::{Path, PathBuf};

use crate::bridge::{check_file_name, BridgeError, BridgeResult};

pub const NOT_THE_GAME: &str = "That folder does not look like Pokémon Infinite Fusion 2. Pick the folder that holds the game's Game.ini, its Data folder and its .exe (usually named InfiniteFusion2), or the folder that contains it.";
pub const NO_PROGRAM: &str = "This looks like Pokémon Infinite Fusion 2, but its game program (InfiniteFusion2.exe or Game.exe) is not in the folder. Pipit does not start launchers.";

/// `Game.ini` is a few lines; anything bigger is not the game's.
const GAME_INI_MAX: u64 = 64 * 1024;
/// How many subfolders of the picked folder are looked at.
const SUBFOLDERS_MAX: usize = 64;
/// Programs that come with a game but are not the game: never started.
const HELPERS: &[&str] = &["launcher", "unins", "setup", "updater", "crash", "redist"];

/// Where the game sits and which program in that folder starts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    /// The folder to register and run in: the picked one or one of its
    /// subfolders, written from the picked path (not canonicalised).
    pub game_folder: PathBuf,
    pub exe_name: String,
}

/// Finds Pokémon Infinite Fusion 2 in `root` or one of its immediate
/// subfolders. Refuses with `not_the_game`, `game_no_program`,
/// `game_ambiguous` or `folder_too_broad`; each `message` is the sentence the
/// page shows.
pub fn detect_infinite_fusion(root: &Path) -> BridgeResult<Detected> {
    let not_the_game = || BridgeError::new("not_the_game", NOT_THE_GAME);
    let canonical_root = dunce::canonicalize(root).map_err(|_| not_the_game())?;
    if canonical_root.parent().is_none() {
        return Err(BridgeError::new("folder_too_broad", "pick a folder, not a whole drive"));
    }
    if !canonical_root.is_dir() {
        return Err(not_the_game());
    }
    if is_game_folder(root) {
        return found(root.to_path_buf());
    }

    let mut subfolders: Vec<String> = fs::read_dir(root)
        .map_err(|_| not_the_game())?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .filter(|name| {
            // A link or junction resolves somewhere else: skip it, as the
            // bridge skips programs that lead outside their folder.
            dunce::canonicalize(root.join(name))
                .is_ok_and(|c| c.is_dir() && c.parent() == Some(canonical_root.as_path()))
        })
        .collect();
    subfolders.sort();
    subfolders.truncate(SUBFOLDERS_MAX);

    let games: Vec<String> =
        subfolders.into_iter().filter(|name| is_game_folder(&root.join(name))).collect();
    match games.as_slice() {
        [] => Err(not_the_game()),
        [one] => found(root.join(one)),
        many => Err(BridgeError::new(
            "game_ambiguous",
            format!(
                "More than one Pokémon Infinite Fusion 2 was found in that folder: {}. Pick the one you want to play.",
                many.join(", ")
            ),
        )),
    }
}

fn found(game_folder: PathBuf) -> BridgeResult<Detected> {
    match pick_program(&game_folder) {
        Some(exe_name) => Ok(Detected { game_folder, exe_name }),
        None => Err(BridgeError::new("game_no_program", NO_PROGRAM)),
    }
}

/// The game's data is there: a `Game.ini` naming Infinite Fusion and its
/// scripts, and `Data\Scripts.rxdata`. The program is checked separately so a
/// game without one gets its own message.
fn is_game_folder(dir: &Path) -> bool {
    let Some(ini) = child(dir, "Game.ini") else { return false };
    let Some(data) = child(dir, "Data") else { return false };
    if !data.is_dir() || !child(&data, "Scripts.rxdata").is_some_and(|p| p.is_file()) {
        return false;
    }
    match fs::metadata(&ini) {
        Ok(meta) if meta.is_file() && meta.len() <= GAME_INI_MAX => {}
        _ => return false,
    }
    fs::read(&ini).is_ok_and(|bytes| game_ini_is_infinite_fusion(&String::from_utf8_lossy(&bytes)))
}

/// `[Game]` has `Scripts=…Scripts.rxdata` and a `Title` that, without spaces,
/// dashes and underscores, contains "infinitefusionhoenn" (the copy seen says
/// `infinitefusion-hoenn`). The title check tells it apart from the many fan
/// games built on the same engine files, and from the first Infinite Fusion
/// (Kanto), whose title is plain `infinitefusion`.
fn game_ini_is_infinite_fusion(text: &str) -> bool {
    let (mut in_game, mut scripts, mut title) = (false, false, false);
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_game = line.eq_ignore_ascii_case("[game]");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if !in_game {
            continue;
        }
        let (key, value) = (key.trim(), value.trim().to_lowercase());
        if key.eq_ignore_ascii_case("scripts") {
            scripts = value.replace('/', "\\").ends_with("scripts.rxdata");
        } else if key.eq_ignore_ascii_case("title") {
            title = value.replace([' ', '-', '_'], "").contains("infinitefusionhoenn");
        }
    }
    scripts && title
}

/// The game's own program: `InfiniteFusion2.exe`, else `Game.exe`, else the
/// one remaining `.exe` that is not a `-performance` variant, and that variant
/// only when nothing else is left. Launchers and helpers never count.
fn pick_program(dir: &Path) -> Option<String> {
    let mut candidates: Vec<String> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.to_lowercase().ends_with(".exe") && check_file_name(name).is_ok())
        .filter(|name| {
            let lower = name.to_lowercase();
            !HELPERS.iter().any(|helper| lower.contains(helper))
        })
        .collect();
    candidates.sort();
    for wanted in ["InfiniteFusion2.exe", "Game.exe"] {
        if let Some(name) = candidates.iter().find(|n| n.eq_ignore_ascii_case(wanted)) {
            return Some(name.clone());
        }
    }
    let (performance, plain): (Vec<String>, Vec<String>) =
        candidates.into_iter().partition(|n| n.to_lowercase().ends_with("-performance.exe"));
    match (plain.as_slice(), performance.as_slice()) {
        ([one], _) => Some(one.clone()),
        ([], [one]) => Some(one.clone()),
        _ => None,
    }
}

/// `dir`'s entry called `name`, compared without case as Windows does, so a
/// copy on a case-sensitive disk is found too.
fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(direct);
    }
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .map(|entry| entry.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::new_id;

    const INI: &str = "[Game]\r\nLibrary=RGSS104E.dll\r\nScripts=Data\\Scripts.rxdata\r\nTitle=infinitefusion-hoenn\r\n";

    /// A fresh folder under the build directory (not the system temp, which
    /// may sit on a full drive), with spaces and non-ASCII in its name.
    fn scratch() -> PathBuf {
        let base = std::env::current_exe().unwrap().parent().unwrap().join("games-tests");
        let dir = base.join(new_id("t_")).join("Pokémon Infinite Fusion 2");
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(dir: &Path, name: &str, bytes: &[u8]) {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// The game's data and the given programs, as the installed copy has them.
    fn game(dir: &Path, programs: &[&str]) {
        file(dir, "Game.ini", INI.as_bytes());
        file(dir, "Data/Scripts.rxdata", b"");
        file(dir, "mkxp.json", b"{}");
        for program in programs {
            file(dir, program, b"MZ");
        }
    }

    /// The first Infinite Fusion (Kanto): same engine files, plain title.
    fn kanto_game(dir: &Path) {
        game(dir, &["Game.exe"]);
        file(
            dir,
            "Game.ini",
            b"[Game]\r\nScripts=Data\\Scripts.rxdata\r\nTitle=infinitefusion\r\n",
        );
    }

    fn code(root: &Path) -> &'static str {
        detect_infinite_fusion(root).unwrap_err().code
    }

    #[test]
    fn the_game_folder_itself_is_found() {
        let dir = scratch();
        game(&dir, &["InfiniteFusion2.exe"]);
        let found = detect_infinite_fusion(&dir).unwrap();
        assert_eq!(found, Detected { game_folder: dir, exe_name: "InfiniteFusion2.exe".into() });
    }

    /// The installed copy's layout: the picked folder holds only the game's
    /// folder, here with spaces and non-ASCII in both names.
    #[test]
    fn the_game_one_folder_down_is_found_with_spaces_and_non_ascii() {
        let dir = scratch();
        let inner = dir.join("jeu été 日本");
        game(&inner, &["InfiniteFusion2.exe", "InfiniteFusion2-performance.exe"]);
        file(&dir, "notes.txt", b"");
        fs::create_dir(dir.join("Other stuff")).unwrap();
        let found = detect_infinite_fusion(&dir).unwrap();
        assert_eq!(found, Detected { game_folder: inner, exe_name: "InfiniteFusion2.exe".into() });
    }

    #[test]
    fn the_program_is_picked_in_order_and_launchers_never() {
        let cases: &[(&[&str], Option<&str>)] = &[
            (
                &["InfiniteFusion2-performance.exe", "InfiniteFusion2.exe"],
                Some("InfiniteFusion2.exe"),
            ),
            (&["Game.exe", "Launcher.exe"], Some("Game.exe")),
            (&["InfiniteFusion2-performance.exe"], Some("InfiniteFusion2-performance.exe")),
            (&["Fusion.exe", "Fusion-performance.exe", "unins000.exe"], Some("Fusion.exe")),
            (&["Launcher.exe"], None),
            (&["Setup.exe", "CrashHandler.exe", "Updater.exe"], None),
            (&["One.exe", "Two.exe"], None),
            (&[], None),
        ];
        for (programs, expect) in cases {
            let dir = scratch();
            game(&dir, programs);
            match expect {
                Some(name) => {
                    assert_eq!(
                        detect_infinite_fusion(&dir).unwrap().exe_name,
                        *name,
                        "{programs:?}"
                    )
                }
                None => assert_eq!(code(&dir), "game_no_program", "{programs:?}"),
            }
        }
    }

    #[test]
    fn launcher_only_empty_and_unrelated_folders_are_not_the_game() {
        let launcher_only = scratch();
        file(&launcher_only, "Launcher.exe", b"MZ");
        file(&launcher_only, "launcher.json", b"{}");
        assert_eq!(code(&launcher_only), "not_the_game");

        let empty = scratch();
        assert_eq!(code(&empty), "not_the_game");

        let fan_game = scratch();
        game(&fan_game, &["Game.exe"]);
        file(&fan_game, "Game.ini", b"[Game]\nScripts=Data\\Scripts.rxdata\nTitle=Some Fan Game\n");
        assert_eq!(code(&fan_game), "not_the_game");

        let kanto = scratch();
        kanto_game(&kanto);
        assert_eq!(code(&kanto), "not_the_game");

        let no_scripts = scratch();
        game(&no_scripts, &["InfiniteFusion2.exe"]);
        fs::remove_file(no_scripts.join("Data/Scripts.rxdata")).unwrap();
        assert_eq!(code(&no_scripts), "not_the_game");

        let title_elsewhere = scratch();
        game(&title_elsewhere, &["InfiniteFusion2.exe"]);
        file(
            &title_elsewhere,
            "Game.ini",
            b"[Other]\nTitle=infinitefusion\n[Game]\nScripts=Data\\Scripts.rxdata\nTitle=Fan\n",
        );
        assert_eq!(code(&title_elsewhere), "not_the_game");

        let gone = scratch().join("gone");
        assert_eq!(code(&gone), "not_the_game");
        let err = detect_infinite_fusion(&gone).unwrap_err();
        assert!(err.message.contains("Game.ini") && err.message.contains("InfiniteFusion2"));
    }

    #[test]
    fn game_ini_is_read_without_caring_for_case_slashes_or_encoding() {
        let dir = scratch();
        game(&dir, &["InfiniteFusion2.exe"]);
        file(&dir, "Game.ini", b"\xef\xbb\xbf[GAME]\nscripts = data/scripts.rxdata\nTITLE=InfiniteFusion-Hoenn \xe9\xff\n");
        assert!(detect_infinite_fusion(&dir).is_ok());

        let big = scratch();
        game(&big, &["InfiniteFusion2.exe"]);
        let mut ini = INI.as_bytes().to_vec();
        ini.resize(GAME_INI_MAX as usize + 1, b' ');
        file(&big, "Game.ini", &ini);
        assert_eq!(code(&big), "not_the_game");
    }

    #[test]
    fn two_games_are_ambiguous_and_deeper_ones_are_not_searched() {
        let dir = scratch();
        game(&dir.join("Fusion A"), &["InfiniteFusion2.exe"]);
        game(&dir.join("Fusion B"), &["InfiniteFusion2.exe"]);
        let err = detect_infinite_fusion(&dir).unwrap_err();
        assert_eq!(err.code, "game_ambiguous");
        assert!(err.message.contains("Fusion A, Fusion B"), "{}", err.message);

        // The first Infinite Fusion beside this one is not a second candidate.
        let both = scratch();
        kanto_game(&both.join("InfiniteFusion"));
        let hoenn = both.join("InfiniteFusion2");
        game(&hoenn, &["InfiniteFusion2.exe"]);
        let found = detect_infinite_fusion(&both).unwrap();
        assert_eq!(found, Detected { game_folder: hoenn, exe_name: "InfiniteFusion2.exe".into() });

        let deep = scratch();
        game(&deep.join("one").join("two"), &["InfiniteFusion2.exe"]);
        assert_eq!(code(&deep), "not_the_game");

        let hidden = scratch();
        game(&hidden.join(".git"), &["InfiniteFusion2.exe"]);
        assert_eq!(code(&hidden), "not_the_game");
    }

    /// Detection on a real installed copy, read only:
    /// `PIPIT_IF2_DIR=<folder> cargo test real_copy -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs an installed copy of the game"]
    fn real_copy() {
        let dir = std::env::var_os("PIPIT_IF2_DIR").expect("set PIPIT_IF2_DIR");
        let found = detect_infinite_fusion(Path::new(&dir)).unwrap();
        println!("{found:?}");
    }

    #[test]
    fn a_whole_drive_is_too_broad() {
        let dir = scratch();
        let root = dir.ancestors().last().unwrap().to_path_buf();
        assert_eq!(code(&root), "folder_too_broad");
    }

    /// A subfolder that is a junction (Windows) or symlink (elsewhere) to a
    /// game folder outside the picked one is skipped.
    #[test]
    fn linked_subfolders_are_skipped() {
        let outside = scratch();
        game(&outside, &["InfiniteFusion2.exe"]);
        let dir = scratch();
        let link = dir.join("linked");
        #[cfg(windows)]
        let made = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success());
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&outside, &link).is_ok();
        if !made {
            eprintln!("could not create a link here; skipping");
            return;
        }
        assert!(link.join("Game.ini").is_file());
        assert_eq!(code(&dir), "not_the_game");
        #[cfg(windows)]
        fs::remove_dir(&link).unwrap();
    }
}
