//! Hosting a launched game inside Pipit's window (Windows only).
//!
//! The game's own top-level window is taken in as a borderless child of the
//! main window and kept over the rectangle where the page draws a game; the
//! game keeps drawing, playing sound and reading mouse and touch itself. A
//! WinEvent hook on the run's pid, installed right after the spawn, adopts the
//! window the moment it is created, so it is never shown on its own, and puts
//! it back whenever the game moves, restyles or reparents it (Alt+Enter).
//! Design: vault note "Pokémon Infinite Fusion 2 hosted in the game screen".
//!
//! The page only ever names a run id; the pid and the window come from the
//! shell's own tables. Everything that touches the game's window runs on the
//! hook's own thread and never waits on the game: a hung game cannot stall
//! Pipit's commands.

// Elsewhere only the refusing stubs are built; the rules stay tested.
#![cfg_attr(not(windows), allow(dead_code))]

use serde::{Deserialize, Serialize};

/// Where the page draws a game: the element's box in CSS pixels, relative to
/// the page's viewport, which fills the main window's client area.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// How the game sits in the main window. The page's webview is always drawn
/// over the game (WebView2 composes above sibling windows), so while a game
/// is hosted the webview is transparent and the page leaves its game box
/// clear: the game shows through, and anything the page draws over the box
/// (menus, touch buttons) appears over the game. The layer only decides who
/// gets the mouse and touch over the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    /// Over the page: the game takes mouse and touch in its box.
    Front,
    /// Under the page: still seen through it, but the page takes the input
    /// (while a Pipit overlay is open over the game).
    Behind,
    /// Not shown; the game keeps running.
    #[default]
    Hidden,
}

/// A rectangle in physical pixels of the main window's client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Turns the page's box into client pixels: scaled by the page's
/// `devicePixelRatio` (which carries both the monitor's scale and the page
/// zoom), rounded outwards to whole pixels and clipped to the client area.
/// `None` for a box that is not finite, a scale out of range, or nothing left
/// after clipping.
pub fn to_physical(rect: CssRect, scale: f64, client: (i32, i32)) -> Option<PhysRect> {
    let values = [rect.x, rect.y, rect.width, rect.height, scale];
    if values.iter().any(|v| !v.is_finite()) || !(0.25..=8.0).contains(&scale) {
        return None;
    }
    let (cw, ch) = (f64::from(client.0.max(0)), f64::from(client.1.max(0)));
    let left = (rect.x * scale).floor().clamp(0.0, cw);
    let top = (rect.y * scale).floor().clamp(0.0, ch);
    let right = ((rect.x + rect.width) * scale).ceil().clamp(0.0, cw);
    let bottom = ((rect.y + rect.height) * scale).ceil().clamp(0.0, ch);
    if right <= left || bottom <= top {
        return None;
    }
    Some(PhysRect {
        x: left as i32,
        y: top as i32,
        width: (right - left) as i32,
        height: (bottom - top) as i32,
    })
}

// Window styles (WinUser.h), spelled out so the pure rules below are tested
// on every platform.
const WS_POPUP: u32 = 0x8000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_MINIMIZE: u32 = 0x2000_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_MAXIMIZE: u32 = 0x0100_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
const WS_EX_APPWINDOW: u32 = 0x0004_0000;
const WS_EX_STATICEDGE: u32 = 0x0002_0000;

/// The style a hosted game window gets: a plain child, no frame, caption or
/// system menu, not minimised or maximised (SDL's fullscreen uses a popup).
pub fn child_style(style: u32) -> u32 {
    let drop = WS_POPUP
        | WS_CAPTION
        | WS_SYSMENU
        | WS_THICKFRAME
        | WS_MINIMIZEBOX
        | WS_MAXIMIZEBOX
        | WS_MINIMIZE
        | WS_MAXIMIZE;
    (style & !drop) | WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN
}

/// The extended style of a hosted game window: no edges, no taskbar button,
/// never topmost.
pub fn child_ex_style(ex_style: u32) -> u32 {
    let drop = WS_EX_DLGMODALFRAME
        | WS_EX_TOPMOST
        | WS_EX_WINDOWEDGE
        | WS_EX_CLIENTEDGE
        | WS_EX_STATICEDGE
        | WS_EX_APPWINDOW;
    ex_style & !drop
}

/// The rectangle of a size nudge: one pixel narrower (wider for a one-pixel
/// box). mkxp-z only rescales its picture to its window on a size change it
/// sees after it has started drawing, so a game placed once at launch keeps
/// drawing at its own size (512x384 in a corner) until something resizes it.
pub fn nudged(rect: PhysRect) -> PhysRect {
    let width = if rect.width > 1 { rect.width - 1 } else { rect.width + 1 };
    PhysRect { width, ..rect }
}

/// Whether the game switched itself to fullscreen: SDL gives its window the
/// popup style for that, and a hosted window never has it otherwise.
pub fn went_fullscreen(style: u32) -> bool {
    style & WS_POPUP != 0
}

/// Whether a window style is already the hosted one (`child_style` is a
/// fixed point on it).
pub fn is_hosted_style(style: u32) -> bool {
    child_style(style) == style
}

/// What the hook knows about a new window of the game's process.
#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub class: String,
    pub style: u32,
    pub ex_style: u32,
    /// The window has an owner (a dialog, a tooltip).
    pub owned: bool,
    /// The window's parent is the desktop.
    pub top_level: bool,
}

/// Classes of helper windows that every process may create and that are never
/// the game's picture.
const HELPER_CLASSES: &[&str] =
    &["IME", "MSCTFIME UI", "tooltips_class32", "ConsoleWindowClass", "#32770"];

/// Whether a new window is the game's main window: an unowned top-level
/// window that is not a tool window or a system helper. SDL's main window
/// (class `SDL_app`) passes; its message-only helper is not top-level; IME
/// and tooltip windows are owned or listed above. Error dialogs (`#32770`)
/// stay ordinary windows so the user can read them.
pub fn is_game_window(info: &WindowInfo) -> bool {
    info.top_level
        && !info.owned
        && info.style & WS_CHILD == 0
        && info.ex_style & WS_EX_TOOLWINDOW == 0
        && !HELPER_CLASSES.contains(&info.class.as_str())
}

/// The PC/AT set-1 scan code of a key named by `KeyboardEvent.code`, and
/// whether it is an extended (E0) key. The code names a physical key, so the
/// game gets the same key whatever the keyboard layout.
pub fn scan_code(code: &str) -> Option<(u16, bool)> {
    let plain = |s: u16| Some((s, false));
    let ext = |s: u16| Some((s, true));
    if let Some(letter) = code.strip_prefix("Key") {
        const LETTERS: &[(char, u16)] = &[
            ('Q', 0x10),
            ('W', 0x11),
            ('E', 0x12),
            ('R', 0x13),
            ('T', 0x14),
            ('Y', 0x15),
            ('U', 0x16),
            ('I', 0x17),
            ('O', 0x18),
            ('P', 0x19),
            ('A', 0x1E),
            ('S', 0x1F),
            ('D', 0x20),
            ('F', 0x21),
            ('G', 0x22),
            ('H', 0x23),
            ('J', 0x24),
            ('K', 0x25),
            ('L', 0x26),
            ('Z', 0x2C),
            ('X', 0x2D),
            ('C', 0x2E),
            ('V', 0x2F),
            ('B', 0x30),
            ('N', 0x31),
            ('M', 0x32),
        ];
        let mut chars = letter.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return None };
        return LETTERS.iter().find(|(l, _)| *l == c).and_then(|(_, s)| plain(*s));
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return match digit.parse::<u16>() {
            Ok(0) => plain(0x0B),
            Ok(d @ 1..=9) => plain(0x01 + d),
            _ => None,
        };
    }
    if let Some(n) = code.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return match n {
            1..=10 => plain(0x3A + n),
            11 => plain(0x57),
            12 => plain(0x58),
            _ => None,
        };
    }
    match code {
        "Escape" => plain(0x01),
        "Minus" => plain(0x0C),
        "Equal" => plain(0x0D),
        "Backspace" => plain(0x0E),
        "Tab" => plain(0x0F),
        "BracketLeft" => plain(0x1A),
        "BracketRight" => plain(0x1B),
        "Enter" => plain(0x1C),
        "ControlLeft" => plain(0x1D),
        "Semicolon" => plain(0x27),
        "Quote" => plain(0x28),
        "Backquote" => plain(0x29),
        "ShiftLeft" => plain(0x2A),
        "Backslash" => plain(0x2B),
        "Comma" => plain(0x33),
        "Period" => plain(0x34),
        "Slash" => plain(0x35),
        "ShiftRight" => plain(0x36),
        "AltLeft" => plain(0x38),
        "Space" => plain(0x39),
        "NumpadEnter" => ext(0x1C),
        "ControlRight" => ext(0x1D),
        "AltRight" => ext(0x38),
        "Home" => ext(0x47),
        "ArrowUp" => ext(0x48),
        "PageUp" => ext(0x49),
        "ArrowLeft" => ext(0x4B),
        "ArrowRight" => ext(0x4D),
        "End" => ext(0x4F),
        "ArrowDown" => ext(0x50),
        "PageDown" => ext(0x51),
        "Insert" => ext(0x52),
        "Delete" => ext(0x53),
        _ => None,
    }
}

/// The `lParam` of a WM_KEYDOWN/WM_KEYUP for one press or release: repeat
/// count 1, the scan code, the extended bit, and for a release the
/// previous-state and transition bits.
pub fn key_lparam(scan: u16, extended: bool, down: bool) -> isize {
    let mut value: u32 = 1 | (u32::from(scan & 0xFF) << 16);
    if extended {
        value |= 1 << 24;
    }
    if !down {
        value |= (1 << 30) | (1 << 31);
    }
    value as i32 as isize
}

/// A level for the game's own sound, as the system mixer sets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub volume: f32,
    pub muted: bool,
}

/// Pipit's volume (0 to 1) and mute as a level for the game's sound,
/// clamped to the mixer's range; `None` for a volume that is not a number.
pub fn session_level(volume: f64, muted: bool) -> Option<Level> {
    volume.is_finite().then(|| Level { volume: volume.clamp(0.0, 1.0) as f32, muted })
}

/// Sent to the page when the game's window is taken in (`attached: true`)
/// and when it is gone (`attached: false`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostEvent {
    pub run_id: String,
    pub attached: bool,
}

#[cfg(windows)]
pub use win::{Hosts, MainWindow};

#[cfg(not(windows))]
pub use other::{Hosts, MainWindow};

#[cfg(windows)]
mod win {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SetFocus, MAPVK_VSC_TO_VK_EX,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetAncestor, GetClassNameW, GetClientRect, GetMessageW, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
        KillTimer, PostMessageW, PostThreadMessageW, SetParent, SetTimer, SetWindowLongPtrW,
        SetWindowPos, ShowWindowAsync, TranslateMessage, CHILDID_SELF, EVENT_OBJECT_CREATE,
        EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW,
        EVENT_OBJECT_STATECHANGE, GA_PARENT, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HWND_BOTTOM,
        HWND_TOP, MSG, OBJID_WINDOW, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WINEVENT_OUTOFCONTEXT,
        WM_APP, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_TIMER,
    };

    use super::{
        child_ex_style, child_style, is_game_window, is_hosted_style, key_lparam, nudged,
        scan_code, to_physical, went_fullscreen, CssRect, HostEvent, Layer, Level, PhysRect,
        WindowInfo,
    };
    use crate::bridge::{BridgeError, BridgeResult};
    use crate::game_audio;

    /// The main window's handle, as Tauri gives it.
    #[derive(Debug, Clone, Copy)]
    pub struct MainWindow(pub isize);

    /// Posted to a hook thread: put the window where the shared state says.
    const WM_HOST_APPLY: u32 = WM_APP + 1;

    /// Posted to a hook thread: set the game's sound to the wanted level.
    const WM_HOST_SOUND: u32 = WM_APP + 2;

    /// How often a hook thread looks at the game window between events.
    const RECHECK_MS: u32 = 250;

    /// Every how many window checks the game's sound is looked at: its
    /// session appears late, and anew when the output device changes.
    const SOUND_EVERY: u32 = 4;

    /// What the page asked for and what the hook found, shared between the
    /// command threads and the hook thread.
    #[derive(Default)]
    struct Shared {
        /// The adopted game window (0 until found).
        game: isize,
        rect: Option<PhysRect>,
        layer: Layer,
        /// When the game was last sent its fullscreen toggle back.
        toggled: Option<Instant>,
        /// The level the page wants for the game's sound (`None`: untouched).
        sound: Option<Level>,
        /// The level the game's sound had before Pipit first changed it.
        original: Option<Level>,
        /// When to nudge the game's size (see `nudged`): a few seconds after
        /// it is taken in, and shortly after it resizes itself.
        nudges: Vec<Instant>,
        /// The window is one pixel off for a nudge; the next check puts it back.
        shrunk: bool,
    }

    impl Shared {
        /// Where the window should be now, nudge included.
        fn target(&self) -> Option<PhysRect> {
            self.rect.map(|r| if self.shrunk { nudged(r) } else { r })
        }

        /// Hands the game's sound back: returns the level to put back and
        /// drops Pipit's own, so the regular checks stop applying it again
        /// (until the game's first session, they apply it every 250 ms).
        fn take_restore(&mut self) -> Option<Level> {
            self.sound = None;
            self.original.take()
        }
    }

    /// The rule `take_restore` keeps, checked by the tests: after it, there
    /// is neither a level to put back nor one of Pipit's to apply.
    #[cfg(test)]
    pub(super) fn restore_rule_holds() -> bool {
        let level = Level { volume: 0.4, muted: true };
        let original = Level { volume: 1.0, muted: false };
        let mut shared =
            Shared { sound: Some(level), original: Some(original), ..Shared::default() };
        let first = shared.take_restore();
        let second = shared.take_restore();
        first == Some(original) && second.is_none() && shared.sound.is_none()
    }

    /// When a game just taken in gets its size nudged: its scripts set up
    /// their screen within the first seconds, a slow start later.
    const NUDGES_AFTER_ADOPT: [Duration; 2] = [Duration::from_secs(3), Duration::from_secs(8)];

    /// How long after the game resized itself its size is nudged.
    const NUDGE_AFTER_RESIZE: Duration = Duration::from_millis(600);

    struct Host {
        pid: u32,
        parent: isize,
        shared: Mutex<Shared>,
        /// The hook thread, for posting to it (0 until it runs).
        thread: AtomicU32,
        notify: Box<dyn Fn(HostEvent) + Send + Sync>,
        run_id: String,
    }

    /// Every hosted run, keyed by run id.
    #[derive(Default)]
    pub struct Hosts {
        live: Mutex<HashMap<String, Arc<Host>>>,
    }

    fn not_hosted() -> BridgeError {
        BridgeError::new("not_hosted", "no hosted run with this id")
    }

    impl Hosts {
        /// Starts watching a run that was just spawned: its main window is
        /// taken into `parent` as soon as it is created. Returns once the
        /// hook is installed, so a window created after this cannot slip by.
        pub fn attach(
            &self,
            run_id: &str,
            pid: u32,
            parent: MainWindow,
            notify: impl Fn(HostEvent) + Send + Sync + 'static,
        ) -> BridgeResult<()> {
            let host = Arc::new(Host {
                pid,
                parent: parent.0,
                shared: Mutex::new(Shared::default()),
                thread: AtomicU32::new(0),
                notify: Box::new(notify),
                run_id: run_id.to_owned(),
            });
            let (ready_tx, ready_rx) = mpsc::channel();
            let watched = host.clone();
            thread::Builder::new()
                .name(format!("host {run_id}"))
                .spawn(move || hook_thread(watched, ready_tx))
                .map_err(|e| BridgeError::new("host_failed", e.to_string()))?;
            match ready_rx.recv() {
                Ok(true) => {}
                _ => return Err(BridgeError::new("host_failed", "could not watch the game")),
            }
            self.live.lock().unwrap().insert(run_id.to_owned(), host);
            Ok(())
        }

        /// Ends the watch of a run (it exited): unhooks and ends the thread.
        /// Returns whether the run was hosted.
        pub fn release(&self, run_id: &str) -> bool {
            let Some(host) = self.live.lock().unwrap().remove(run_id) else { return false };
            let thread = host.thread.load(Ordering::SeqCst);
            // SAFETY: posting to a thread id; a stale id only fails.
            unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
            true
        }

        /// The run ids being hosted.
        pub fn run_ids(&self) -> Vec<String> {
            self.live.lock().unwrap().keys().cloned().collect()
        }

        fn get(&self, run_id: &str) -> BridgeResult<Arc<Host>> {
            self.live.lock().unwrap().get(run_id).cloned().ok_or_else(not_hosted)
        }

        /// Places the game over the page's box (CSS pixels times `scale`) in
        /// `layer`. A hidden game keeps running.
        pub fn place(
            &self,
            run_id: &str,
            rect: CssRect,
            scale: f64,
            layer: Layer,
        ) -> BridgeResult<()> {
            let host = self.get(run_id)?;
            let client = client_size(host.parent);
            let phys = to_physical(rect, scale, client);
            if layer != Layer::Hidden && phys.is_none() {
                return Err(BridgeError::new("bad_rect", "the box is empty or out of range"));
            }
            {
                let mut shared = host.shared.lock().unwrap();
                if phys.is_some() {
                    shared.rect = phys;
                }
                shared.layer = layer;
            }
            host.poke();
            Ok(())
        }

        /// The adopted window, or `not_attached` while the game has not made
        /// one yet.
        fn game(&self, run_id: &str) -> BridgeResult<isize> {
            let game = self.get(run_id)?.shared.lock().unwrap().game;
            if game == 0 {
                return Err(BridgeError::new("not_attached", "the game has no window yet"));
            }
            Ok(game)
        }

        /// Sends one key press or release, named by `KeyboardEvent.code`, to
        /// the game's window only (posted, so it cannot reach another
        /// program whatever has the focus).
        pub fn key(&self, run_id: &str, code: &str, down: bool) -> BridgeResult<()> {
            if scan_code(code).is_none() {
                return Err(BridgeError::new("unknown_key", format!("no key {code:?}")));
            }
            let game = self.game(run_id)?;
            // SAFETY: plain calls; a dead window makes PostMessageW fail.
            if !unsafe { post_key(game as HWND, code, down) } {
                return Err(BridgeError::new("not_attached", "the game's window is gone"));
            }
            Ok(())
        }

        /// Gives the keyboard focus to the game. Must run on the main
        /// window's thread: a hosted child shares that thread's input state,
        /// and `SetFocus` only works within it.
        pub fn focus(&self, run_id: &str) -> BridgeResult<()> {
            let game = self.game(run_id)?;
            // SAFETY: plain call; refuses a window not in this input queue.
            unsafe { SetFocus(game as HWND) };
            Ok(())
        }

        /// Sets the game's own sound (its audio sessions) to `level`; applied
        /// as soon as the game has a session, and kept on device changes.
        pub fn sound(&self, run_id: &str, level: Level) -> BridgeResult<()> {
            let host = self.get(run_id)?;
            host.shared.lock().unwrap().sound = Some(level);
            let thread = host.thread.load(Ordering::SeqCst);
            // SAFETY: posting to our own hook thread; fails only if it ended.
            unsafe { PostThreadMessageW(thread, WM_HOST_SOUND, 0, 0) };
            Ok(())
        }

        /// Puts the game's sound back to the level it had before Pipit
        /// changed it (Windows would keep Pipit's level for the game's next
        /// start); before the game is killed, which leaves no time later.
        pub fn restore_sound(&self, run_id: &str) {
            if let Ok(host) = self.get(run_id) {
                game_audio::init_thread();
                restore_sound(&host);
            }
        }

        /// Asks the game to close as if its close button were pressed.
        /// Returns whether the request was posted.
        pub fn close(&self, run_id: &str) -> bool {
            match self.game(run_id) {
                // SAFETY: plain call on a window of the shell's own run.
                Ok(game) => unsafe { PostMessageW(game as HWND, WM_CLOSE, 0, 0) != 0 },
                Err(_) => false,
            }
        }
    }

    impl Host {
        fn poke(&self) {
            let thread = self.thread.load(Ordering::SeqCst);
            // SAFETY: posting to our own hook thread; fails only if it ended.
            unsafe { PostThreadMessageW(thread, WM_HOST_APPLY, 0, 0) };
        }
    }

    fn client_size(hwnd: isize) -> (i32, i32) {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: `rect` is a valid out pointer.
        unsafe { GetClientRect(hwnd as HWND, &mut rect) };
        (rect.right - rect.left, rect.bottom - rect.top)
    }

    thread_local! {
        /// The host a hook thread serves: the WinEvent callback has no
        /// user data, and each host has its own thread.
        static CURRENT: RefCell<Option<Arc<Host>>> = const { RefCell::new(None) };
    }

    fn hook_thread(host: Arc<Host>, ready: mpsc::Sender<bool>) {
        // SAFETY: plain calls; the hook is removed before the thread ends,
        // and out-of-context callbacks only run inside this thread's
        // message loop.
        unsafe {
            host.thread.store(GetCurrentThreadId(), Ordering::SeqCst);
            game_audio::init_thread();
            CURRENT.with(|c| *c.borrow_mut() = Some(host.clone()));
            let hook = SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_LOCATIONCHANGE,
                std::ptr::null_mut(),
                Some(on_event),
                host.pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if hook.is_null() {
                let _ = ready.send(false);
                return;
            }
            // The window may already exist if the game was quick.
            adopt_existing(&host);
            let _ = ready.send(true);
            // Some changes fire no event (SDL restyling its window for
            // fullscreen), so the window is also looked at a few times a
            // second.
            let timer = SetTimer(std::ptr::null_mut(), 0, RECHECK_MS, None);
            let mut msg: MSG = std::mem::zeroed();
            let mut ticks: u32 = 0;
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.hwnd.is_null() && msg.message == WM_HOST_APPLY {
                    apply(&host);
                    continue;
                }
                if msg.hwnd.is_null() && msg.message == WM_HOST_SOUND {
                    apply_sound(&host);
                    continue;
                }
                if msg.hwnd.is_null() && msg.message == WM_TIMER {
                    ticks = ticks.wrapping_add(1);
                    // Every check until the game's first session shows up,
                    // so its first sound already plays at Pipit's level.
                    let found = host.shared.lock().unwrap().original.is_some();
                    if !found || ticks.is_multiple_of(SOUND_EVERY) {
                        apply_sound(&host);
                    }
                    nudge_tick(&host);
                    let game = host.shared.lock().unwrap().game;
                    if game != 0 && IsWindow(game as HWND) != 0 {
                        fix(&host, game as HWND);
                    }
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            KillTimer(std::ptr::null_mut(), timer);
            UnhookWinEvent(hook);
            CURRENT.with(|c| *c.borrow_mut() = None);
        }
    }

    unsafe extern "system" fn on_event(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        object: i32,
        child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if hwnd.is_null() || object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
            return;
        }
        let Some(host) = CURRENT.with(|c| c.borrow().clone()) else { return };
        let game = host.shared.lock().unwrap().game;
        match event {
            EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW if game == 0 => try_adopt(&host, hwnd),
            EVENT_OBJECT_DESTROY if game == hwnd as isize => {
                // The game is closing: its sessions still exist for a moment.
                restore_sound(&host);
                host.shared.lock().unwrap().game = 0;
                (host.notify)(HostEvent { run_id: host.run_id.clone(), attached: false });
            }
            EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_LOCATIONCHANGE
            | EVENT_OBJECT_STATECHANGE
                if game == hwnd as isize =>
            {
                fix(&host, hwnd)
            }
            _ => {}
        }
    }

    /// Puts the game window back if it left its place.
    unsafe fn fix(host: &Host, hwnd: HWND) {
        if !drifted(host, hwnd) {
            return;
        }
        // The game changed its own size (its scripts setting up their
        // screen): once it is put back, nudge it so it draws at the box's size.
        {
            let mut shared = host.shared.lock().unwrap();
            // Not its own nudges: their events arrive late, at sizes the
            // shell set itself.
            let size = |r: PhysRect| (r.width, r.height);
            let now_size = size(placed_rect(host, hwnd));
            let resized =
                shared.rect.is_some_and(|r| now_size != size(r) && now_size != size(nudged(r)));
            let soon = Instant::now() + NUDGE_AFTER_RESIZE;
            if resized && !shared.nudges.iter().any(|t| *t <= soon) {
                shared.nudges.push(soon);
            }
        }
        if went_fullscreen(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32) {
            leave_fullscreen(host, hwnd);
        }
        apply(host);
    }

    /// Runs the nudges that are due: one pixel off on one check, back on the
    /// next, so the game sees two real size changes.
    unsafe fn nudge_tick(host: &Host) {
        {
            let mut shared = host.shared.lock().unwrap();
            if shared.game == 0 {
                return;
            }
            if shared.shrunk {
                shared.shrunk = false;
            } else {
                let now = Instant::now();
                let Some(due) = shared.nudges.iter().position(|t| *t <= now) else { return };
                shared.nudges.remove(due);
                if shared.layer == Layer::Hidden || shared.rect.is_none() {
                    return;
                }
                shared.shrunk = true;
            }
        }
        apply(host);
    }

    /// Sets the game's sessions to the wanted level, noting the level they
    /// had the first time.
    fn apply_sound(host: &Host) {
        let Some(want) = host.shared.lock().unwrap().sound else { return };
        if let Some(before) = game_audio::set(host.pid, want) {
            host.shared.lock().unwrap().original.get_or_insert(before);
        }
    }

    fn restore_sound(host: &Host) {
        let original = host.shared.lock().unwrap().take_restore();
        if let Some(original) = original {
            game_audio::set(host.pid, original);
        }
    }

    /// Sends the game its own fullscreen toggle (Alt+Enter) back, at most
    /// once a second: SDL then leaves fullscreen by itself and draws at the
    /// window's size again. Forcing the window back alone leaves SDL drawing
    /// for the whole monitor, zoomed into the box.
    unsafe fn leave_fullscreen(host: &Host, hwnd: HWND) {
        {
            let mut shared = host.shared.lock().unwrap();
            if shared.toggled.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
                return;
            }
            shared.toggled = Some(Instant::now());
        }
        for (code, down) in
            [("AltLeft", true), ("Enter", true), ("Enter", false), ("AltLeft", false)]
        {
            post_key(hwnd, code, down);
        }
    }

    /// Posts one key press or release to a window. Returns whether it was
    /// posted.
    unsafe fn post_key(hwnd: HWND, code: &str, down: bool) -> bool {
        let Some((scan, extended)) = scan_code(code) else { return false };
        let full = u32::from(scan) | if extended { 0xE000 } else { 0 };
        let vk = MapVirtualKeyW(full, MAPVK_VSC_TO_VK_EX);
        let message = if down { WM_KEYDOWN } else { WM_KEYUP };
        PostMessageW(hwnd, message, vk as usize, key_lparam(scan, extended, down)) != 0
    }

    /// Looks for a window of the game that was created before the hook.
    unsafe fn adopt_existing(host: &Arc<Host>) {
        use windows_sys::core::BOOL;
        use windows_sys::Win32::Foundation::LPARAM;
        use windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows;
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
            let host = &*(data as *const Arc<Host>);
            if host.shared.lock().unwrap().game == 0 {
                try_adopt(host, hwnd);
            }
            1
        }
        EnumWindows(Some(each), host as *const Arc<Host> as LPARAM);
    }

    unsafe fn window_info(hwnd: HWND) -> WindowInfo {
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        WindowInfo {
            class: String::from_utf16_lossy(&class[..len]),
            style: GetWindowLongPtrW(hwnd, GWL_STYLE) as u32,
            ex_style: GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
            owned: !GetWindow(hwnd, GW_OWNER).is_null(),
            top_level: GetAncestor(hwnd, GA_PARENT)
                == windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow(),
        }
    }

    /// Takes `hwnd` in if it is the game's main window.
    unsafe fn try_adopt(host: &Arc<Host>, hwnd: HWND) {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != host.pid || !is_game_window(&window_info(hwnd)) {
            return;
        }
        {
            let mut shared = host.shared.lock().unwrap();
            shared.game = hwnd as isize;
            let now = Instant::now();
            shared.nudges = NUDGES_AFTER_ADOPT.iter().map(|d| now + *d).collect();
            shared.shrunk = false;
        }
        apply(host);
        (host.notify)(HostEvent { run_id: host.run_id.clone(), attached: true });
    }

    /// Whether the game window left the state `apply` puts it in.
    unsafe fn drifted(host: &Host, hwnd: HWND) -> bool {
        let (rect, layer) = {
            let shared = host.shared.lock().unwrap();
            (shared.target(), shared.layer)
        };
        if parent_of(hwnd) != host.parent
            || !is_hosted_style(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32)
        {
            return true;
        }
        let shown = IsWindowVisible(hwnd) != 0;
        match (layer, rect) {
            (Layer::Front | Layer::Behind, Some(want)) => !shown || placed_rect(host, hwnd) != want,
            _ => shown,
        }
    }

    /// The real parent (`GetParent` answers the owner for a popup, and
    /// SDL's fullscreen sets the popup style).
    unsafe fn parent_of(hwnd: HWND) -> isize {
        GetAncestor(hwnd, GA_PARENT) as isize
    }

    /// The window's rectangle in the parent's client pixels.
    unsafe fn placed_rect(host: &Host, hwnd: HWND) -> PhysRect {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(hwnd, &mut r);
        let mut points = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
        MapWindowPoints(std::ptr::null_mut(), host.parent as HWND, points.as_mut_ptr(), 2);
        PhysRect {
            x: points[0].x,
            y: points[0].y,
            width: points[1].x - points[0].x,
            height: points[1].y - points[0].y,
        }
    }

    /// Makes the game window a child of the main window, over the page's box
    /// or hidden. The moves are asynchronous; `SetParent` and the style
    /// changes wait on the game's thread, so they only ever run here, on the
    /// hook thread.
    unsafe fn apply(host: &Host) {
        let (game, rect, layer) = {
            let shared = host.shared.lock().unwrap();
            (shared.game as HWND, shared.target(), shared.layer)
        };
        if game.is_null() || IsWindow(game) == 0 {
            return;
        }
        let mut restyled = false;
        // Parent first: a window restyled as a child while still on the
        // desktop shows there, at its own place, until it is moved in.
        if parent_of(game) != host.parent {
            SetParent(game, host.parent as HWND);
            restyled = true;
        }
        let style = GetWindowLongPtrW(game, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(game, GWL_EXSTYLE) as u32;
        if child_style(style) != style {
            SetWindowLongPtrW(game, GWL_STYLE, child_style(style) as i32 as isize);
            restyled = true;
        }
        if child_ex_style(ex_style) != ex_style {
            SetWindowLongPtrW(game, GWL_EXSTYLE, child_ex_style(ex_style) as i32 as isize);
            restyled = true;
        }
        let frame = if restyled { SWP_FRAMECHANGED } else { 0 };
        match (layer, rect) {
            (Layer::Front | Layer::Behind, Some(r)) => {
                let after = if layer == Layer::Front { HWND_TOP } else { HWND_BOTTOM };
                SetWindowPos(
                    game,
                    after,
                    r.x,
                    r.y,
                    r.width,
                    r.height,
                    SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_SHOWWINDOW | frame,
                );
            }
            _ => {
                if restyled {
                    SetWindowPos(
                        game,
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_ASYNCWINDOWPOS
                            | SWP_NOACTIVATE
                            | SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOZORDER
                            | frame,
                    );
                }
                ShowWindowAsync(game, SW_HIDE);
            }
        }
    }
}

#[cfg(not(windows))]
mod other {
    use super::{CssRect, HostEvent, Layer, Level};
    use crate::bridge::{BridgeError, BridgeResult};

    #[derive(Debug, Clone, Copy)]
    pub struct MainWindow(pub isize);

    /// Hosting a game is only built for Windows; everything refuses.
    #[derive(Default)]
    pub struct Hosts;

    fn not_available() -> BridgeError {
        BridgeError::new("not_available", "hosting a game is only available on Windows")
    }

    impl Hosts {
        pub fn attach(
            &self,
            _run_id: &str,
            _pid: u32,
            _parent: MainWindow,
            _notify: impl Fn(HostEvent) + Send + Sync + 'static,
        ) -> BridgeResult<()> {
            Err(not_available())
        }
        pub fn release(&self, _run_id: &str) -> bool {
            false
        }
        pub fn run_ids(&self) -> Vec<String> {
            Vec::new()
        }
        pub fn place(&self, _: &str, _: CssRect, _: f64, _: Layer) -> BridgeResult<()> {
            Err(not_available())
        }
        pub fn key(&self, _: &str, _: &str, _: bool) -> BridgeResult<()> {
            Err(not_available())
        }
        pub fn focus(&self, _: &str) -> BridgeResult<()> {
            Err(not_available())
        }
        pub fn sound(&self, _: &str, _: Level) -> BridgeResult<()> {
            Err(not_available())
        }
        pub fn restore_sound(&self, _: &str) {}
        pub fn close(&self, _: &str) -> bool {
            false
        }
    }
}

#[cfg(all(test, windows))]
mod win_tests {
    use super::win::restore_rule_holds;

    #[test]
    fn handing_the_sound_back_stops_pipit_applying_its_level() {
        assert!(restore_rule_holds());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn css(x: f64, y: f64, width: f64, height: f64) -> CssRect {
        CssRect { x, y, width, height }
    }

    #[test]
    fn page_boxes_become_whole_client_pixels() {
        let r = |x, y, w, h| Some(PhysRect { x, y, width: w, height: h });
        assert_eq!(
            to_physical(css(10.0, 20.0, 480.0, 320.0), 1.0, (1000, 700)),
            r(10, 20, 480, 320)
        );
        assert_eq!(
            to_physical(css(10.0, 20.0, 480.0, 320.0), 1.5, (2000, 2000)),
            r(15, 30, 720, 480)
        );
        // Fractions round outwards so the game covers the whole box.
        assert_eq!(to_physical(css(0.4, 0.6, 10.2, 10.2), 1.25, (100, 100)), r(0, 0, 14, 14));
        // Clipped to the client area.
        assert_eq!(to_physical(css(-50.0, -10.0, 200.0, 100.0), 1.0, (120, 60)), r(0, 0, 120, 60));
    }

    #[test]
    fn hopeless_boxes_are_refused() {
        let client = (800, 600);
        assert_eq!(to_physical(css(0.0, 0.0, 0.0, 100.0), 1.0, client), None);
        assert_eq!(to_physical(css(900.0, 0.0, 100.0, 100.0), 1.0, client), None);
        assert_eq!(to_physical(css(f64::NAN, 0.0, 100.0, 100.0), 1.0, client), None);
        assert_eq!(to_physical(css(0.0, 0.0, f64::INFINITY, 100.0), 1.0, client), None);
        assert_eq!(to_physical(css(0.0, 0.0, 100.0, 100.0), 0.0, client), None);
        assert_eq!(to_physical(css(0.0, 0.0, 100.0, 100.0), 100.0, client), None);
        assert_eq!(to_physical(css(0.0, 0.0, 100.0, -5.0), 1.0, client), None);
    }

    /// SDL's windowed style (overlapped window) and its fullscreen style
    /// (popup) both become the same plain child.
    #[test]
    fn game_windows_become_plain_children() {
        const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
        const WS_VISIBLE: u32 = 0x1000_0000;
        let windowed = WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN;
        let child = child_style(windowed);
        assert_eq!(child, WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN);
        assert_eq!(child_style(WS_POPUP | WS_VISIBLE | WS_MAXIMIZE), child);
        assert!(is_hosted_style(child));
        assert!(!is_hosted_style(windowed));
        assert_eq!(child_style(child), child);

        let ex = WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_TOPMOST | 0x0000_0010;
        assert_eq!(child_ex_style(ex), 0x0000_0010);
    }

    /// SDL's fullscreen gives the window the popup style; the hosted style
    /// and SDL's windowed style never have it.
    #[test]
    fn a_switch_to_fullscreen_is_seen_in_the_style() {
        const WS_VISIBLE: u32 = 0x1000_0000;
        assert!(went_fullscreen(0xD600_0000));
        assert!(went_fullscreen(WS_POPUP | WS_VISIBLE));
        assert!(!went_fullscreen(child_style(0x56CF_0000)));
        assert!(!went_fullscreen(0x56CF_0000));
    }

    #[test]
    fn a_nudge_changes_the_width_by_one_pixel() {
        let r = PhysRect { x: 10, y: 20, width: 914, height: 685 };
        assert_eq!(nudged(r), PhysRect { width: 913, ..r });
        let one = PhysRect { width: 1, ..r };
        assert_eq!(nudged(one), PhysRect { width: 2, ..r });
    }

    #[test]
    fn pipit_volume_becomes_a_mixer_level() {
        assert_eq!(session_level(0.8, false), Some(Level { volume: 0.8, muted: false }));
        assert_eq!(session_level(1.5, true), Some(Level { volume: 1.0, muted: true }));
        assert_eq!(session_level(-0.2, false), Some(Level { volume: 0.0, muted: false }));
        assert_eq!(session_level(f64::NAN, false), None);
        assert_eq!(session_level(f64::INFINITY, false), None);
    }

    #[test]
    fn layers_are_named_as_the_page_sends_them() {
        let layer = |s: &str| serde_json::from_str::<Layer>(s);
        assert_eq!(layer("\"front\"").unwrap(), Layer::Front);
        assert_eq!(layer("\"behind\"").unwrap(), Layer::Behind);
        assert_eq!(layer("\"hidden\"").unwrap(), Layer::Hidden);
        assert!(layer("\"Front\"").is_err() && layer("true").is_err());
        assert_eq!(Layer::default(), Layer::Hidden);
    }

    #[test]
    fn only_the_main_window_is_taken_in() {
        let window = |class: &str, style: u32, ex_style: u32, owned, top_level| WindowInfo {
            class: class.to_owned(),
            style,
            ex_style,
            owned,
            top_level,
        };
        assert!(is_game_window(&window("SDL_app", 0x00CF_0000, WS_EX_APPWINDOW, false, true)));
        assert!(is_game_window(&window("SDL_app", WS_POPUP, 0, false, true)));
        // An IME window, a tooltip, an error dialog, a tool window, a child,
        // a message-only helper, an owned popup.
        assert!(!is_game_window(&window("IME", WS_POPUP, 0, false, true)));
        assert!(!is_game_window(&window("tooltips_class32", WS_POPUP, 0, false, true)));
        assert!(!is_game_window(&window("#32770", WS_POPUP | WS_CAPTION, 0, false, true)));
        assert!(!is_game_window(&window("SDL_app", WS_POPUP, WS_EX_TOOLWINDOW, false, true)));
        assert!(!is_game_window(&window("SDL_app", WS_CHILD, 0, false, true)));
        assert!(!is_game_window(&window("SDLHelperWindowInputCatcher", 0, 0, false, false)));
        assert!(!is_game_window(&window("SDL_app", WS_POPUP, 0, true, true)));
    }

    #[test]
    fn key_codes_map_to_physical_scan_codes() {
        assert_eq!(scan_code("KeyA"), Some((0x1E, false)));
        assert_eq!(scan_code("KeyZ"), Some((0x2C, false)));
        assert_eq!(scan_code("KeyX"), Some((0x2D, false)));
        assert_eq!(scan_code("Digit1"), Some((0x02, false)));
        assert_eq!(scan_code("Digit9"), Some((0x0A, false)));
        assert_eq!(scan_code("Digit0"), Some((0x0B, false)));
        assert_eq!(scan_code("F1"), Some((0x3B, false)));
        assert_eq!(scan_code("F10"), Some((0x44, false)));
        assert_eq!(scan_code("F12"), Some((0x58, false)));
        assert_eq!(scan_code("Enter"), Some((0x1C, false)));
        assert_eq!(scan_code("Escape"), Some((0x01, false)));
        assert_eq!(scan_code("Space"), Some((0x39, false)));
        assert_eq!(scan_code("ShiftLeft"), Some((0x2A, false)));
        assert_eq!(scan_code("ArrowUp"), Some((0x48, true)));
        assert_eq!(scan_code("ArrowDown"), Some((0x50, true)));
        assert_eq!(scan_code("ArrowLeft"), Some((0x4B, true)));
        assert_eq!(scan_code("ArrowRight"), Some((0x4D, true)));
        assert_eq!(scan_code("ControlRight"), Some((0x1D, true)));
        for bad in ["", "Key", "KeyAA", "Keya", "Digit10", "F0", "F13", "Fn", "MetaLeft", "a"] {
            assert_eq!(scan_code(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn key_messages_carry_scan_code_and_transition() {
        assert_eq!(key_lparam(0x1E, false, true), 0x001E_0001);
        assert_eq!(key_lparam(0x48, true, true), 0x0148_0001);
        assert_eq!(key_lparam(0x1E, false, false) as u32 as u64, 0xC01E_0001);
        assert_eq!(key_lparam(0x48, true, false) as u32 as u64, 0xC148_0001);
    }
}
