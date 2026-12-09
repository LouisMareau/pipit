//! "Rebuild and play": Pipit rebuilds its own desktop app from the source
//! folder it was compiled from (`npm run tauri build -- --no-bundle` in
//! `desktop/`), so a game started afterwards runs the latest changes.
//!
//! The page can only ask for the build to start or stop: the folder is fixed
//! at compile time and the command is the shell's own. Only a release build
//! whose source folder is still on disk offers it, so an installed copy
//! elsewhere (or the `tauri dev` window, which runs on the dev server) never
//! does.
//!
//! Windows will not overwrite the exe of a running program, and the build
//! only finds out at its very end, after about 80 s. It does allow renaming
//! it, so the running exe is set aside as `<name>.old.exe` before the build
//! starts, put back if the build fails or is cancelled, and deleted at the
//! next start once the old instance has gone. Measurements:
//! `Knowledge/Rebuild Pipit before playing Infinite Fusion 2.md` in the vault.

use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::bridge::{Bridge, BridgeError, BridgeResult};

/// Sent for each line of the build's output, then once when it ends.
const BUILD_EVENT: &str = "desktop://build";
/// How often the waiter looks at the build.
const POLL: Duration = Duration::from_millis(100);
/// The start-up sweep keeps trying to delete the old exe for a while: the
/// old instance is still closing when the new one starts.
const SWEEP_TRIES: u32 = 40;
const SWEEP_EVERY: Duration = Duration::from_millis(500);

/// One line of output, or the end of the build (`done` is always true).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum BuildEvent {
    Line { line: String },
    Done { done: bool, ok: bool, code: Option<i32> },
}

/// `desktop/`, from where this binary was compiled (`desktop/src-tauri`).
fn source_dir() -> Option<&'static Path> {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent()
}

/// Whether `desktop_dir` still holds the desktop app's sources.
fn available_in(desktop_dir: &Path) -> bool {
    desktop_dir.join("package.json").is_file() && desktop_dir.join("src-tauri").is_dir()
}

/// The folder a rebuild runs in, when this copy can rebuild itself.
fn build_dir() -> Option<&'static Path> {
    source_dir().filter(|dir| !cfg!(debug_assertions) && available_in(dir))
}

/// Where the build writes the app: the repository's `.cargo/config.toml`
/// puts every Rust build under `<repo>/build/target`.
fn output_exe(desktop_dir: &Path, exe: &Path) -> Option<PathBuf> {
    let name = exe.file_name()?;
    Some(desktop_dir.parent()?.join("build").join("target").join("release").join(name))
}

/// How many names an exe can be set aside under: `.old`, then `.old-1` to
/// `.old-9` while an earlier one still runs from the first.
const ASIDE_NAMES: usize = 10;

/// `pipit-desktop.exe` → `pipit-desktop.old.exe` (`n` = 0) or
/// `pipit-desktop.old-<n>.exe`, beside it.
fn old_path_n(exe: &Path, n: usize) -> PathBuf {
    let stem = exe.file_stem().unwrap_or_default().to_string_lossy();
    let old = if n == 0 { format!("{stem}.old") } else { format!("{stem}.old-{n}") };
    let name = match exe.extension() {
        Some(ext) => format!("{old}.{}", ext.to_string_lossy()),
        None => old,
    };
    exe.with_file_name(name)
}

/// The first name an exe is set aside under.
fn old_path(exe: &Path) -> PathBuf {
    old_path_n(exe, 0)
}

/// The running exe, renamed out of the build's way.
#[derive(Debug)]
struct Aside {
    exe: PathBuf,
    old: PathBuf,
}

/// Renames `exe` (the running one) to an `.old` name when the build would
/// write over it, i.e. when it is `output`. A leftover from an earlier
/// rebuild is removed first. One whose instance is still closing (right
/// after a restart) cannot be, so the next free name is taken instead; only
/// when every name is held is the build refused, rather than left to fail
/// at its end.
fn set_aside(exe: &Path, output: &Path) -> io::Result<Option<Aside>> {
    let same = match (dunce::canonicalize(exe), dunce::canonicalize(output)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same {
        return Ok(None);
    }
    for n in 0..ASIDE_NAMES {
        let old = old_path_n(exe, n);
        if old.exists() && fs::remove_file(&old).is_err() {
            continue;
        }
        fs::rename(exe, &old)?;
        return Ok(Some(Aside { exe: exe.to_owned(), old }));
    }
    Err(io::Error::other("every set-aside name is held by a Pipit still running"))
}

/// Puts the running exe's name back after a failed or cancelled build. What
/// the build may have left at the name (a half-linked exe) goes first.
fn restore(aside: &Aside) -> io::Result<()> {
    if aside.exe.exists() {
        fs::remove_file(&aside.exe)?;
    }
    fs::rename(&aside.old, &aside.exe)
}

/// Deletes the exes earlier rebuilds set aside, retrying while the old
/// instance finishes closing. Runs on its own thread at start-up.
fn sweep(exe: &Path, tries: u32, every: Duration) -> bool {
    for _ in 0..tries {
        let mut left = false;
        for old in (0..ASIDE_NAMES).map(|n| old_path_n(exe, n)) {
            left |= old.exists() && fs::remove_file(&old).is_err();
        }
        if !left {
            return true;
        }
        thread::sleep(every);
    }
    false
}

/// Drops terminal colour and cursor sequences (`ESC [ … letter`), in case a
/// tool ignores the no-colour settings the build is started with.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

/// The exe path tauri prints at the end of a build: `Built application at: <path>`.
fn built_path(line: &str) -> Option<PathBuf> {
    let (_, path) = line.split_once("Built application at:")?;
    let path = path.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The fixed build command, run in `desktop_dir`. npm is a `.cmd` shim on
/// Windows, so it goes through `cmd /C`, without a console window (the
/// release app has none of its own).
fn build_command(desktop_dir: &Path) -> Command {
    const ARGS: [&str; 6] = ["npm", "run", "tauri", "build", "--", "--no-bundle"];
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = Command::new("cmd");
        command.arg("/C").args(ARGS).creation_flags(CREATE_NO_WINDOW);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new(ARGS[0]);
        command.args(&ARGS[1..]);
        command
    };
    command
        .current_dir(desktop_dir)
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .env("CARGO_TERM_COLOR", "never");
    command
}

type OnEvent = Arc<dyn Fn(BuildEvent) + Send + Sync>;

/// The build under way, if any, and where the last good one put the app.
#[derive(Default)]
pub struct SelfBuild(Arc<Shared>);

#[derive(Default)]
struct Shared {
    running: Mutex<Option<Arc<Running>>>,
    built: Mutex<Option<PathBuf>>,
}

struct Running {
    child: Mutex<Child>,
    cancelled: AtomicBool,
}

impl SelfBuild {
    /// The exe the last successful build wrote, for the restart. It stays
    /// marked through a refused restart or a refused or failed rebuild
    /// (which puts it back where it was), so the restart can be retried.
    pub fn built_exe(&self) -> Option<PathBuf> {
        self.0.built.lock().unwrap().clone()
    }

    /// Whether a build is under way.
    fn building(&self) -> bool {
        self.0.running.lock().unwrap().is_some()
    }

    /// Runs `command` (the build, or a stand-in in tests) after `aside` has
    /// set the running exe out of its way: every output line goes to
    /// `on_event`, then the end. A failed or cancelled run gets the exe's
    /// name back before its end is reported. `expected` is where the app
    /// lands when the output does not say. Refused with `busy` while a
    /// build runs.
    fn start(
        &self,
        mut command: Command,
        aside: impl FnOnce() -> io::Result<Option<Aside>>,
        expected: Option<PathBuf>,
        on_event: OnEvent,
    ) -> BridgeResult<()> {
        // Held until the build is registered, so two quick starts cannot both pass.
        let mut running = self.0.running.lock().unwrap();
        if running.is_some() {
            return Err(BridgeError::new("busy", "a build is already running"));
        }
        let aside = aside().map_err(|e| {
            BridgeError::new("aside_failed", format!("could not set the running app aside: {e}"))
        })?;
        let spawned =
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                if let Some(aside) = &aside {
                    put_back(aside, &*on_event);
                }
                return Err(BridgeError::new("spawn_failed", e.to_string()));
            }
        };
        // cargo and tauri write to stderr, npm and vite to stdout.
        let built = Arc::new(Mutex::new(None));
        let pipes: [Option<Box<dyn Read + Send>>; 2] = [
            child.stdout.take().map(|p| Box::new(p) as _),
            child.stderr.take().map(|p| Box::new(p) as _),
        ];
        let readers: Vec<_> = pipes
            .into_iter()
            .flatten()
            .map(|pipe| {
                let (on_event, built) = (on_event.clone(), built.clone());
                thread::spawn(move || read_lines(pipe, &*on_event, &built))
            })
            .collect();
        let run = Arc::new(Running { child: Mutex::new(child), cancelled: AtomicBool::new(false) });
        *running = Some(run.clone());
        drop(running);

        let shared = self.0.clone();
        thread::spawn(move || {
            let status = wait(&run);
            for reader in readers {
                let _ = reader.join();
            }
            let code = status.and_then(|s| s.code());
            let mut ok =
                !run.cancelled.load(Ordering::SeqCst) && status.is_some_and(|s| s.success());
            let exe = built.lock().unwrap().clone().or(expected);
            if ok && !exe.as_deref().is_some_and(Path::is_file) {
                on_event(BuildEvent::Line { line: "Pipit: the build left no app behind".into() });
                ok = false;
            }
            if ok {
                *shared.built.lock().unwrap() = exe;
            } else if let Some(aside) = &aside {
                // An earlier good build that was set aside comes back with
                // its name; if it cannot, it is no longer one to restart into.
                if !put_back(aside, &*on_event) {
                    *shared.built.lock().unwrap() = None;
                }
            }
            *shared.running.lock().unwrap() = None;
            on_event(BuildEvent::Done { done: true, ok, code });
        });
        Ok(())
    }

    /// Stops the build under way and the programs it started. Returns
    /// whether one was running; its end follows as usual, not ok.
    fn cancel(&self) -> BridgeResult<bool> {
        let Some(run) = self.0.running.lock().unwrap().clone() else {
            return Ok(false);
        };
        let mut child = run.child.lock().unwrap();
        if !matches!(child.try_wait(), Ok(None)) {
            return Ok(false);
        }
        run.cancelled.store(true, Ordering::SeqCst);
        crate::runs::kill_tree(&mut child)
            .map_err(|e| BridgeError::new("stop_failed", e.to_string()))?;
        Ok(true)
    }
}

/// Sends each line of `pipe` (lossy UTF-8, colours stripped), noting where
/// the build says it put the app.
fn read_lines(
    pipe: Box<dyn Read + Send>,
    on_event: &dyn Fn(BuildEvent),
    built: &Mutex<Option<PathBuf>>,
) {
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::new();
    while matches!(reader.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
        let line = strip_ansi(String::from_utf8_lossy(&buf).trim_end());
        buf.clear();
        if let Some(path) = built_path(&line) {
            *built.lock().unwrap() = Some(path);
        }
        on_event(BuildEvent::Line { line });
    }
}

/// Polls until the build ends, leaving the child free for `cancel` between
/// looks. `None` if its status could not be read.
fn wait(run: &Running) -> Option<ExitStatus> {
    loop {
        match run.child.lock().unwrap().try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {}
            Err(_) => return None,
        }
        thread::sleep(POLL);
    }
}

/// `restore`, with a failure told in the build's own output. Returns
/// whether the exe is back.
fn put_back(aside: &Aside, on_event: &dyn Fn(BuildEvent)) -> bool {
    let restored = restore(aside);
    if let Err(e) = &restored {
        let line = format!(
            "Pipit: could not put {} back from {}: {e}",
            aside.exe.display(),
            aside.old.display()
        );
        eprintln!("self build: {line}");
        on_event(BuildEvent::Line { line });
    }
    restored.is_ok()
}

/// The argument a rebuilt Pipit is started with: the program to play once
/// its page is up.
const THEN_PLAY: &str = "--then-play";

/// Reads `--then-play <id>` (or `--then-play=<id>`) from a command line.
/// Only something shaped like the bridge's ids (`new_id`) is kept; the
/// registry still checks it when the page launches it.
fn then_play(args: impl IntoIterator<Item = String>) -> Option<String> {
    let mut args = args.into_iter();
    let id = loop {
        let arg = args.next()?;
        if arg == THEN_PLAY {
            break args.next()?;
        }
        if let Some(id) = arg.strip_prefix(THEN_PLAY).and_then(|rest| rest.strip_prefix('=')) {
            break id.to_owned();
        }
    };
    let shaped = !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    shaped.then_some(id)
}

/// The program this instance was restarted to play, handed to the page once.
#[derive(Default)]
pub struct StartupIntent(Mutex<Option<String>>);

impl StartupIntent {
    fn take(&self) -> Option<String> {
        self.0.lock().unwrap().take()
    }
}

/// The freshly built app, started to play `executable_id`, in its own folder.
fn relaunch_command(exe: &Path, executable_id: &str) -> Command {
    let mut command = Command::new(exe);
    command
        .args([THEN_PLAY, executable_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    command
}

/// The exe to restart into: the last build's, if it succeeded and is there.
fn restart_target(built: Option<PathBuf>) -> BridgeResult<PathBuf> {
    built
        .filter(|exe| exe.is_file())
        .ok_or_else(|| BridgeError::new("not_built", "no successful rebuild to restart into"))
}

/// What a restart needs before anything is stopped: no build under way
/// (`busy`), a good build on disk (`not_built`), and no program running in
/// its own window (`game_running`): such a game may be holding saves aside
/// that only this instance knows to put back when it ends, so the user
/// closes it and asks again. A refusal takes nothing away: the build stays
/// marked and the same call works once the reason is gone.
fn check_restart(
    build: &SelfBuild,
    live: &[crate::runs::Started],
    hosted: &[String],
) -> BridgeResult<PathBuf> {
    if build.building() {
        return Err(BridgeError::new("busy", "a build is running"));
    }
    let exe = restart_target(build.built_exe())?;
    if let Some(run) = live.iter().find(|r| !hosted.contains(&r.run_id)) {
        let mut err = BridgeError::new(
            "game_running",
            "A game is running in its own window: close it, then restart Pipit.",
        );
        err.run_id = Some(run.run_id.clone());
        return Err(err);
    }
    Ok(exe)
}

/// Stops the hosted games (their saves go back as on any stop), starts the
/// new build to play `executable_id`, and closes this instance. Blocks.
fn restart(app: &AppHandle, executable_id: &str) -> BridgeResult<bool> {
    let build = app.state::<SelfBuild>();
    let bridge = app.state::<Bridge>();
    let hosted = bridge.hosts.run_ids();
    let exe = check_restart(&build, &bridge.runs.list(), &hosted)?;
    // Refused here already so a bad id does not cost the running game; the
    // new instance's launch checks it again.
    bridge.registry.lock().unwrap().verify_executable(executable_id)?;
    for run_id in hosted {
        match bridge.stop_run(&run_id) {
            Err(e) if e.code != "unknown_run" => return Err(e),
            _ => {}
        }
    }
    relaunch_command(&exe, executable_id)
        .spawn()
        .map_err(|e| BridgeError::new("spawn_failed", e.to_string()))?;
    app.exit(0);
    Ok(true)
}

/// Registers the state and, in a copy that can rebuild itself, clears away
/// the exe the last rebuild set aside. Called from the builder's `setup`.
pub fn setup(app: &AppHandle) {
    app.manage(SelfBuild::default());
    app.manage(StartupIntent(Mutex::new(then_play(std::env::args().skip(1)))));
    if build_dir().is_some() {
        if let Ok(exe) = std::env::current_exe() {
            thread::spawn(move || {
                if !sweep(&exe, SWEEP_TRIES, SWEEP_EVERY) {
                    eprintln!("self build: could not delete {}", old_path(&exe).display());
                }
            });
        }
    }
}

/// Whether this copy of Pipit can rebuild itself: a release build whose
/// source folder is still there.
#[tauri::command]
pub async fn desktop_build_available() -> bool {
    build_dir().is_some()
}

/// Starts the rebuild; its output and end arrive as `desktop://build`.
/// Takes nothing from the page. Refused with `busy` while one runs,
/// `not_available` without a source folder, `aside_failed` when the running
/// exe cannot be renamed (every `.old` name is held by an instance still
/// running). A refusal leaves the last good build marked for the restart.
#[tauri::command]
pub async fn desktop_build_start(
    app: AppHandle,
    build: State<'_, SelfBuild>,
) -> BridgeResult<bool> {
    let dir = build_dir().ok_or_else(|| {
        BridgeError::new("not_available", "this copy of Pipit cannot rebuild itself")
    })?;
    let exe =
        std::env::current_exe().map_err(|e| BridgeError::new("not_available", e.to_string()))?;
    let output = output_exe(dir, &exe);
    let emit_app = app.clone();
    let on_event: OnEvent = Arc::new(move |event: BuildEvent| {
        if let Err(e) = emit_app.emit_to("main", BUILD_EVENT, event) {
            eprintln!("self build: could not send {BUILD_EVENT}: {e}");
        }
    });
    let aside_output = output.clone();
    let aside = move || match &aside_output {
        Some(output) => set_aside(&exe, output),
        None => Ok(None),
    };
    build.start(build_command(dir), aside, output, on_event)?;
    Ok(true)
}

/// Stops the rebuild under way. `true` when one was running: its end
/// follows, not ok, with the exe's name put back.
#[tauri::command]
pub async fn desktop_build_cancel(app: AppHandle) -> BridgeResult<bool> {
    // taskkill takes a moment: keep it off the async workers.
    tauri::async_runtime::spawn_blocking(move || app.state::<SelfBuild>().cancel())
        .await
        .map_err(|e| BridgeError::new("stop_failed", e.to_string()))?
}

/// Restarts into the build that just succeeded, to play `executable_id`
/// there (`startup_intent`). Refused with `busy` during a build, `not_built`
/// without a good one, `game_running` while a program runs in its own
/// window, or the registry's refusal for an unknown id; each can be retried
/// with the same build once the reason is gone. Hosted games are stopped
/// first.
#[tauri::command]
pub async fn desktop_build_restart(app: AppHandle, executable_id: String) -> BridgeResult<bool> {
    // Stopping a hosted game waits on the main window's thread: not from there.
    tauri::async_runtime::spawn_blocking(move || restart(&app, &executable_id))
        .await
        .map_err(|e| BridgeError::new("spawn_failed", e.to_string()))?
}

/// The program this instance was restarted to play: its id the first time,
/// then null (and null on a plain start).
#[tauri::command]
pub async fn startup_intent(intent: State<'_, StartupIntent>) -> BridgeResult<Option<String>> {
    Ok(intent.take())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pipit-self-build-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A command that prints a line on each pipe and exits with `code`.
    fn stand_in(code: i32) -> Command {
        #[cfg(windows)]
        {
            let mut c = Command::new("cmd");
            c.args(["/C", &format!("echo out& echo err 1>&2& exit {code}")]);
            c
        }
        #[cfg(not(windows))]
        {
            let mut c = Command::new("sh");
            c.args(["-c", &format!("echo out; echo err 1>&2; exit {code}")]);
            c
        }
    }

    /// Runs `start` and collects its events until the end.
    fn run(
        build: &SelfBuild,
        command: Command,
        aside: impl FnOnce() -> io::Result<Option<Aside>>,
        expected: Option<PathBuf>,
    ) -> Vec<BuildEvent> {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        build
            .start(command, aside, expected, Arc::new(move |e| tx.lock().unwrap().send(e).unwrap()))
            .unwrap();
        let mut events = Vec::new();
        loop {
            let event = rx.recv_timeout(Duration::from_secs(20)).unwrap();
            let done = matches!(event, BuildEvent::Done { .. });
            events.push(event);
            if done {
                return events;
            }
        }
    }

    #[test]
    fn available_only_with_the_desktop_sources() {
        let dir = temp_dir("available");
        assert!(!available_in(&dir));
        fs::write(dir.join("package.json"), "{}").unwrap();
        assert!(!available_in(&dir));
        fs::create_dir(dir.join("src-tauri")).unwrap();
        assert!(available_in(&dir));
        assert!(!available_in(&dir.join("gone")));
        // This crate's own folder is such a source folder.
        assert!(available_in(source_dir().unwrap()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_and_old_names() {
        let out =
            output_exe(Path::new("/repo/desktop"), Path::new("/x/pipit-desktop.exe")).unwrap();
        assert_eq!(out, Path::new("/repo/build/target/release/pipit-desktop.exe"));
        assert_eq!(
            old_path(Path::new("/a/pipit-desktop.exe")),
            Path::new("/a/pipit-desktop.old.exe")
        );
        assert_eq!(old_path(Path::new("/a/pipit-desktop")), Path::new("/a/pipit-desktop.old"));
    }

    #[test]
    fn colours_are_stripped_and_the_built_path_read() {
        assert_eq!(
            strip_ansi("\u{1b}[32m✓\u{1b}[39m built \u{1b}[1min\u{1b}[22m 5s"),
            "✓ built in 5s"
        );
        assert_eq!(strip_ansi("plain"), "plain");
        assert_eq!(
            built_path(
                "       Built application at: D:\\p\\build\\target\\release\\pipit-desktop.exe"
            ),
            Some(PathBuf::from("D:\\p\\build\\target\\release\\pipit-desktop.exe"))
        );
        assert_eq!(built_path("Compiling pipit-desktop"), None);
    }

    #[test]
    fn set_aside_only_the_build_output_and_restore_it() {
        let dir = temp_dir("aside");
        let exe = dir.join("app.exe");
        fs::write(&exe, "running").unwrap();
        // Run from elsewhere: the build does not touch it.
        assert!(set_aside(&exe, &dir.join("other.exe")).unwrap().is_none());
        assert!(exe.exists());
        // A leftover from an earlier rebuild goes first.
        fs::write(dir.join("app.old.exe"), "stale").unwrap();
        let aside = set_aside(&exe, &exe).unwrap().unwrap();
        assert!(!exe.exists());
        assert_eq!(fs::read_to_string(&aside.old).unwrap(), "running");
        // A half-written new exe is dropped and the old one comes back.
        fs::write(&exe, "partial").unwrap();
        restore(&aside).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "running");
        assert!(!aside.old.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sweep_deletes_the_leftover() {
        let dir = temp_dir("sweep");
        let exe = dir.join("app.exe");
        assert!(sweep(&exe, 1, Duration::ZERO));
        fs::write(old_path(&exe), "old").unwrap();
        assert!(sweep(&exe, 1, Duration::ZERO));
        assert!(!old_path(&exe).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_build_streams_both_pipes_and_puts_the_exe_back() {
        let dir = temp_dir("failed");
        let exe = dir.join("app.exe");
        fs::write(&exe, "running").unwrap();
        let build = SelfBuild::default();
        let aside_exe = exe.clone();
        let events =
            run(&build, stand_in(3), move || set_aside(&aside_exe, &aside_exe), Some(exe.clone()));
        let lines: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                BuildEvent::Line { line } => Some(line.as_str()),
                _ => None,
            })
            .collect();
        assert!(lines.contains(&"out") && lines.contains(&"err"), "{lines:?}");
        assert_eq!(events.last(), Some(&BuildEvent::Done { done: true, ok: false, code: Some(3) }));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "running");
        assert!(!old_path(&exe).exists());
        assert_eq!(build.built_exe(), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_good_build_keeps_the_new_exe_and_notes_it() {
        let dir = temp_dir("good");
        let exe = dir.join("app.exe");
        fs::write(&exe, "running").unwrap();
        let build = SelfBuild::default();
        let aside_exe = exe.clone();
        let new_exe = exe.clone();
        // The stand-in "links" a new exe as the build would.
        let aside = move || {
            let aside = set_aside(&aside_exe, &aside_exe);
            fs::write(&new_exe, "new").unwrap();
            aside
        };
        let events = run(&build, stand_in(0), aside, Some(exe.clone()));
        assert_eq!(events.last(), Some(&BuildEvent::Done { done: true, ok: true, code: Some(0) }));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(old_path(&exe)).unwrap(), "running");
        assert_eq!(build.built_exe(), Some(exe.clone()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_start_is_refused_while_one_runs_and_cancel_ends_it() {
        let build = SelfBuild::default();
        #[cfg(windows)]
        let slow = {
            let mut c = Command::new("cmd");
            c.args(["/C", "ping -n 30 127.0.0.1 >NUL"]);
            c
        };
        #[cfg(not(windows))]
        let slow = {
            let mut c = Command::new("sleep");
            c.arg("30");
            c
        };
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        build
            .start(slow, || Ok(None), None, Arc::new(move |e| tx.lock().unwrap().send(e).unwrap()))
            .unwrap();
        let again = build.start(stand_in(0), || Ok(None), None, Arc::new(|_| {}));
        assert_eq!(again.unwrap_err().code, "busy");
        assert!(build.cancel().unwrap());
        let end = loop {
            match rx.recv_timeout(Duration::from_secs(20)).unwrap() {
                BuildEvent::Done { ok, .. } => break ok,
                BuildEvent::Line { .. } => {}
            }
        };
        assert!(!end);
        // The slot is free again once the end is reported.
        assert!(!build.cancel().unwrap());
        assert!(build.start(stand_in(0), || Ok(None), None, Arc::new(|_| {})).is_ok());
    }

    /// Holds `path` open the way a running exe is: no one may delete it.
    #[cfg(windows)]
    fn lock(path: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::write(path, "running").unwrap();
        fs::OpenOptions::new().read(true).share_mode(0x1).open(path).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_leftover_still_running_is_stepped_around_and_swept_later() {
        let dir = temp_dir("held");
        let exe = dir.join("app.exe");
        fs::write(&exe, "new build").unwrap();
        let held = lock(&old_path(&exe));
        let aside = set_aside(&exe, &exe).unwrap().unwrap();
        assert_eq!(aside.old, dir.join("app.old-1.exe"));
        assert!(!exe.exists());
        // While the old instance runs, the sweep clears what it can and says so.
        assert!(!sweep(&exe, 1, Duration::ZERO));
        assert!(!aside.old.exists());
        assert!(old_path(&exe).exists());
        drop(held);
        assert!(sweep(&exe, 1, Duration::ZERO));
        assert!(!old_path(&exe).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn every_aside_name_held_refuses_and_keeps_the_good_build() {
        let dir = temp_dir("allheld");
        let exe = dir.join("app.exe");
        fs::write(&exe, "good").unwrap();
        let held: Vec<_> = (0..ASIDE_NAMES).map(|n| lock(&old_path_n(&exe, n))).collect();
        assert!(set_aside(&exe, &exe).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "good");

        let build = SelfBuild::default();
        *build.0.built.lock().unwrap() = Some(exe.clone());
        let aside_exe = exe.clone();
        let refused = build.start(
            stand_in(0),
            move || set_aside(&aside_exe, &aside_exe),
            None,
            Arc::new(|_| {}),
        );
        assert_eq!(refused.unwrap_err().code, "aside_failed");
        assert_eq!(build.built_exe(), Some(exe.clone()));
        assert_eq!(check_restart(&build, &[], &[]).unwrap(), exe);
        drop(held);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_rebuild_puts_the_last_good_build_back_and_keeps_it_marked() {
        let dir = temp_dir("keepgood");
        let exe = dir.join("app.exe");
        fs::write(&exe, "good build").unwrap();
        let build = SelfBuild::default();
        *build.0.built.lock().unwrap() = Some(exe.clone());
        let aside_exe = exe.clone();
        let events = run(&build, stand_in(2), move || set_aside(&aside_exe, &aside_exe), None);
        assert_eq!(events.last(), Some(&BuildEvent::Done { done: true, ok: false, code: Some(2) }));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "good build");
        assert_eq!(build.built_exe(), Some(exe.clone()));
        assert_eq!(check_restart(&build, &[], &[]).unwrap(), exe);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restart_refused_for_a_game_in_its_own_window_works_once_it_is_closed() {
        let dir = temp_dir("retry");
        let exe = dir.join("app.exe");
        fs::write(&exe, "new").unwrap();
        let build = SelfBuild::default();
        assert_eq!(check_restart(&build, &[], &[]).unwrap_err().code, "not_built");
        *build.0.built.lock().unwrap() = Some(exe.clone());
        let run = |id: &str| crate::runs::Started {
            run_id: id.into(),
            executable_id: "x_1".into(),
            pid: 1,
        };
        let live = [run("r_hosted"), run("r_own")];
        let err = check_restart(&build, &live, &["r_hosted".into()]).unwrap_err();
        assert_eq!((err.code, err.run_id.as_deref()), ("game_running", Some("r_own")));
        // Nothing was taken away by the refusal: once the game is closed the
        // same build restarts, a hosted game alone being no obstacle.
        assert_eq!(build.built_exe(), Some(exe.clone()));
        assert_eq!(check_restart(&build, &live[..1], &["r_hosted".into()]).unwrap(), exe);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restart_waits_for_a_build_under_way() {
        let build = SelfBuild::default();
        let slow = {
            #[cfg(windows)]
            let mut c = Command::new("cmd");
            #[cfg(windows)]
            c.args(["/C", "ping -n 30 127.0.0.1 >NUL"]);
            #[cfg(not(windows))]
            let mut c = Command::new("sleep");
            #[cfg(not(windows))]
            c.arg("30");
            c
        };
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        build
            .start(slow, || Ok(None), None, Arc::new(move |e| tx.lock().unwrap().send(e).unwrap()))
            .unwrap();
        assert_eq!(check_restart(&build, &[], &[]).unwrap_err().code, "busy");
        assert!(build.cancel().unwrap());
        while !matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), BuildEvent::Done { .. })
        {
        }
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn then_play_is_read_in_both_forms_and_only_when_id_shaped() {
        assert_eq!(then_play(args(&["--then-play", "x_0a1b"])), Some("x_0a1b".into()));
        assert_eq!(then_play(args(&["--other", "--then-play=x_0a1b"])), Some("x_0a1b".into()));
        assert_eq!(then_play(args(&[])), None);
        assert_eq!(then_play(args(&["x_0a1b"])), None);
        assert_eq!(then_play(args(&["--then-play"])), None);
        assert_eq!(then_play(args(&["--then-play="])), None);
        assert_eq!(then_play(args(&["--then-play", "..\\evil.exe"])), None);
        assert_eq!(then_play(args(&["--then-play", "a b"])), None);
        assert_eq!(then_play(args(&["--then-play", &"a".repeat(65)])), None);
        assert_eq!(then_play(args(&["--then-playx", "x_1"])), None);
    }

    #[test]
    fn the_intent_is_handed_out_once() {
        let intent = StartupIntent(Mutex::new(Some("x_1".into())));
        assert_eq!(intent.take(), Some("x_1".into()));
        assert_eq!(intent.take(), None);
        assert_eq!(StartupIntent::default().take(), None);
    }

    #[test]
    fn restart_needs_a_built_app_and_passes_the_id_alone() {
        assert_eq!(restart_target(None).unwrap_err().code, "not_built");
        let dir = temp_dir("restart");
        let exe = dir.join("app.exe");
        // A build noted but its app gone since is not restartable either.
        assert_eq!(restart_target(Some(exe.clone())).unwrap_err().code, "not_built");
        fs::write(&exe, "new").unwrap();
        assert_eq!(restart_target(Some(exe.clone())).unwrap(), exe);

        let command = relaunch_command(&exe, "x_1");
        assert_eq!(command.get_program(), exe.as_os_str());
        let given: Vec<_> = command.get_args().collect();
        assert_eq!(given, ["--then-play", "x_1"]);
        assert_eq!(command.get_current_dir(), Some(dir.as_path()));
        let _ = fs::remove_dir_all(&dir);
    }
}
