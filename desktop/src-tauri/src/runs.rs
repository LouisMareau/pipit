//! Programs the launch bridge started: spawning, the exit watch and `stop`.
//!
//! Each run keeps its `Child` behind a mutex. A waiter thread polls
//! `try_wait` instead of blocking in `wait`, so `stop` can take the same child
//! and kill it; while the child is held its process handle stays open, so the
//! pid cannot be reused by another program before `stop` acts on it.

use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use crate::bridge::{new_id, BridgeError, BridgeResult};

/// How often a waiter looks at its program. Exit reports lag by at most this.
const POLL: Duration = Duration::from_millis(100);

/// A run that is still alive, as `launch` returns it and `list_runs` lists it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    pub run_id: String,
    pub executable_id: String,
    pub pid: u32,
}

/// How a run ended. `code` is the exit code (a Windows code above 0x7FFFFFFF
/// arrives negative); `signal` is set instead when a Unix signal killed it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exited {
    pub run_id: String,
    pub executable_id: String,
    pub code: Option<i32>,
    pub signal: Option<i32>,
    /// The exit followed a `stop` call.
    pub stopped: bool,
    /// Save slots set aside for the run that came back beside a slot of the
    /// same name the game wrote meanwhile (`saves.rs`).
    pub save_clashes: Vec<crate::saves::Clash>,
}

struct Run {
    started: Started,
    child: Mutex<Child>,
    stopped: AtomicBool,
}

/// The live runs, keyed by run id.
#[derive(Default)]
pub struct Runs {
    live: Arc<Mutex<HashMap<String, Arc<Run>>>>,
}

impl Runs {
    /// Starts `exe` in `cwd` with `args` as separate argv entries, never
    /// through a shell, and with no console streams (a launcher, not a
    /// terminal). `on_start` runs before the exit watch begins, so a start is
    /// always reported before its exit; `on_exit` runs exactly once.
    pub fn start(
        &self,
        executable_id: &str,
        exe: &Path,
        cwd: &Path,
        args: &[String],
        on_start: impl FnOnce(&Started),
        on_exit: impl FnOnce(Exited) + Send + 'static,
    ) -> BridgeResult<Started> {
        // Held across the spawn so two quick launches of one entry cannot both pass.
        let mut live = self.live.lock().unwrap();
        if let Some(run) = live.values().find(|r| r.started.executable_id == executable_id) {
            let mut err = BridgeError::new("already_running", "this program is already running");
            err.run_id = Some(run.started.run_id.clone());
            return Err(err);
        }
        let child = Command::new(exe)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| BridgeError::new("spawn_failed", e.to_string()))?;
        let started = Started {
            run_id: new_id("r_"),
            executable_id: executable_id.to_owned(),
            pid: child.id(),
        };
        let run = Arc::new(Run {
            started: started.clone(),
            child: Mutex::new(child),
            stopped: AtomicBool::new(false),
        });
        live.insert(started.run_id.clone(), run.clone());
        drop(live);

        on_start(&started);
        let table = self.live.clone();
        thread::spawn(move || {
            let status = watch(&run);
            table.lock().unwrap().remove(&run.started.run_id);
            let (code, signal) = split_status(status);
            on_exit(Exited {
                run_id: run.started.run_id.clone(),
                executable_id: run.started.executable_id.clone(),
                code,
                signal,
                stopped: run.stopped.load(Ordering::SeqCst),
                save_clashes: Vec::new(),
            });
        });
        Ok(started)
    }

    /// The runs still alive.
    pub fn list(&self) -> Vec<Started> {
        self.live.lock().unwrap().values().map(|r| r.started.clone()).collect()
    }

    /// Marks a live run as stopped by the user before it is asked to close
    /// itself, so its exit reports `stopped`. Returns whether it is live.
    pub fn mark_stopped(&self, run_id: &str) -> bool {
        match self.live.lock().unwrap().get(run_id) {
            Some(run) => {
                run.stopped.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    /// Whether a run is still alive.
    pub fn is_live(&self, run_id: &str) -> bool {
        self.live.lock().unwrap().contains_key(run_id)
    }

    /// Ends a run and, on Windows, the programs it started. Blocks until the
    /// kill is done (taskkill can take a moment); the exit itself is reported
    /// by the waiter as usual.
    pub fn stop(&self, run_id: &str) -> BridgeResult<()> {
        let unknown = || BridgeError::new("unknown_run", "no live run with this id");
        let run = self.live.lock().unwrap().get(run_id).cloned().ok_or_else(unknown)?;
        let mut child = run.child.lock().unwrap();
        if !matches!(child.try_wait(), Ok(None)) {
            return Err(unknown());
        }
        run.stopped.store(true, Ordering::SeqCst);
        kill_tree(&mut child).map_err(|e| {
            run.stopped.store(false, Ordering::SeqCst);
            BridgeError::new("stop_failed", e.to_string())
        })
    }
}

/// Polls until the program ends. `None` if its status could not be read.
fn watch(run: &Run) -> Option<ExitStatus> {
    loop {
        match run.child.lock().unwrap().try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {}
            Err(e) => {
                eprintln!("launch bridge: lost track of run {}: {e}", run.started.run_id);
                return None;
            }
        }
        thread::sleep(POLL);
    }
}

#[cfg(unix)]
fn split_status(status: Option<ExitStatus>) -> (Option<i32>, Option<i32>) {
    use std::os::unix::process::ExitStatusExt;
    match status {
        Some(s) => (s.code(), s.signal()),
        None => (None, None),
    }
}

#[cfg(not(unix))]
fn split_status(status: Option<ExitStatus>) -> (Option<i32>, Option<i32>) {
    (status.and_then(|s| s.code()), None)
}

/// Windows: `taskkill /T` takes the whole process tree (a game started by a
/// launcher stub goes too); the program is a fixed system path and the only
/// argument the pid. Falls back to killing the process alone.
#[cfg(windows)]
pub(crate) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let taskkill = Path::new(&root).join("System32").join("taskkill.exe");
    let tree = Command::new(taskkill)
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    match tree {
        Ok(status) if status.success() => Ok(()),
        _ => child.kill(),
    }
}

#[cfg(not(windows))]
pub(crate) fn kill_tree(child: &mut Child) -> std::io::Result<()> {
    child.kill()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use std::{sync::mpsc, time::Instant};

    #[cfg(windows)]
    fn system32(name: &str) -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap();
        Path::new(&root).join("System32").join(name)
    }

    fn scratch() -> std::path::PathBuf {
        let base = std::env::current_exe().unwrap().parent().unwrap().join("bridge-tests");
        let dir = base.join(new_id("t_")).join("Jeux é 日本");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(windows)]
    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    /// A copy of `cmd.exe` in a folder with spaces and non-ASCII exits with 3
    /// only if its working directory is that folder, and the exit is reported
    /// after the start.
    #[cfg(windows)]
    #[test]
    fn a_program_runs_in_its_folder_and_its_exit_code_comes_back() {
        let dir = scratch();
        let exe = dir.join("Mon Jeu é.exe");
        std::fs::copy(system32("cmd.exe"), &exe).unwrap();
        // A plain marker name: cmd.exe does not read the `\"` quoting that
        // Rust (rightly, for every other program) puts around arguments.
        std::fs::write(dir.join("marker.txt"), b"").unwrap();
        let runs = Runs::default();
        let (tx, rx) = mpsc::channel();
        let started_tx = tx.clone();
        let args = strings(&["/d", "/c", "if exist marker.txt (exit 3) else (exit 9)"]);
        let started = runs
            .start(
                "x_game",
                &exe,
                &dir,
                &args,
                move |s| started_tx.send(format!("started {}", s.run_id)).unwrap(),
                move |e| {
                    tx.send(format!("exited {} {:?} {}", e.run_id, e.code, e.stopped)).unwrap()
                },
            )
            .unwrap();
        assert!(started.pid != 0);
        let timeout = Duration::from_secs(20);
        assert_eq!(rx.recv_timeout(timeout).unwrap(), format!("started {}", started.run_id));
        assert_eq!(
            rx.recv_timeout(timeout).unwrap(),
            format!("exited {} Some(3) false", started.run_id)
        );
        assert!(runs.list().is_empty());
        assert_eq!(runs.stop(&started.run_id).unwrap_err().code, "unknown_run");
    }

    /// A long-running program blocks a second launch of the same entry, is
    /// listed while alive, and `stop` ends it with `stopped` set.
    #[cfg(windows)]
    #[test]
    fn stop_ends_a_run_and_a_second_launch_waits_for_it() {
        let dir = scratch();
        let runs = Runs::default();
        let (tx, rx) = mpsc::channel();
        let args = strings(&["-n", "60", "127.0.0.1"]);
        let first = runs
            .start(
                "x_ping",
                &system32("PING.EXE"),
                &dir,
                &args,
                |_| {},
                move |e| tx.send(e).unwrap(),
            )
            .unwrap();
        assert_eq!(runs.list().len(), 1);
        let again = runs.start("x_ping", &system32("PING.EXE"), &dir, &args, |_| {}, |_| {});
        let err = again.unwrap_err();
        assert_eq!(
            (err.code, err.run_id.as_deref()),
            ("already_running", Some(first.run_id.as_str()))
        );

        let asked = Instant::now();
        runs.stop(&first.run_id).unwrap();
        let exited = rx.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(
            asked.elapsed() < Duration::from_secs(55),
            "ping ran to its end instead of being stopped"
        );
        assert_eq!(exited.run_id, first.run_id);
        assert!(exited.stopped);
        assert!(runs.list().is_empty());
        assert_eq!(runs.stop("r_nope").unwrap_err().code, "unknown_run");
    }

    #[test]
    fn a_missing_program_fails_to_spawn() {
        let dir = scratch();
        let runs = Runs::default();
        let err =
            runs.start("x_gone", &dir.join("gone.exe"), &dir, &[], |_| {}, |_| {}).unwrap_err();
        assert_eq!(err.code, "spawn_failed");
        assert!(runs.list().is_empty());
    }
}
