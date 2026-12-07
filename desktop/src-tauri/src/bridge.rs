//! The launch bridge: the only native commands the web app can reach.
//!
//! The page never hands the shell a path. The user picks a folder through a
//! native dialog the page cannot steer, then names a program inside it; the
//! shell keeps both in an allowlist under random ids and re-checks every entry
//! on each use. Design and threat model: `docs/research/desktop-launch-bridge.md`.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::games::{detect_infinite_fusion, Detected};
use crate::host::{session_level, CssRect, Hosts, Layer, MainWindow};
use crate::runs::{Exited, Runs, Started};

/// What a command returns when it refuses. The web side switches on `code`;
/// `message` is only for logs.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

impl BridgeError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), run_id: None }
    }
}

pub type BridgeResult<T> = Result<T, BridgeError>;

/// A folder the user picked: the path as the dialog gave it (shown, and used as
/// the working directory) and its canonical form (used for every comparison).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub path: PathBuf,
    pub canonical: PathBuf,
}

/// A program the user named inside one of their folders.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Executable {
    pub folder_id: String,
    pub file_name: String,
    pub canonical: PathBuf,
}

/// The allowlist. Ids are opaque and random so the page cannot guess one it
/// was never given.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Registry {
    pub folders: BTreeMap<String, Folder>,
    pub executables: BTreeMap<String, Executable>,
}

/// 128 random bits in hex behind a kind prefix (`f_`, `x_`, `r_`).
pub fn new_id(prefix: &str) -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source failed");
    let mut id = String::with_capacity(prefix.len() + 32);
    id.push_str(prefix);
    for b in bytes {
        id.push_str(&format!("{b:02x}"));
    }
    id
}

/// `dunce` keeps the `\\?\` prefix off Windows paths where it can: several
/// programs misbehave when their working directory carries it.
fn canonical(path: &Path) -> io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// A program name is one plain path component: no separators, no stream or
/// drive colon, no `.`/`..`, nothing Windows would silently trim or reject.
pub(crate) fn check_file_name(name: &str) -> BridgeResult<()> {
    let bad = |why: &str| Err(BridgeError::new("bad_file_name", format!("{why}: {name:?}")));
    if name.is_empty() || name.len() > 255 {
        return bad("empty or too long");
    }
    if name.chars().any(|c| {
        matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
    }) {
        return bad("forbidden character");
    }
    if name.ends_with('.') || name.ends_with(' ') || name.starts_with(' ') {
        return bad("leading space or trailing dot or space");
    }
    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(c)), None) if c == OsStr::new(name) => Ok(()),
        _ => bad("not a single file name"),
    }
}

/// Only `.exe` on Windows: batch files run through `cmd.exe`, whose argument
/// parsing cannot be made safe. Elsewhere the file must be executable.
#[cfg(windows)]
fn check_runnable(path: &Path) -> BridgeResult<()> {
    match path.extension() {
        Some(ext) if ext.eq_ignore_ascii_case("exe") => Ok(()),
        _ => Err(BridgeError::new("unsupported_type", "only .exe programs can be added")),
    }
}

#[cfg(unix)]
fn check_runnable(path: &Path) -> BridgeResult<()> {
    use std::os::unix::fs::PermissionsExt;
    match fs::metadata(path) {
        Ok(meta) if meta.permissions().mode() & 0o111 != 0 => Ok(()),
        _ => Err(BridgeError::new("unsupported_type", "the file is not executable")),
    }
}

/// Resolves `name` inside `folder` and proves it is a runnable file sitting
/// directly in that folder once links and junctions are resolved.
fn resolve_executable(folder: &Folder, name: &str) -> BridgeResult<PathBuf> {
    check_file_name(name)?;
    let joined = folder.canonical.join(name);
    let resolved = match canonical(&joined) {
        Ok(path) => path,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(BridgeError::new("not_found", format!("no {name:?} in the folder")))
        }
        Err(e) => return Err(BridgeError::new("not_found", e.to_string())),
    };
    if resolved.parent() != Some(folder.canonical.as_path()) {
        return Err(BridgeError::new(
            "outside_folder",
            format!("{name:?} leads outside the folder"),
        ));
    }
    if !resolved.is_file() {
        return Err(BridgeError::new("not_a_file", format!("{name:?} is not a file")));
    }
    check_runnable(&resolved)?;
    Ok(resolved)
}

/// Whether a stored folder still exists and still resolves to the same place.
fn folder_alive(folder: &Folder) -> bool {
    folder.path.is_dir() && canonical(&folder.path).is_ok_and(|c| c == folder.canonical)
}

impl Registry {
    /// Adds a folder the dialog returned, or finds the id it already has.
    /// Returns the id and whether the registry changed.
    pub fn add_folder(&mut self, path: PathBuf) -> BridgeResult<(String, bool)> {
        if path.to_str().is_none() {
            return Err(BridgeError::new(
                "folder_unreadable",
                "the folder's name is not valid Unicode",
            ));
        }
        let canonical = canonical(&path).ok().filter(|c| c.is_dir()).ok_or_else(|| {
            BridgeError::new("folder_unreadable", format!("cannot open {}", path.display()))
        })?;
        if canonical.parent().is_none() {
            return Err(BridgeError::new("folder_too_broad", "pick a folder, not a whole drive"));
        }
        if let Some((id, _)) = self.folders.iter().find(|(_, f)| f.canonical == canonical) {
            return Ok((id.clone(), false));
        }
        let id = new_id("f_");
        self.folders.insert(id.clone(), Folder { path, canonical });
        Ok((id, true))
    }

    /// Registers a program in a known folder, or finds the id it already has.
    /// Returns the id and whether the registry changed.
    pub fn add_executable(
        &mut self,
        folder_id: &str,
        file_name: &str,
    ) -> BridgeResult<(String, bool)> {
        let folder = self
            .folders
            .get(folder_id)
            .ok_or_else(|| BridgeError::new("unknown_folder", "no such folder id"))?;
        if !folder_alive(folder) {
            return Err(BridgeError::new("not_found", "the folder no longer exists"));
        }
        let resolved = resolve_executable(folder, file_name)?;
        if let Some((id, _)) = self.executables.iter().find(|(_, x)| x.canonical == resolved) {
            return Ok((id.clone(), false));
        }
        let id = new_id("x_");
        let entry = Executable {
            folder_id: folder_id.to_owned(),
            file_name: file_name.to_owned(),
            canonical: resolved,
        };
        self.executables.insert(id.clone(), entry);
        Ok((id, true))
    }

    /// Re-checks a registered program right before it is used. Returns the
    /// program's canonical path and the folder to run it in.
    pub fn verify_executable(&self, executable_id: &str) -> BridgeResult<(PathBuf, PathBuf)> {
        let exe = self
            .executables
            .get(executable_id)
            .ok_or_else(|| BridgeError::new("unknown_executable", "no such program id"))?;
        let folder = self
            .folders
            .get(&exe.folder_id)
            .filter(|f| folder_alive(f))
            .ok_or_else(|| BridgeError::new("file_missing", "the program's folder is gone"))?;
        match resolve_executable(folder, &exe.file_name) {
            Ok(resolved) if resolved == exe.canonical => Ok((resolved, folder.path.clone())),
            Ok(_) => Err(BridgeError::new("outside_folder", "the program now resolves elsewhere")),
            Err(e) if e.code == "outside_folder" => Err(e),
            Err(e) => Err(BridgeError::new("file_missing", e.message)),
        }
    }

    /// Drops an id; a folder takes its programs with it.
    pub fn forget(&mut self, id: &str) -> BridgeResult<()> {
        if self.folders.remove(id).is_some() {
            self.executables.retain(|_, x| x.folder_id != id);
            Ok(())
        } else if self.executables.remove(id).is_some() {
            Ok(())
        } else {
            Err(BridgeError::new("unknown_id", "no such id"))
        }
    }

    /// Drops every entry that no longer checks out. Returns whether any went.
    pub fn prune(&mut self) -> bool {
        let before = (self.folders.len(), self.executables.len());
        self.folders.retain(|_, f| folder_alive(f));
        let alive: Vec<String> = self
            .executables
            .keys()
            .filter(|id| self.verify_executable(id).is_ok())
            .cloned()
            .collect();
        self.executables.retain(|id, _| alive.contains(id));
        before != (self.folders.len(), self.executables.len())
    }
}

/// The allowlist plus where it is saved, and the programs running now; held
/// in Tauri's managed state.
pub struct Bridge {
    pub registry: Mutex<Registry>,
    file: Option<PathBuf>,
    pub runs: Runs,
    /// The runs shown inside the main window instead of their own.
    pub hosts: Hosts,
}

impl Bridge {
    /// Loads `registry.json`, dropping entries whose files went away.
    fn load(file: Option<PathBuf>) -> Self {
        let mut registry = file
            .as_deref()
            .and_then(|f| fs::read(f).ok())
            .and_then(|bytes| match serde_json::from_slice::<Registry>(&bytes) {
                Ok(r) => Some(r),
                Err(e) => {
                    eprintln!("launch bridge: ignoring an unreadable registry: {e}");
                    None
                }
            })
            .unwrap_or_default();
        let pruned = registry.prune();
        let bridge = Self {
            registry: Mutex::new(registry),
            file,
            runs: Runs::default(),
            hosts: Hosts::default(),
        };
        if pruned {
            bridge.save(&bridge.registry.lock().unwrap());
        }
        bridge
    }

    /// Writes the registry through a temporary file so a crash never leaves
    /// half a file behind. A failed save is logged, not fatal: the session
    /// keeps working from memory.
    pub fn save(&self, registry: &Registry) {
        let Some(file) = &self.file else { return };
        let result = (|| -> io::Result<()> {
            if let Some(dir) = file.parent() {
                fs::create_dir_all(dir)?;
            }
            let tmp = file.with_extension("json.tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(registry)?)?;
            fs::rename(&tmp, file)
        })();
        if let Err(e) = result {
            eprintln!("launch bridge: could not save {}: {e}", file.display());
        }
    }

    /// Starts a registered program after checking it again: the file may have
    /// changed since it was added. (A swap between this check and the spawn
    /// cannot be ruled out; the folder is the user's own.)
    ///
    /// With a save slot picked for it (`saves::pick_save_slot`), the other
    /// slots are set aside first and put back when the run ends, or at once
    /// if it does not start; what came back beside a newer save is in the
    /// exit's `save_clashes`.
    pub fn launch(
        &self,
        executable_id: &str,
        args: &[String],
        on_start: impl FnOnce(&Started),
        on_exit: impl FnOnce(Exited) + Send + 'static,
    ) -> BridgeResult<Started> {
        let pick = crate::saves::take_pick(executable_id);
        check_args(args)?;
        let (exe, cwd) = self.registry.lock().unwrap().verify_executable(executable_id)?;
        // A second launch of a running game is refused below; its saves stay as they are.
        let running = self.runs.list().iter().any(|r| r.executable_id == executable_id);
        let hold = match pick {
            Some((slot, save_dir)) if !running => {
                let data_dir = self.file.as_deref().and_then(Path::parent).ok_or_else(|| {
                    BridgeError::new("hold_failed", "Pipit has no data folder to hold saves in")
                })?;
                crate::saves::prepare(&save_dir, data_dir, &slot, executable_id)?
            }
            _ => None,
        };
        let exit_hold = hold.clone();
        let started =
            self.runs.start(executable_id, &exe, &cwd, args, on_start, move |mut exited| {
                if let Some(hold) = exit_hold {
                    exited.save_clashes = put_back(&hold);
                }
                on_exit(exited)
            });
        if let (Err(_), Some(hold)) = (&started, &hold) {
            put_back(hold);
        }
        started
    }

    /// Stops a run. A hosted game is first asked to close as if its close
    /// button were pressed (it may save its settings) and killed only if it
    /// is still running after `CLOSE_GRACE`. Blocks; never call it on the
    /// main window's thread while a game is hosted, since the game's window
    /// waits on that thread while it closes.
    pub fn stop_run(&self, run_id: &str) -> BridgeResult<()> {
        // The game's mixer level goes back first, while its session surely
        // exists: a closing game may drop it before its window goes.
        self.hosts.restore_sound(run_id);
        let asked = self.hosts.run_ids().iter().any(|id| id == run_id)
            && self.runs.mark_stopped(run_id)
            && self.hosts.close(run_id);
        if asked {
            let deadline = Instant::now() + CLOSE_GRACE;
            while Instant::now() < deadline {
                if !self.runs.is_live(run_id) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        // Killed now: no window closes, so the game's sound is put back here.
        self.hosts.restore_sound(run_id);
        match self.runs.stop(run_id) {
            Err(e) if asked && e.code == "unknown_run" => Ok(()),
            result => result,
        }
    }

    /// Kills every hosted game at once, without the grace: called when the
    /// main window closes, which would otherwise take the game's window
    /// down with it and leave the game running blind.
    pub fn kill_hosted(&self) {
        for run_id in self.hosts.run_ids() {
            self.hosts.restore_sound(&run_id);
            if let Err(e) = self.runs.stop(&run_id) {
                eprintln!("launch bridge: could not stop hosted run {run_id}: {}", e.message);
            }
        }
    }
}

/// Puts a hold's slots back; one that cannot go back stays held for the
/// sweep at the next start, and is logged.
fn put_back(hold: &crate::saves::Hold) -> Vec<crate::saves::Clash> {
    crate::saves::restore(hold).unwrap_or_else(|e| {
        eprintln!(
            "launch bridge: could not put back the saves held in {}: {e}",
            hold.dir.display()
        );
        Vec::new()
    })
}

/// How long a hosted game gets to close by itself when stopped.
const CLOSE_GRACE: Duration = Duration::from_secs(3);

/// Arguments reach the program as separate argv entries, never through a
/// shell; these limits only keep a hostile page from passing absurd amounts.
fn check_args(args: &[String]) -> BridgeResult<()> {
    const MAX_ARGS: usize = 64;
    const MAX_ARG_BYTES: usize = 4096;
    if args.len() > MAX_ARGS {
        return Err(BridgeError::new("bad_args", format!("at most {MAX_ARGS} arguments")));
    }
    if args.iter().any(|a| a.len() > MAX_ARG_BYTES || a.contains('\0')) {
        return Err(BridgeError::new(
            "bad_args",
            format!("an argument is over {MAX_ARG_BYTES} bytes or holds NUL"),
        ));
    }
    Ok(())
}

/// Registers the bridge's state; called from the builder's `setup`.
pub fn setup(app: &AppHandle) {
    let file = app.path().app_data_dir().ok().map(|dir| dir.join("registry.json"));
    // Saves set aside for a game when Pipit or the game crashed go back first.
    if let Some(data_dir) = file.as_deref().and_then(Path::parent) {
        for clash in crate::saves::sweep(data_dir) {
            eprintln!("saves: {} came back as {}", clash.slot, clash.kept_as);
        }
    }
    app.manage(Bridge::load(file));
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedFolder {
    folder_id: String,
    display_path: String,
}

/// Opens the native folder picker over the main window. The page can only ask
/// for it to open; title, start folder and filters are the shell's.
#[tauri::command]
pub async fn pick_folder(
    window: WebviewWindow,
    bridge: State<'_, Bridge>,
) -> BridgeResult<Option<PickedFolder>> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Choose the folder of the program")
        .set_parent(&window)
        .pick_folder()
        .await;
    let Some(handle) = picked else { return Ok(None) };
    let path = handle.path().to_path_buf();
    let mut registry = bridge.registry.lock().unwrap();
    let (folder_id, changed) = registry.add_folder(path.clone())?;
    if changed {
        bridge.save(&registry);
    }
    Ok(Some(PickedFolder { folder_id, display_path: path.display().to_string() }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckedExecutable {
    executable_id: String,
    folder_id: String,
    file_name: String,
    folder_path: String,
}

/// Checks that `file_name` is a program directly inside the picked folder and
/// registers it as launchable.
#[tauri::command]
pub async fn check_executable(
    folder_id: String,
    file_name: String,
    bridge: State<'_, Bridge>,
) -> BridgeResult<CheckedExecutable> {
    let mut registry = bridge.registry.lock().unwrap();
    let (executable_id, changed) = registry.add_executable(&folder_id, &file_name)?;
    if changed {
        bridge.save(&registry);
    }
    let folder_path = registry.folders[&folder_id].path.display().to_string();
    Ok(CheckedExecutable { executable_id, folder_id, file_name, folder_path })
}

/// Registers a detected game: its own folder (not the one the user picked,
/// which may only contain it) and its program. Returns what `check_executable`
/// returns and whether the registry changed.
fn register_game(
    registry: &mut Registry,
    detected: &Detected,
) -> BridgeResult<(CheckedExecutable, bool)> {
    let (folder_id, folder_changed) = registry.add_folder(detected.game_folder.clone())?;
    let added = registry.add_executable(&folder_id, &detected.exe_name);
    let (executable_id, exe_changed) = match added {
        Ok(ids) => ids,
        Err(e) => {
            // Do not leave a folder behind that no entry will ever use.
            if folder_changed {
                registry.folders.remove(&folder_id);
            }
            return Err(e);
        }
    };
    let folder_path = registry.folders[&folder_id].path.display().to_string();
    let checked = CheckedExecutable {
        executable_id,
        folder_id,
        file_name: detected.exe_name.clone(),
        folder_path,
    };
    Ok((checked, folder_changed || exe_changed))
}

/// Opens the folder picker for Pokémon Infinite Fusion 2, finds the game in
/// what was picked (or one folder down) and registers its own program, never
/// a launcher. `None` when the user cancels; a wrong folder is refused with
/// `not_the_game`, `game_no_program` or `game_ambiguous`, whose `message` is
/// the sentence to show.
#[tauri::command]
pub async fn pick_infinite_fusion(
    window: WebviewWindow,
    bridge: State<'_, Bridge>,
) -> BridgeResult<Option<CheckedExecutable>> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Choose the Pokémon Infinite Fusion 2 folder")
        .set_parent(&window)
        .pick_folder()
        .await;
    let Some(handle) = picked else { return Ok(None) };
    let root = handle.path().to_path_buf();
    if root.to_str().is_none() {
        return Err(BridgeError::new(
            "folder_unreadable",
            "the folder's name is not valid Unicode",
        ));
    }
    let detected = detect_infinite_fusion(&root)?;
    let mut registry = bridge.registry.lock().unwrap();
    let (checked, changed) = register_game(&mut registry, &detected)?;
    if changed {
        bridge.save(&registry);
    }
    Ok(Some(checked))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    folder_id: String,
    display_path: String,
    exists: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutableEntry {
    executable_id: String,
    folder_id: String,
    file_name: String,
    exists: bool,
}

#[derive(Serialize)]
pub struct RegistryListing {
    folders: Vec<FolderEntry>,
    executables: Vec<ExecutableEntry>,
}

/// Everything in the allowlist, each entry re-checked on disk.
#[tauri::command]
pub async fn list_registry(bridge: State<'_, Bridge>) -> BridgeResult<RegistryListing> {
    let registry = bridge.registry.lock().unwrap();
    let folders = registry
        .folders
        .iter()
        .map(|(id, f)| FolderEntry {
            folder_id: id.clone(),
            display_path: f.path.display().to_string(),
            exists: folder_alive(f),
        })
        .collect();
    let executables = registry
        .executables
        .iter()
        .map(|(id, x)| ExecutableEntry {
            executable_id: id.clone(),
            folder_id: x.folder_id.clone(),
            file_name: x.file_name.clone(),
            exists: registry.verify_executable(id).is_ok(),
        })
        .collect();
    Ok(RegistryListing { folders, executables })
}

/// Removes a folder (with its programs) or a single program from the allowlist.
#[tauri::command]
pub async fn forget(id: String, bridge: State<'_, Bridge>) -> BridgeResult<bool> {
    let mut registry = bridge.registry.lock().unwrap();
    registry.forget(&id)?;
    bridge.save(&registry);
    Ok(true)
}

/// Sent to the main window when a program starts and when it ends.
const STARTED_EVENT: &str = "desktop://started";
const EXITED_EVENT: &str = "desktop://exited";
/// Sent when a hosted game's window is taken in, and when it is gone.
const HOSTED_EVENT: &str = "desktop://hosted";

fn emit(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(e) = app.emit_to("main", event, payload) {
        eprintln!("launch bridge: could not send {event}: {e}");
    }
}

/// The main window's native handle, which a hosted game's window goes into.
#[cfg(windows)]
fn main_window(app: &AppHandle) -> BridgeResult<MainWindow> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| BridgeError::new("host_failed", "no main window"))?;
    let hwnd = window.hwnd().map_err(|e| BridgeError::new("host_failed", e.to_string()))?;
    Ok(MainWindow(hwnd.0 as isize))
}

#[cfg(not(windows))]
fn main_window(_app: &AppHandle) -> BridgeResult<MainWindow> {
    Err(BridgeError::new("not_available", "hosting a game is only available on Windows"))
}

/// WebView2 draws the page over every sibling window, so a hosted game is
/// only seen where the page is transparent: the webview's own background is
/// cleared while a game is hosted (the page then leaves its game box clear)
/// and restored once none is left.
fn see_through(app: &AppHandle, clear: bool) {
    let Some(window) = app.get_webview_window("main") else { return };
    let color = clear.then_some(tauri::window::Color(0, 0, 0, 0));
    if let Err(e) = window.set_background_color(color) {
        eprintln!("launch bridge: could not change the page background: {e}");
    }
}

/// Starts a program the user registered, in its folder. `desktop://started`
/// is sent before this returns and `desktop://exited` exactly once later.
/// Closing the window does not stop the program: it is the user's own,
/// unless it is `hosted`: then its window is taken into Pipit's own
/// (`host.rs`; `desktop://hosted` reports it) and closing Pipit stops it.
#[tauri::command]
pub async fn launch(
    app: AppHandle,
    executable_id: String,
    args: Option<Vec<String>>,
    hosted: Option<bool>,
    bridge: State<'_, Bridge>,
) -> BridgeResult<Started> {
    let parent = if hosted.unwrap_or(false) { Some(main_window(&app)?) } else { None };
    if parent.is_some() {
        see_through(&app, true);
    }
    let exit_app = app.clone();
    let mut host_error = None;
    let started = bridge.launch(
        &executable_id,
        &args.unwrap_or_default(),
        |started| {
            emit(&app, STARTED_EVENT, started.clone());
            if let Some(parent) = parent {
                let host_app = app.clone();
                let notify = move |event| emit(&host_app, HOSTED_EVENT, event);
                if let Err(e) = bridge.hosts.attach(&started.run_id, started.pid, parent, notify) {
                    host_error = Some(e);
                }
            }
        },
        move |exited| {
            let hosts = &exit_app.state::<Bridge>().hosts;
            if hosts.release(&exited.run_id) && hosts.run_ids().is_empty() {
                see_through(&exit_app, false);
            }
            emit(&exit_app, EXITED_EVENT, exited)
        },
    );
    let started = match started {
        Ok(started) => started,
        Err(e) => {
            if parent.is_some() && bridge.hosts.run_ids().is_empty() {
                see_through(&app, false);
            }
            return Err(e);
        }
    };
    if let Some(e) = host_error {
        // A game that cannot be hosted would show its own window: end it.
        let _ = bridge.runs.stop(&started.run_id);
        if bridge.hosts.run_ids().is_empty() {
            see_through(&app, false);
        }
        return Err(e);
    }
    Ok(started)
}

/// Stops a live run (on Windows with the programs it started). Its
/// `desktop://exited` follows with `stopped: true`. A hosted game is asked
/// to close first.
#[tauri::command]
pub async fn stop(app: AppHandle, run_id: String) -> BridgeResult<bool> {
    // taskkill and a hosted game's grace take a moment: keep them off the
    // async workers and off the main thread.
    tauri::async_runtime::spawn_blocking(move || app.state::<Bridge>().stop_run(&run_id))
        .await
        .map_err(|e| BridgeError::new("stop_failed", e.to_string()))??;
    Ok(true)
}

/// Puts a hosted game over the page's game box (`rect` in CSS pixels,
/// `scale` the page's `devicePixelRatio`) in `layer`: `"front"` (the game
/// takes mouse and touch), `"behind"` (still seen, the page takes the input,
/// for an overlay over the game) or `"hidden"` (the game keeps running).
#[tauri::command]
pub async fn host_place(
    run_id: String,
    rect: CssRect,
    scale: f64,
    layer: Layer,
    bridge: State<'_, Bridge>,
) -> BridgeResult<bool> {
    bridge.hosts.place(&run_id, rect, scale, layer)?;
    Ok(true)
}

/// Sends one key press or release to a hosted game, the key named by
/// `KeyboardEvent.code` (`"KeyX"`, `"ArrowUp"`, `"Enter"`…): how Pipit's
/// controller mapping and touch buttons reach it.
#[tauri::command]
pub async fn host_key(
    run_id: String,
    code: String,
    down: bool,
    bridge: State<'_, Bridge>,
) -> BridgeResult<bool> {
    bridge.hosts.key(&run_id, &code, down)?;
    Ok(true)
}

/// Sets a hosted game's own sound (Pipit's `volume` 0 to 1, and `muted`):
/// the game plays through its own audio session, which Pipit's page audio
/// cannot reach. Applied once the game has made a sound.
#[tauri::command]
pub async fn host_volume(
    run_id: String,
    volume: f64,
    muted: bool,
    bridge: State<'_, Bridge>,
) -> BridgeResult<bool> {
    let level = session_level(volume, muted)
        .ok_or_else(|| BridgeError::new("bad_volume", "the volume is not a number"))?;
    bridge.hosts.sound(&run_id, level)?;
    Ok(true)
}

/// Gives the keyboard focus to a hosted game, so the keyboard drives it
/// directly. Runs on the main window's thread, whose input the game shares.
#[tauri::command]
pub async fn host_focus(app: AppHandle, run_id: String) -> BridgeResult<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    let main_app = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(main_app.state::<Bridge>().hosts.focus(&run_id));
    })
    .map_err(|e| BridgeError::new("host_failed", e.to_string()))?;
    tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| BridgeError::new("host_failed", e.to_string()))?
        .map_err(|e| BridgeError::new("host_failed", e.to_string()))??;
    Ok(true)
}

/// The runs still alive, so a reloaded page can catch up.
#[tauri::command]
pub async fn list_runs(bridge: State<'_, Bridge>) -> BridgeResult<Vec<Started>> {
    Ok(bridge.runs.list())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the build directory (not the system temp, which
    /// may sit on a full drive), with spaces and non-ASCII in its name.
    fn scratch() -> PathBuf {
        let base = std::env::current_exe().unwrap().parent().unwrap().join("bridge-tests");
        let dir = base.join(new_id("t_")).join("Jeux é 日本");
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn program(dir: &Path, name: &str) {
        fs::write(dir.join(name), b"MZ").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[cfg(windows)]
    const GAME: &str = "Mon Jeu é.exe";
    #[cfg(unix)]
    const GAME: &str = "Mon Jeu é";

    #[test]
    fn launch_refuses_unknown_ids_raw_paths_and_bad_args() {
        let dir = scratch();
        program(&dir, GAME);
        let bridge = Bridge::load(None);
        let launch =
            |id: &str, args: &[String]| bridge.launch(id, args, |_| {}, |_| {}).unwrap_err().code;
        assert_eq!(launch("x_nope", &[]), "unknown_executable");
        assert_eq!(launch(dir.join(GAME).to_str().unwrap(), &[]), "unknown_executable");
        assert_eq!(launch("cmd.exe /c calc", &[]), "unknown_executable");

        let exe_id = {
            let mut registry = bridge.registry.lock().unwrap();
            let (folder_id, _) = registry.add_folder(dir.clone()).unwrap();
            registry.add_executable(&folder_id, GAME).unwrap().0
        };
        assert_eq!(launch(&exe_id, &vec!["a".to_owned(); 65]), "bad_args");
        assert_eq!(launch(&exe_id, &["x".repeat(4097)]), "bad_args");
        assert_eq!(launch(&exe_id, &["a\0b".to_owned()]), "bad_args");
        fs::remove_file(dir.join(GAME)).unwrap();
        assert_eq!(launch(&exe_id, &[]), "file_missing");
        assert!(bridge.runs.list().is_empty());
    }

    /// The whole path a launch takes: a program registered in a folder with
    /// spaces and non-ASCII runs there and its exit code comes back.
    #[cfg(windows)]
    #[test]
    fn a_registered_program_launches_in_its_folder() {
        let dir = scratch();
        let system = std::env::var_os("SystemRoot").unwrap();
        fs::copy(Path::new(&system).join("System32").join("cmd.exe"), dir.join(GAME)).unwrap();
        let bridge = Bridge::load(None);
        let exe_id = {
            let mut registry = bridge.registry.lock().unwrap();
            let (folder_id, _) = registry.add_folder(dir.clone()).unwrap();
            registry.add_executable(&folder_id, GAME).unwrap().0
        };
        fs::write(dir.join("ici.txt"), b"").unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let args = ["/d", "/c", "if exist ici.txt (exit 5) else (exit 9)"].map(String::from);
        let started = bridge.launch(&exe_id, &args, |_| {}, move |e| tx.send(e).unwrap()).unwrap();
        let exited = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert_eq!(
            (exited.run_id, exited.executable_id, exited.code),
            (started.run_id, exe_id, Some(5))
        );
    }

    /// A bridge keeping its data beside `dir`, with `GAME` in `dir`
    /// registered, and a save folder beside it holding three slots.
    fn bridge_with_saves(dir: &Path) -> (Bridge, String, PathBuf) {
        let base = dir.parent().unwrap();
        let bridge = Bridge::load(Some(base.join("pipit data").join("registry.json")));
        let exe_id = {
            let mut registry = bridge.registry.lock().unwrap();
            let (folder_id, _) = registry.add_folder(dir.to_path_buf()).unwrap();
            registry.add_executable(&folder_id, GAME).unwrap().0
        };
        let saves = base.join("infinitefusion-hoenn");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("Auto 1.rxdata"), b"auto").unwrap();
        fs::write(saves.join("File A.rxdata"), [0, 1, 2, 255]).unwrap();
        fs::write(saves.join("File B.rxdata"), b"bee").unwrap();
        (bridge, exe_id, saves)
    }

    /// Every file in a folder with its bytes, sorted by name.
    fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), fs::read(&p).unwrap()))
            .collect();
        files.sort();
        files
    }

    fn holds(bridge: &Bridge) -> usize {
        let data = bridge.file.as_deref().unwrap().parent().unwrap();
        fs::read_dir(data.join("save-holds")).map_or(0, |d| d.count())
    }

    /// A run with a picked slot sees only that slot, and once it exits the
    /// save folder is exactly as it was, with a backup taken.
    #[cfg(windows)]
    #[test]
    fn a_run_with_a_picked_slot_leaves_the_saves_as_they_were() {
        let dir = scratch();
        let system = std::env::var_os("SystemRoot").unwrap();
        fs::copy(Path::new(&system).join("System32").join("cmd.exe"), dir.join(GAME)).unwrap();
        let (bridge, exe_id, saves) = bridge_with_saves(&dir);
        let before = files(&saves);

        crate::saves::set_pick(&exe_id, "File B", saves.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let during = std::cell::RefCell::new(Vec::new());
        let args = ["/d", "/c", "exit 4"].map(String::from);
        bridge
            .launch(
                &exe_id,
                &args,
                |_| *during.borrow_mut() = files(&saves),
                move |e| tx.send(e).unwrap(),
            )
            .unwrap();
        let exited = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();

        assert_eq!(during.into_inner(), [("File B.rxdata".to_owned(), b"bee".to_vec())]);
        assert_eq!((exited.code, exited.save_clashes.len()), (Some(4), 0));
        assert_eq!(files(&saves), before);
        assert_eq!(holds(&bridge), 0);
        let data = bridge.file.as_deref().unwrap().parent().unwrap();
        let backups: Vec<_> =
            fs::read_dir(data.join("save-backups")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(files(&backups[0]), before);
        // The pick was used up: the next launch moves nothing.
        assert!(crate::saves::take_pick(&exe_id).is_none());
    }

    /// A held slot the game saved into meanwhile comes back beside the new
    /// save, and the exit reports it.
    #[cfg(windows)]
    #[test]
    fn a_clash_comes_back_with_the_exit() {
        let dir = scratch();
        let system = std::env::var_os("SystemRoot").unwrap();
        fs::copy(Path::new(&system).join("System32").join("cmd.exe"), dir.join(GAME)).unwrap();
        let (bridge, exe_id, saves) = bridge_with_saves(&dir);

        crate::saves::set_pick(&exe_id, "File B", saves.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let args = ["/d", "/c", "exit 0"].map(String::from);
        let game_saves = |_: &Started| fs::write(saves.join("File A.rxdata"), b"new a").unwrap();
        bridge.launch(&exe_id, &args, game_saves, move |e| tx.send(e).unwrap()).unwrap();
        let exited = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();

        let [clash] = exited.save_clashes.as_slice() else { panic!("{:?}", exited.save_clashes) };
        assert_eq!(clash.slot, "File A");
        assert_eq!(fs::read(saves.join("File A.rxdata")).unwrap(), b"new a");
        assert_eq!(fs::read(saves.join(&clash.kept_as)).unwrap(), [0, 1, 2, 255]);
        assert_eq!(fs::read(saves.join("Auto 1.rxdata")).unwrap(), b"auto");
        assert_eq!(holds(&bridge), 0);
    }

    /// A launch that never starts puts the held slots back at once, and a
    /// refused one uses up its pick without moving anything.
    #[test]
    fn a_launch_that_fails_leaves_the_saves_as_they_were() {
        let dir = scratch();
        program(&dir, GAME); // not a real program: the spawn fails
        let (bridge, exe_id, saves) = bridge_with_saves(&dir);
        let before = files(&saves);

        crate::saves::set_pick(&exe_id, "File A", saves.clone());
        let err = bridge.launch(&exe_id, &[], |_| {}, |_| {}).unwrap_err();
        assert_eq!(err.code, "spawn_failed");
        assert_eq!(files(&saves), before);
        assert_eq!(holds(&bridge), 0);

        crate::saves::set_pick(&exe_id, "File A", saves.clone());
        let bad = bridge.launch(&exe_id, &["a\0b".to_owned()], |_| {}, |_| {}).unwrap_err();
        assert_eq!(bad.code, "bad_args");
        assert!(crate::saves::take_pick(&exe_id).is_none());
        assert_eq!(files(&saves), before);
    }

    #[test]
    fn ids_are_random_and_prefixed() {
        let (a, b) = (new_id("f_"), new_id("f_"));
        assert!(a.starts_with("f_") && a.len() == 34);
        assert_ne!(a, b);
    }

    #[test]
    fn file_names_must_be_one_plain_component() {
        for name in [
            "",
            ".",
            "..",
            "..\\x.exe",
            "../x.exe",
            "a/b.exe",
            "a\\b.exe",
            "x.exe:stream",
            "C:x.exe",
            "x.exe.",
            "x.exe ",
            "x\0.exe",
            "*.exe",
        ] {
            assert_eq!(check_file_name(name).unwrap_err().code, "bad_file_name", "{name:?}");
        }
        for name in ["game.exe", "Mon Jeu é.exe", "日本.exe", ".hidden.exe"] {
            assert!(check_file_name(name).is_ok(), "{name:?}");
        }
    }

    #[test]
    fn a_program_in_a_unicode_folder_with_spaces_registers_once() {
        let dir = scratch();
        program(&dir, GAME);
        let mut registry = Registry::default();
        let (folder_id, changed) = registry.add_folder(dir.clone()).unwrap();
        assert!(changed);
        assert_eq!(registry.add_folder(dir.clone()).unwrap(), (folder_id.clone(), false));

        let (exe_id, changed) = registry.add_executable(&folder_id, GAME).unwrap();
        assert!(changed && exe_id.starts_with("x_"));
        assert_eq!(registry.add_executable(&folder_id, GAME).unwrap(), (exe_id.clone(), false));

        let (path, cwd) = registry.verify_executable(&exe_id).unwrap();
        assert_eq!(path, canonical(&dir.join(GAME)).unwrap());
        assert_eq!(cwd, dir);
    }

    #[test]
    fn refusals_carry_their_codes() {
        let dir = scratch();
        program(&dir, GAME);
        fs::create_dir(dir.join("sub.exe")).unwrap();
        let mut registry = Registry::default();
        let (folder_id, _) = registry.add_folder(dir.clone()).unwrap();
        let code = |r: &mut Registry, f: &str, n: &str| r.add_executable(f, n).unwrap_err().code;

        assert_eq!(code(&mut registry, "f_nope", GAME), "unknown_folder");
        assert_eq!(code(&mut registry, &folder_id, "missing.exe"), "not_found");
        assert_eq!(code(&mut registry, &folder_id, "sub.exe"), "not_a_file");
        assert_eq!(code(&mut registry, &folder_id, "..\\x.exe"), "bad_file_name");
        #[cfg(windows)]
        {
            program(&dir, "run.bat");
            assert_eq!(code(&mut registry, &folder_id, "run.bat"), "unsupported_type");
        }
        assert_eq!(registry.verify_executable("x_nope").unwrap_err().code, "unknown_executable");
        assert_eq!(
            registry.verify_executable(dir.join(GAME).to_str().unwrap()).unwrap_err().code,
            "unknown_executable"
        );

        let root = dir.ancestors().last().unwrap().to_path_buf();
        assert_eq!(registry.add_folder(root).unwrap_err().code, "folder_too_broad");
        assert_eq!(registry.add_folder(dir.join("gone")).unwrap_err().code, "folder_unreadable");
    }

    #[test]
    fn forgetting_a_folder_takes_its_programs_and_pruning_drops_dead_entries() {
        let dir = scratch();
        program(&dir, GAME);
        program(&dir, if cfg!(windows) { "other.exe" } else { "other" });
        let mut registry = Registry::default();
        let (folder_id, _) = registry.add_folder(dir.clone()).unwrap();
        let (exe_id, _) = registry.add_executable(&folder_id, GAME).unwrap();
        let other = if cfg!(windows) { "other.exe" } else { "other" };
        let (other_id, _) = registry.add_executable(&folder_id, other).unwrap();

        fs::remove_file(dir.join(other)).unwrap();
        assert_eq!(registry.verify_executable(&other_id).unwrap_err().code, "file_missing");
        assert!(registry.prune());
        assert!(
            registry.executables.contains_key(&exe_id)
                && !registry.executables.contains_key(&other_id)
        );
        assert!(!registry.prune());

        registry.forget(&folder_id).unwrap();
        assert!(registry.folders.is_empty() && registry.executables.is_empty());
        assert_eq!(registry.forget(&folder_id).unwrap_err().code, "unknown_id");
    }

    /// A detected game registers its own folder (not the picked one) and its
    /// program, which then launches from that folder; a second pick finds the
    /// same ids.
    #[test]
    fn a_detected_game_registers_its_inner_folder_and_program() {
        let dir = scratch();
        let inner = dir.join("InfiniteFusion2");
        fs::create_dir_all(&inner).unwrap();
        program(&inner, GAME);
        let detected = Detected { game_folder: inner.clone(), exe_name: GAME.to_owned() };
        let mut registry = Registry::default();

        let (checked, changed) = register_game(&mut registry, &detected).unwrap();
        assert!(changed);
        assert_eq!(checked.file_name, GAME);
        assert_eq!(checked.folder_path, inner.display().to_string());
        assert_eq!(registry.folders.len(), 1);
        assert_eq!(registry.folders[&checked.folder_id].canonical, canonical(&inner).unwrap());
        let (_, cwd) = registry.verify_executable(&checked.executable_id).unwrap();
        assert_eq!(cwd, inner);

        let (again, changed) = register_game(&mut registry, &detected).unwrap();
        assert!(!changed);
        assert_eq!(
            (again.executable_id, again.folder_id),
            (checked.executable_id, checked.folder_id)
        );

        // A program that vanished between detection and registration leaves
        // no stray folder behind.
        let other = dir.join("Other");
        fs::create_dir_all(&other).unwrap();
        let gone = Detected { game_folder: other, exe_name: GAME.to_owned() };
        assert_eq!(register_game(&mut registry, &gone).unwrap_err().code, "not_found");
        assert_eq!(registry.folders.len(), 1);
    }

    #[test]
    fn the_registry_survives_a_save_and_load() {
        let dir = scratch();
        program(&dir, GAME);
        let file = dir.parent().unwrap().join("data").join("registry.json");
        let bridge = Bridge::load(Some(file.clone()));
        let exe_id = {
            let mut registry = bridge.registry.lock().unwrap();
            let (folder_id, _) = registry.add_folder(dir.clone()).unwrap();
            let (exe_id, _) = registry.add_executable(&folder_id, GAME).unwrap();
            bridge.save(&registry);
            exe_id
        };
        let reloaded = Bridge::load(Some(file.clone()));
        assert!(reloaded.registry.lock().unwrap().verify_executable(&exe_id).is_ok());

        fs::remove_file(dir.join(GAME)).unwrap();
        let pruned = Bridge::load(Some(file.clone()));
        assert!(pruned.registry.lock().unwrap().executables.is_empty());
        let on_disk: Registry = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert!(on_disk.executables.is_empty() && on_disk.folders.len() == 1);
    }
}
