//! A game's save slots, and setting the ones not picked aside while it runs.
//!
//! Pokémon Infinite Fusion 2 keeps its slots as `<slot>.rxdata` in
//! `%APPDATA%\infinitefusion-hoenn` and always opens the one whose save date,
//! stored inside the file, is newest. Pipit never edits a save: to make the
//! game open the slot the user picked, every save is first copied to a backup,
//! then the other slots are moved into a holding folder under Pipit's own data
//! and moved back when the game ends (or, after a crash, when Pipit starts).
//!
//! A held slot whose name the game wrote again meanwhile is not overwritten:
//! it comes back beside it as `<slot> (held <date>).rxdata`, and the restore
//! reports it.
//!
//! Every function takes the save folder and Pipit's data folder, so tests run
//! on scratch folders; the command resolves the real ones.
//!
//! The page names the slot with `pick_save_slot` right before `launch`, which
//! takes the pick: `Bridge::launch` holds the other slots before the spawn
//! and puts them back when the run ends (or at once if it never starts).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::bridge::{new_id, Bridge, BridgeError, BridgeResult};
use crate::games::detect_infinite_fusion;

/// The game's slots, in the order its load screen steps through them.
pub const SLOTS: [&str; 10] = [
    "Auto 1", "Auto 2", "File A", "File B", "File C", "File D", "File E", "File F", "File G",
    "File H",
];

/// The kind the page gives Pokémon Infinite Fusion 2 entries.
pub const INFINITE_FUSION_2: &str = "infinite-fusion-2";

/// The game's save folder name under the roaming app data (its `Game.ini` title).
const IF2_SAVE_FOLDER: &str = "infinitefusion-hoenn";

/// Where held slots wait and where backups go, under Pipit's data folder.
const HOLDS: &str = "save-holds";
const BACKUPS: &str = "save-backups";
const MANIFEST: &str = "manifest.json";

/// How many backups are kept; the oldest go first.
const KEEP_BACKUPS: usize = 10;

/// One slot that exists on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    /// The slot's name, as the game shows it: `File A`.
    pub name: String,
    pub size: u64,
    /// The file's modified time in milliseconds since 1970 (0 if unknown).
    pub modified_ms: u64,
}

/// A held slot that could not go back under its own name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Clash {
    pub slot: String,
    /// The file name it was put back under, in the save folder.
    pub kept_as: String,
}

/// What a hold remembers, written before anything moves so a crash can be undone.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    /// Who asked for it (the executable id of the run).
    owner: String,
    save_dir: PathBuf,
    picked: String,
    /// The slots moved aside, by name.
    moved: Vec<String>,
    /// When the hold was made, in milliseconds since 1970.
    at_ms: u64,
}

/// A hold in place: the folder its slots wait in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub dir: PathBuf,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn slot_file(name: &str) -> String {
    format!("{name}.rxdata")
}

/// The slots of `save_dir` that exist, in the game's order. A missing folder
/// has none.
pub fn list_slots(save_dir: &Path) -> io::Result<Vec<Slot>> {
    let mut slots = Vec::new();
    for name in SLOTS {
        let meta = match fs::metadata(save_dir.join(slot_file(name))) {
            Ok(meta) if meta.is_file() => meta,
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64);
        slots.push(Slot { name: name.to_owned(), size: meta.len(), modified_ms });
    }
    Ok(slots)
}

/// Moves a file, copying across drives when a rename cannot. Never replaces
/// an existing target.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} exists", to.display()),
        ));
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to)?;
    if fs::metadata(to)?.len() != fs::metadata(from)?.len() {
        let _ = fs::remove_file(to);
        return Err(io::Error::other(format!("copy of {} came out short", from.display())));
    }
    fs::remove_file(from)
}

/// Copies every `*.rxdata` of `save_dir` (slots and the game's own backups)
/// into a new timestamped folder under `data_dir`, then drops the oldest
/// backups beyond the last ten.
fn back_up(save_dir: &Path, data_dir: &Path, at_ms: u64) -> io::Result<PathBuf> {
    let root = data_dir.join(BACKUPS);
    // Zero-padded, so names sort as times; a random tail keeps two in one millisecond apart.
    let dir = root.join(format!("{at_ms:015}-{}", &new_id("")[..6]));
    fs::create_dir_all(&dir)?;
    for entry in fs::read_dir(save_dir)? {
        let path = entry?.path();
        if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rxdata")) {
            fs::copy(&path, dir.join(path.file_name().unwrap()))?;
        }
    }
    let mut all: Vec<PathBuf> = fs::read_dir(&root)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    all.sort();
    let extra = all.len().saturating_sub(KEEP_BACKUPS);
    for old in &all[..extra] {
        let _ = fs::remove_dir_all(old);
    }
    Ok(dir)
}

fn write_manifest(dir: &Path, manifest: &Manifest) -> io::Result<()> {
    let tmp = dir.join("manifest.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?)?;
    fs::rename(tmp, dir.join(MANIFEST))
}

fn io_error(code: &'static str) -> impl Fn(io::Error) -> BridgeError {
    move |e| BridgeError::new(code, e.to_string())
}

/// Backs up every save, then moves every slot but `picked` out of `save_dir`
/// into a new holding folder under `data_dir`. `None` (nothing done) when the
/// folder holds fewer than two slots. `owner` is written in the manifest.
/// If a move fails, what moved goes back and the error is returned.
pub fn prepare(
    save_dir: &Path,
    data_dir: &Path,
    picked: &str,
    owner: &str,
) -> BridgeResult<Option<Hold>> {
    if !SLOTS.contains(&picked) {
        return Err(BridgeError::new("unknown_slot", format!("no slot named {picked:?}")));
    }
    let slots = list_slots(save_dir).map_err(io_error("saves_unreadable"))?;
    if slots.len() < 2 {
        return Ok(None);
    }
    if !slots.iter().any(|s| s.name == picked) {
        return Err(BridgeError::new("unknown_slot", format!("{picked} has no save")));
    }
    let at_ms = now_ms();
    back_up(save_dir, data_dir, at_ms).map_err(io_error("backup_failed"))?;

    let dir = data_dir.join(HOLDS).join(new_id("h_"));
    fs::create_dir_all(&dir).map_err(io_error("hold_failed"))?;
    let manifest = Manifest {
        owner: owner.to_owned(),
        save_dir: save_dir.to_path_buf(),
        picked: picked.to_owned(),
        moved: slots.iter().filter(|s| s.name != picked).map(|s| s.name.clone()).collect(),
        at_ms,
    };
    // Written first: from here on a crash leaves a hold the sweep puts back.
    write_manifest(&dir, &manifest).map_err(io_error("hold_failed"))?;
    let hold = Hold { dir };
    for name in &manifest.moved {
        let file = slot_file(name);
        if let Err(e) = move_file(&save_dir.join(&file), &hold.dir.join(&file)) {
            let _ = restore(&hold);
            return Err(BridgeError::new("hold_failed", e.to_string()));
        }
    }
    Ok(Some(hold))
}

/// `2026-12-07 21-30 UTC` for a time in milliseconds (no colons: Windows file names).
fn stamp(ms: u64) -> String {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let (h, m) = ((secs % 86_400) / 3600, (secs % 3600) / 60);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{y:04}-{mo:02}-{d:02} {h:02}-{m:02} UTC")
}

/// Puts a hold's slots back into its save folder and removes the hold. A slot
/// the game wrote again meanwhile keeps its new file; the held one comes back
/// beside it and is reported. If a file cannot go back the hold stays, so the
/// next sweep tries again, and the error is returned.
pub fn restore(hold: &Hold) -> io::Result<Vec<Clash>> {
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(hold.dir.join(MANIFEST))?).map_err(io::Error::other)?;
    fs::create_dir_all(&manifest.save_dir)?;
    let mut clashes = Vec::new();
    for name in &manifest.moved {
        let held = hold.dir.join(slot_file(name));
        if !held.exists() {
            continue; // never moved (a failed prepare), or already back
        }
        let target = manifest.save_dir.join(slot_file(name));
        if !target.exists() {
            move_file(&held, &target)?;
            continue;
        }
        let base = format!("{name} (held {})", stamp(manifest.at_ms));
        let mut kept_as = format!("{base}.rxdata");
        let mut n = 2;
        while manifest.save_dir.join(&kept_as).exists() {
            kept_as = format!("{base} {n}.rxdata");
            n += 1;
        }
        move_file(&held, &manifest.save_dir.join(&kept_as))?;
        clashes.push(Clash { slot: name.clone(), kept_as });
    }
    fs::remove_dir_all(&hold.dir)?;
    Ok(clashes)
}

/// Puts back every hold left under `data_dir` (Pipit or the game crashed
/// while one was in place). Returns the clashes; a hold that cannot be put
/// back stays for the next start and is logged.
pub fn sweep(data_dir: &Path) -> Vec<Clash> {
    let Ok(entries) = fs::read_dir(data_dir.join(HOLDS)) else { return Vec::new() };
    let mut clashes = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.join(MANIFEST).is_file() {
            // A hold whose manifest was never written moved nothing.
            if dir.is_dir()
                && fs::read_dir(&dir)
                    .is_ok_and(|mut d| d.all(|e| e.is_ok_and(|e| e.file_name() == "manifest.tmp")))
            {
                let _ = fs::remove_dir_all(&dir);
            }
            continue;
        }
        match restore(&Hold { dir: dir.clone() }) {
            Ok(mut c) => clashes.append(&mut c),
            Err(e) => eprintln!("saves: could not put back the hold {}: {e}", dir.display()),
        }
    }
    clashes
}

/// The save folder of a kind of game, if Pipit knows one.
pub fn save_dir(app: &AppHandle, kind: &str) -> BridgeResult<PathBuf> {
    if kind != INFINITE_FUSION_2 {
        return Err(BridgeError::new("no_saves", "Pipit does not know where this program saves"));
    }
    let roaming =
        app.path().data_dir().map_err(|e| BridgeError::new("saves_unreadable", e.to_string()))?;
    Ok(roaming.join(IF2_SAVE_FOLDER))
}

/// The save slots of a kind of game (only `infinite-fusion-2` has any), as
/// they are on disk now.
#[tauri::command]
pub async fn list_save_slots(app: AppHandle, kind: String) -> BridgeResult<Vec<Slot>> {
    let dir = save_dir(&app, &kind)?;
    list_slots(&dir).map_err(io_error("saves_unreadable"))
}

/// A slot picked for the next launch of a program, and where its saves are.
struct Pick {
    slot: String,
    save_dir: PathBuf,
    at: Instant,
}

/// Picks waiting for their launch, by executable id. A pick the page never
/// launched goes stale, so a later launch of the entry cannot inherit it.
static PICKS: Mutex<BTreeMap<String, Pick>> = Mutex::new(BTreeMap::new());
const PICK_LIFETIME: Duration = Duration::from_secs(30);

/// Records `slot` of `save_dir` for the next launch of `executable_id`.
pub fn set_pick(executable_id: &str, slot: &str, save_dir: PathBuf) {
    let pick = Pick { slot: slot.to_owned(), save_dir, at: Instant::now() };
    PICKS.lock().unwrap().insert(executable_id.to_owned(), pick);
}

/// Takes the pick waiting for `executable_id`, if one is fresh: the slot and
/// the save folder.
pub fn take_pick(executable_id: &str) -> Option<(String, PathBuf)> {
    let pick = PICKS.lock().unwrap().remove(executable_id)?;
    (pick.at.elapsed() < PICK_LIFETIME).then_some((pick.slot, pick.save_dir))
}

/// Picks the Infinite Fusion 2 save slot the next `launch` of this entry
/// opens: that launch sets the other slots aside while the game runs. Only
/// for a registered program whose own folder is the game; the slot must be
/// one of the game's and hold a save when the launch comes.
#[tauri::command]
pub async fn pick_save_slot(
    app: AppHandle,
    executable_id: String,
    slot: String,
    bridge: State<'_, Bridge>,
) -> BridgeResult<bool> {
    if !SLOTS.contains(&slot.as_str()) {
        return Err(BridgeError::new("unknown_slot", format!("no slot named {slot:?}")));
    }
    let (_, cwd) = bridge.registry.lock().unwrap().verify_executable(&executable_id)?;
    match detect_infinite_fusion(&cwd) {
        Ok(found) if found.game_folder == cwd => {}
        _ => return Err(BridgeError::new("no_saves", "this program is not Infinite Fusion 2")),
    }
    set_pick(&executable_id, &slot, save_dir(&app, INFINITE_FUSION_2)?);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the build directory with spaces and non-ASCII in
    /// its name, holding a save folder and a Pipit data folder.
    fn scratch() -> (PathBuf, PathBuf) {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("saves-tests")
            .join(new_id("t_"))
            .join("Données é 日本");
        let saves = base.join("infinitefusion-hoenn");
        let data = base.join("pipit data");
        fs::create_dir_all(&saves).unwrap();
        fs::create_dir_all(&data).unwrap();
        (saves, data)
    }

    fn save(dir: &Path, name: &str, bytes: &[u8]) {
        fs::write(dir.join(name), bytes).unwrap();
    }

    /// Every file in a folder with its bytes, sorted by name.
    fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), fs::read(&p).unwrap()))
            .collect();
        files.sort();
        files
    }

    fn holds(data: &Path) -> usize {
        fs::read_dir(data.join(HOLDS)).map_or(0, |d| d.count())
    }

    #[test]
    fn slots_are_listed_in_the_games_order_with_their_sizes() {
        let (saves, _) = scratch();
        save(&saves, "File B.rxdata", b"bbbb");
        save(&saves, "Auto 1.rxdata", b"a");
        save(&saves, "Backup000.rxdata", b"not a slot");
        save(&saves, "File Z.rxdata", b"not a slot");
        fs::create_dir(saves.join("File C.rxdata")).unwrap();
        let slots = list_slots(&saves).unwrap();
        let names: Vec<_> = slots.iter().map(|s| (s.name.as_str(), s.size)).collect();
        assert_eq!(names, [("Auto 1", 1), ("File B", 4)]);
        assert!(slots.iter().all(|s| s.modified_ms > 0));
        assert_eq!(list_slots(&saves.join("missing")).unwrap(), []);
    }

    #[test]
    fn a_hold_leaves_only_the_picked_slot_and_restore_puts_back_every_byte() {
        let (saves, data) = scratch();
        save(&saves, "Auto 1.rxdata", b"auto one");
        save(&saves, "File A.rxdata", &[0, 1, 2, 255]);
        save(&saves, "File B.rxdata", b"bee");
        save(&saves, "Backup000.rxdata", b"the game's own backup");
        let before = snapshot(&saves);

        let hold = prepare(&saves, &data, "File B", "x_game").unwrap().expect("a hold");
        let during: Vec<_> = snapshot(&saves).into_iter().map(|(n, _)| n).collect();
        assert_eq!(during, ["Backup000.rxdata", "File B.rxdata"]);
        let manifest: Manifest =
            serde_json::from_slice(&fs::read(hold.dir.join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(manifest.owner, "x_game");
        assert_eq!(manifest.picked, "File B");
        assert_eq!(manifest.moved, ["Auto 1", "File A"]);

        // Every save, slots and the game's backups, was copied first.
        let backups: Vec<_> =
            fs::read_dir(data.join(BACKUPS)).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(snapshot(&backups[0]), before);

        assert_eq!(restore(&hold).unwrap(), []);
        assert_eq!(snapshot(&saves), before);
        assert!(!hold.dir.exists());
    }

    #[test]
    fn with_fewer_than_two_slots_nothing_moves_and_nothing_is_backed_up() {
        let (saves, data) = scratch();
        assert_eq!(prepare(&saves, &data, "File A", "x").unwrap(), None);
        save(&saves, "File A.rxdata", b"only");
        save(&saves, "Backup000.rxdata", b"backup");
        let before = snapshot(&saves);
        assert_eq!(prepare(&saves, &data, "File A", "x").unwrap(), None);
        assert_eq!(snapshot(&saves), before);
        assert!(!data.join(BACKUPS).exists());
        assert_eq!(holds(&data), 0);
    }

    #[test]
    fn an_unknown_or_empty_slot_is_refused_before_anything_moves() {
        let (saves, data) = scratch();
        save(&saves, "File A.rxdata", b"a");
        save(&saves, "File B.rxdata", b"b");
        let before = snapshot(&saves);
        assert_eq!(prepare(&saves, &data, "../File A", "x").unwrap_err().code, "unknown_slot");
        assert_eq!(prepare(&saves, &data, "File C", "x").unwrap_err().code, "unknown_slot");
        assert_eq!(snapshot(&saves), before);
        assert_eq!(holds(&data), 0);
    }

    #[test]
    fn a_slot_the_game_wrote_again_keeps_both_files() {
        let (saves, data) = scratch();
        save(&saves, "File A.rxdata", b"old a");
        save(&saves, "File B.rxdata", b"b");
        let hold = prepare(&saves, &data, "File B", "x").unwrap().unwrap();
        // The game saved a new game into File A while it was held.
        save(&saves, "File A.rxdata", b"new a");
        let clashes = restore(&hold).unwrap();
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].slot, "File A");
        assert!(
            clashes[0].kept_as.starts_with("File A (held ")
                && clashes[0].kept_as.ends_with(" UTC).rxdata")
        );
        assert_eq!(fs::read(saves.join("File A.rxdata")).unwrap(), b"new a");
        assert_eq!(fs::read(saves.join(&clashes[0].kept_as)).unwrap(), b"old a");
        assert_eq!(fs::read(saves.join("File B.rxdata")).unwrap(), b"b");
    }

    #[test]
    fn the_sweep_puts_back_a_hold_left_by_a_crash() {
        let (saves, data) = scratch();
        save(&saves, "Auto 2.rxdata", b"auto");
        save(&saves, "File A.rxdata", b"a");
        save(&saves, "File H.rxdata", b"h");
        let before = snapshot(&saves);
        let hold = prepare(&saves, &data, "File A", "x").unwrap().unwrap();
        // Pipit stops here; a stray half-made hold sits beside it.
        let stray = data.join(HOLDS).join("h_stray");
        fs::create_dir_all(&stray).unwrap();
        assert_eq!(sweep(&data), []);
        assert_eq!(snapshot(&saves), before);
        assert!(!hold.dir.exists() && !stray.exists());
        assert_eq!(sweep(&data), []);
    }

    #[test]
    fn only_the_last_ten_backups_are_kept() {
        let (saves, data) = scratch();
        save(&saves, "File A.rxdata", b"a");
        save(&saves, "File B.rxdata", b"b");
        for _ in 0..12 {
            let hold = prepare(&saves, &data, "File A", "x").unwrap().unwrap();
            restore(&hold).unwrap();
        }
        assert_eq!(fs::read_dir(data.join(BACKUPS)).unwrap().count(), KEEP_BACKUPS);
    }

    #[test]
    fn stamps_read_as_utc_dates_without_colons() {
        assert_eq!(stamp(0), "1970-01-01 00-00 UTC");
        assert_eq!(stamp(1_796_679_000_000), "2026-12-07 21-30 UTC");
        assert_eq!(stamp(951_782_400_000), "2000-02-29 00-00 UTC");
    }
}
