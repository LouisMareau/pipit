//! A hosted game's own sound (Windows): the game plays through its own audio
//! sessions, which Pipit's page cannot reach, so the shell sets their volume
//! and mute the way the system mixer does. A session only exists once the
//! game has played a sound, and a new one appears when the output device
//! changes, so the host keeps applying the wanted level (`host.rs`).
//!
//! Windows remembers a program's mixer level, also for its next start outside
//! Pipit: the host puts the level it first found back when the game closes.

use windows::core::Interface;
use windows::Win32::Media::Audio::{
    eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::host::Level;

/// Readies COM on the calling thread. A thread already set up (Tauri's main
/// thread) keeps its own mode, which works as well.
pub fn init_thread() {
    // SAFETY: plain call; a second call or another mode only returns an error.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// The volume controls of every audio session of `pid`, on every active
/// output device.
fn sessions(pid: u32) -> windows::core::Result<Vec<ISimpleAudioVolume>> {
    let mut found = Vec::new();
    // SAFETY: COM calls on interfaces the calls themselves return.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..list.GetCount()? {
            let Ok(manager) = list.Item(d)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            else {
                continue;
            };
            let all = manager.GetSessionEnumerator()?;
            for s in 0..all.GetCount()? {
                let control: IAudioSessionControl2 = all.GetSession(s)?.cast()?;
                if control.GetProcessId().ok() == Some(pid) {
                    found.push(control.cast()?);
                }
            }
        }
    }
    Ok(found)
}

/// Sets every session of `pid` to `want`. Returns the level the first one
/// had before, or `None` while the game has no session yet.
pub fn set(pid: u32, want: Level) -> Option<Level> {
    let mut before = None;
    for session in sessions(pid).ok()? {
        // SAFETY: COM calls on a live interface; a gone session only errors.
        unsafe {
            let (Ok(volume), Ok(muted)) = (session.GetMasterVolume(), session.GetMute()) else {
                continue;
            };
            let now = Level { volume, muted: muted.as_bool() };
            before.get_or_insert(now);
            if now != want {
                let _ = session.SetMasterVolume(want.volume, std::ptr::null());
                let _ = session.SetMute(want.muted, std::ptr::null());
            }
        }
    }
    before
}
