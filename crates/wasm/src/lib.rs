//! WebAssembly bindings. The web app talks to `Emulator` from a Web Worker.
//!
//! An `Emulator` is one or more consoles of one kind playing together (made with
//! `linked`; every console is emulated here and `local` is the one this player
//! sees and controls): Game Boy Advances or Game Boys on a cable, or DSs within
//! wireless range of each other. A PlayStation is always alone. Frames are exposed
//! as a pointer into WASM memory (RGBA bytes, ready for an `ImageData`) so the
//! worker can copy them out without an intermediate `Vec`.

use pipit_gba::{Gba, Keys, Unanswered};
use pipit_gbc::Gbc;
use pipit_nds::{Nds, Slot2};
use pipit_ps1::speed::{Drawing, Switched};
use pipit_ps1::{Interpreter, Ps1, Stop};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// Set by the worker (`web/src/platform/worker.ts`) before it loads this module.
    /// `catch`, so that a page without it still gets the plain crash.
    #[wasm_bindgen(js_name = pipitPanicked, catch)]
    fn panicked(file: &str, line: u32) -> Result<(), JsValue>;
}

/// Tells the worker where a panic happened, just before it stops the module. Only
/// the place: a panic's message can hold values from the game.
#[wasm_bindgen(start)]
fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(at) = info.location() {
            let _ = panicked(at.file(), at.line());
        }
    }));
}

/// Crashes on purpose, as a fault in a core would. The worker calls it for the test
/// program titled `PIPIT CRASH` only (`scripts/make-report-roms.mjs`).
#[wasm_bindgen]
pub fn crash_for_test() {
    panic!("crash asked for by the test program");
}

/// `system` values the front-end passes: 0 is a Game Boy Advance.
const SYSTEM_GBC: u8 = 1;
const SYSTEM_NDS: u8 = 2;
const SYSTEM_PS1: u8 = 3;
/// Frames in a second of every console but the PlayStation: the Advance's and the
/// Game Boy's exactly, the DS's within 0.2 %.
const HANDHELD_RATE: f64 = 16_777_216.0 / 280_896.0;
/// Bits of a DS's input number that carry the pen (see `set_player_keys`).
const PEN_INCLUDED: u32 = 1 << 30;
const PEN_DOWN: u32 = 1 << 28;

/// One long-lived object either way: the size difference does not matter.
#[allow(clippy::large_enum_variant)]
enum Core {
    Gba(pipit_gba::Link),
    Gbc(pipit_gbc::Link),
    Nds(pipit_nds::Link),
    /// Its drawing can be switched off, for the speed page.
    Ps1(Ps1<Interpreter, Switched>),
}

/// A console's picture (the last console's, for a player index past the end).
fn framebuffer(core: &Core, player: usize) -> &[u32] {
    match core {
        Core::Gba(link) => link.nodes()[player.min(link.nodes().len() - 1)].framebuffer(),
        Core::Gbc(link) => link.nodes()[player.min(link.nodes().len() - 1)].framebuffer(),
        Core::Nds(link) => link.nodes()[player.min(link.nodes().len() - 1)].framebuffer(),
        Core::Ps1(console) => &console.picture().pixels,
    }
}

/// 0xFFRRGGBB pixels to RGBA bytes, through the colour table when there is one.
fn convert(framebuffer: &[u32], rgba: &mut [u8], lut: Option<&[[u8; 4]]>) {
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    if let Some(lut) = lut {
        for (px, out) in framebuffer.iter().zip(pixels) {
            *out = lut[pipit_gbc::color::lut_index(*px)];
        }
    } else {
        for (px, out) in framebuffer.iter().zip(pixels) {
            *out = [(px >> 16) as u8, (px >> 8) as u8, *px as u8, 0xFF];
        }
    }
}

/// What a program needed when it stopped; empty when it just ended.
fn missing(stop: Stop) -> String {
    match stop {
        Stop::Exited(_) | Stop::Returned | Stop::Limit => String::new(),
        Stop::UnknownCall { vector, function } => {
            format!("BIOS function {function:X}h at {vector:X}h")
        }
        Stop::Exception { code, epc, .. } => format!("exception {code} at {epc:08X}h"),
    }
}

#[wasm_bindgen]
pub struct Emulator {
    core: Core,
    local: usize,
    /// The console whose picture and sound are shown: the local one, or a partner's.
    view: usize,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
    /// A second picture, of whichever console `render_side` was last asked for.
    side: Vec<u8>,
    /// Colour correction table, when the LCD look is on.
    color_lut: Option<Vec<[u8; 4]>>,
    /// Set once a PlayStation program runs no more (see `stopped`).
    stopped: Option<String>,
}

#[wasm_bindgen]
impl Emulator {
    /// Creates an emulator for the ROM bytes: `system` 0 is a Game Boy Advance
    /// (with an optional BIOS image), 1 a Game Boy (Color), 2 a DS, 3 a PlayStation,
    /// which starts on Pipit's BIOS unless it is given an image of the player's own.
    /// Its program or that image is refused with an error when it cannot run.
    #[wasm_bindgen(constructor)]
    pub fn new(rom: &[u8], bios: Option<Vec<u8>>, system: u8) -> Result<Emulator, JsError> {
        Self::linked(rom, 1, 0, bios, system, false, None)
    }

    /// `players` consoles on a link cable, all running this ROM; `local` is the
    /// one this player sees and controls. A Game Boy cable joins two; a PlayStation
    /// has no link.
    pub fn linked(
        rom: &[u8],
        players: usize,
        local: usize,
        bios: Option<Vec<u8>>,
        system: u8,
        wireless: bool,
        firmware: Option<Vec<u8>>,
    ) -> Result<Emulator, JsError> {
        let (core, width, height) = if system == SYSTEM_NDS {
            // Both screens, the top one above the bottom one.
            let nodes = (0..players)
                .map(|_| Nds::new(rom.to_vec(), None, None, firmware.clone()))
                .collect();
            let link = pipit_nds::Link::new(nodes);
            (Core::Nds(link), pipit_nds::SCREEN_WIDTH, pipit_nds::SCREEN_HEIGHT * 2)
        } else if system == SYSTEM_PS1 {
            let console = match &bios {
                Some(image) => Ps1::with_own_bios(rom, image),
                None => Ps1::with_bios(rom),
            };
            let console = console
                .map_err(|e| JsError::new(&e.to_string()))?
                .with_renderer(Switched::default());
            let (width, height) = (console.picture().width, console.picture().height);
            (Core::Ps1(console), width as usize, height as usize)
        } else if system == SYSTEM_GBC {
            let nodes = (0..players.min(2)).map(|_| Gbc::new(rom.to_vec())).collect();
            (
                Core::Gbc(pipit_gbc::Link::new(nodes)),
                pipit_gbc::SCREEN_WIDTH,
                pipit_gbc::SCREEN_HEIGHT,
            )
        } else {
            let nodes = (0..players).map(|_| Gba::new(rom.to_vec(), bios.clone())).collect();
            let link = if wireless {
                pipit_gba::Link::wireless(nodes)
            } else {
                pipit_gba::Link::new(nodes)
            };
            (Core::Gba(link), pipit_gba::SCREEN_WIDTH, pipit_gba::SCREEN_HEIGHT)
        };
        let local = local.min(players.max(1) - 1);
        Ok(Emulator {
            core,
            local,
            view: local,
            width,
            height,
            rgba: vec![0; width * height * 4],
            side: Vec::new(),
            color_lut: None,
            stopped: None,
        })
    }

    pub fn players(&self) -> usize {
        match &self.core {
            Core::Gba(link) => link.nodes().len(),
            Core::Gbc(link) => link.nodes().len(),
            Core::Nds(link) => link.nodes().len(),
            Core::Ps1(_) => 1,
        }
    }

    /// The picture's size; a PlayStation's can change with every frame.
    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Frames in a second; a PlayStation program chooses about 60 or 50.
    pub fn frame_rate(&self) -> f64 {
        match &self.core {
            Core::Ps1(console) => console.frame_rate(),
            _ => HANDHELD_RATE,
        }
    }

    /// Set when a PlayStation program has stopped: what it needed that Pipit does
    /// not have yet, or an empty text when it ended by itself.
    pub fn stopped(&self) -> Option<String> {
        self.stopped.clone()
    }

    /// For the speed page: whether a PlayStation's drawing commands are carried out
    /// (0), left out (1) or counted instead (2).
    pub fn set_drawing(&mut self, mode: u8) {
        if let Core::Ps1(console) = &mut self.core {
            console.renderer.drawing = match mode {
                0 => Drawing::On,
                1 => Drawing::Off,
                _ => Drawing::Counted,
            };
        }
    }

    /// What a PlayStation did so far: instructions, commands of the 3D unit, and of
    /// the drawing that was counted the triangles, their pixels, and those of them
    /// that let through what is behind. Empty for other consoles.
    pub fn work(&self) -> Vec<f64> {
        let Core::Ps1(console) = &self.core else { return Vec::new() };
        let (cpu, counts) = (&console.machine.cpu, &console.renderer.counts);
        [cpu.instructions, cpu.gte.commands, counts.triangles, counts.pixels, counts.blended]
            .map(|count| count as f64)
            .to_vec()
    }

    /// Whether the game is a colour one (false for a classic Game Boy game).
    pub fn is_color(&self) -> bool {
        match &self.core {
            Core::Gba(_) => true,
            Core::Gbc(link) => link.nodes()[self.local].is_color(),
            Core::Nds(_) | Core::Ps1(_) => true,
        }
    }

    /// Emulates until the next frame is complete and converts it to RGBA.
    pub fn run_frame(&mut self) {
        self.advance();
        self.refresh_frame();
    }

    fn advance(&mut self) {
        match &mut self.core {
            Core::Gba(link) if link.nodes().len() == 1 => link.nodes_mut()[0].run_frame(),
            Core::Gba(link) => link.run_frame(),
            Core::Gbc(link) => link.run_frame(),
            Core::Nds(link) if link.nodes().len() == 1 => link.nodes_mut()[0].run_frame(),
            Core::Nds(link) => link.run_frame(),
            Core::Ps1(console) => {
                if let Some(stop) = console.run_frame() {
                    // What it drew last would otherwise never be seen.
                    console.take_picture();
                    self.stopped = Some(missing(stop));
                }
            }
        }
    }

    /// Re-converts the current framebuffer to RGBA without running (after a state
    /// load or a colour-mode change).
    pub fn refresh_frame(&mut self) {
        if let Core::Ps1(console) = &self.core {
            let picture = console.picture();
            (self.width, self.height) = (picture.width as usize, picture.height as usize);
            self.rgba.resize(self.width * self.height * 4, 0);
        }
        convert(framebuffer(&self.core, self.view), &mut self.rgba, self.color_lut.as_deref());
    }

    /// Converts another console's picture into the side buffer (`side_ptr`), for
    /// showing partners' screens beside the player's own.
    pub fn render_side(&mut self, player: usize) {
        if self.side.len() != self.rgba.len() {
            self.side = vec![0; self.rgba.len()];
        }
        convert(framebuffer(&self.core, player), &mut self.side, self.color_lut.as_deref());
    }

    pub fn side_ptr(&self) -> *const u8 {
        self.side.as_ptr()
    }

    pub fn side_len(&self) -> usize {
        self.side.len()
    }

    /// 0 = raw colours, 1 = the LCD look of the game's console at `strength` (0.0-1.0).
    pub fn set_color_correction(&mut self, mode: u8, strength: f32) {
        let lcd = !matches!(self.core, Core::Nds(_) | Core::Ps1(_));
        self.color_lut = if mode == 1 && strength > 0.0 && self.is_color() && lcd {
            Some(match &self.core {
                Core::Gba(_) => pipit_gba::video::color::lcd_lut_with_strength(f64::from(strength)),
                Core::Gbc(_) => pipit_gbc::color::lcd_lut_with_strength(f64::from(strength)),
                Core::Nds(_) | Core::Ps1(_) => unreachable!("no LCD look"),
            })
        } else {
            None
        };
        self.refresh_frame();
    }

    /// Pointer to the RGBA frame inside WASM memory (`width` × `height` × 4).
    pub fn frame_ptr(&self) -> *const u8 {
        self.rgba.as_ptr()
    }

    pub fn frame_len(&self) -> usize {
        self.rgba.len()
    }

    /// Sets the keys held on this player's console (bit layout of `Keys`).
    pub fn set_keys(&mut self, keys: u32) {
        self.set_player_keys(self.local, keys);
    }

    /// Sets the keys held on any console of the link. For a DS the value may
    /// carry the pen too, as the web app packs it for play over a network:
    /// bit 30 says it does, bit 28 that the pen is down, bits 12–19 and 20–27
    /// where it is (x, y). For a PlayStation they are the pad's sixteen buttons in
    /// the console's own order: Select, L3, R3, Start, up, right, down, left, L2,
    /// R2, L1, R1, triangle, circle, cross, square.
    pub fn set_player_keys(&mut self, player: usize, keys: u32) {
        match &mut self.core {
            Core::Gba(link) => link.nodes_mut()[player].set_keys(Keys(keys as u16 & 0x3FF)),
            // The Game Boy's eight keys are the Advance's low byte.
            Core::Gbc(link) => link.nodes_mut()[player].set_keys(keys as u8),
            Core::Nds(link) => {
                let node = &mut link.nodes_mut()[player];
                node.set_keys(pipit_nds::Keys(keys as u16 & 0xFFF));
                if keys & PEN_INCLUDED != 0 {
                    let down = keys & PEN_DOWN != 0;
                    node.set_touch(down.then_some(((keys >> 12) as u8, (keys >> 20) as u8)));
                }
            }
            Core::Ps1(console) => console.set_keys(0, keys as u16),
        }
    }

    /// The pen on this player's DS's bottom screen (x 0–255, y 0–191); a
    /// negative coordinate lifts it.
    pub fn set_touch(&mut self, x: i32, y: i32) {
        if let Core::Nds(link) = &mut self.core {
            let touch = (x >= 0 && y >= 0).then(|| (x.min(255) as u8, y.min(191) as u8));
            link.nodes_mut()[self.local].set_touch(touch);
        }
    }

    /// What is in the GBA slot of every DS of the link: 0 nothing, 1 the
    /// Rumble Pak, 2 the GBA cartridge `rom` with its `save`.
    pub fn set_slot2(&mut self, kind: u8, rom: Option<Vec<u8>>, save: Option<Vec<u8>>) {
        let Core::Nds(link) = &mut self.core else { return };
        for node in link.nodes_mut() {
            let mut slot = match kind {
                1 => Slot2::rumble_pak(),
                2 => Slot2::cartridge(rom.clone().unwrap_or_default()),
                _ => Slot2::Empty,
            };
            if let Some(save) = &save {
                slot.load_save_data(save);
            }
            node.set_slot2(slot);
        }
    }

    /// The save memory of the GBA cartridge in this player's DS, if any.
    pub fn slot2_save_data(&self) -> Option<Vec<u8>> {
        match &self.core {
            Core::Nds(link) => link.nodes()[self.local].slot2_save_data().map(<[u8]>::to_vec),
            _ => None,
        }
    }

    pub fn take_slot2_save_dirty(&mut self) -> bool {
        match &mut self.core {
            Core::Nds(link) => link.nodes_mut()[self.local].take_slot2_save_dirty(),
            _ => false,
        }
    }

    /// Whether the Rumble Pak in this player's DS moved since the last call.
    pub fn take_rumble(&mut self) -> bool {
        match &mut self.core {
            Core::Nds(link) => link.nodes_mut()[self.local].take_rumble(),
            _ => false,
        }
    }

    /// Names the card's save chip (`eeprom4k` … `flash64m`) on every DS of
    /// the link, blank; false for a name it does not know.
    pub fn set_save_type(&mut self, name: &str) -> bool {
        let Core::Nds(link) = &mut self.core else { return false };
        let Some((kind, size)) = pipit_nds::backup::Kind::parse(name) else { return false };
        for node in link.nodes_mut() {
            node.set_save_type(kind, size);
        }
        true
    }

    /// This player's DS firmware image, with whatever the console wrote to it.
    pub fn firmware(&self) -> Option<Vec<u8>> {
        match &self.core {
            Core::Nds(link) => Some(link.nodes()[self.local].firmware().to_vec()),
            _ => None,
        }
    }

    pub fn take_firmware_dirty(&mut self) -> bool {
        match &mut self.core {
            Core::Nds(link) => link.nodes_mut()[self.local].take_firmware_dirty(),
            _ => false,
        }
    }

    /// Takes the viewed console's audio since the last call (interleaved stereo i16
    /// at 32768 Hz); the other consoles' is dropped so it does not pile up.
    pub fn drain_audio(&mut self) -> Vec<i16> {
        let view = self.view;
        let mut out = Vec::new();
        match &mut self.core {
            Core::Gba(link) => {
                for (i, node) in link.nodes_mut().iter_mut().enumerate() {
                    let samples = node.drain_audio();
                    if i == view {
                        out = samples;
                    }
                }
            }
            Core::Gbc(link) => {
                for (i, node) in link.nodes_mut().iter_mut().enumerate() {
                    let samples = node.drain_audio();
                    if i == view {
                        out = samples;
                    }
                }
            }
            Core::Nds(link) => {
                for (i, node) in link.nodes_mut().iter_mut().enumerate() {
                    let samples = node.drain_audio();
                    if i == view {
                        out = samples;
                    }
                }
            }
            // No sound yet.
            Core::Ps1(_) => {}
        }
        out
    }

    /// Shows (and plays) another console of the link.
    pub fn set_view(&mut self, player: usize) {
        self.view = player.min(self.players() - 1);
        self.refresh_frame();
    }

    /// Runs one frame without converting the picture or keeping the sound: for
    /// re-simulating after a rollback.
    pub fn run_frame_silent(&mut self) {
        self.set_unanswered_quiet(true);
        self.advance();
        self.set_unanswered_quiet(false);
        match &mut self.core {
            Core::Gba(link) => link.nodes_mut().iter_mut().for_each(|node| {
                node.drain_audio();
            }),
            Core::Gbc(link) => link.nodes_mut().iter_mut().for_each(|node| {
                node.drain_audio();
            }),
            Core::Nds(link) => link.nodes_mut().iter_mut().for_each(|node| {
                node.drain_audio();
            }),
            Core::Ps1(_) => {}
        }
    }

    /// This player's list of requests Pipit could not answer, as 32-bit words in
    /// WASM memory; `pipit_common::unanswered` describes the layout. It keeps its
    /// address for as long as this `Emulator` lives, so a caller can ask once and
    /// still read it after the core has crashed. Null for a PlayStation, which keeps
    /// no list yet.
    pub fn unanswered_ptr(&self) -> *const u32 {
        self.unanswered().map_or(std::ptr::null(), |list| list.words().as_ptr())
    }

    /// Length of that list in 32-bit words.
    pub fn unanswered_len(&self) -> usize {
        self.unanswered().map_or(0, |list| list.words().len())
    }

    fn unanswered(&self) -> Option<&Unanswered> {
        match &self.core {
            Core::Gba(link) => Some(link.nodes()[self.local].unanswered()),
            Core::Gbc(link) => Some(link.nodes()[self.local].unanswered()),
            Core::Nds(link) => Some(link.nodes()[self.local].unanswered()),
            Core::Ps1(_) => None,
        }
    }

    fn set_unanswered_quiet(&mut self, quiet: bool) {
        match &mut self.core {
            Core::Gba(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(quiet));
            }
            Core::Gbc(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(quiet));
            }
            Core::Nds(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(quiet));
            }
            Core::Ps1(_) => {}
        }
    }

    /// Serializes every console of the link, to roll back to later.
    pub fn save_link_state(&mut self) -> Vec<u8> {
        match &mut self.core {
            Core::Gba(link) => link.save_state(),
            Core::Gbc(link) => link.save_state(),
            Core::Nds(link) => link.save_state(),
            Core::Ps1(console) => console.save_state(),
        }
    }

    pub fn load_link_state(&mut self, data: &[u8]) -> Result<(), JsError> {
        match &mut self.core {
            Core::Gba(link) => link.load_state(data),
            Core::Gbc(link) => link.load_state(data),
            Core::Nds(link) => link.load_state(data),
            Core::Ps1(console) => console.load_state(data),
        }
        .map_err(|e| JsError::new(&e.to_string()))
    }

    pub fn save_data(&self) -> Option<Vec<u8>> {
        match &self.core {
            Core::Gba(link) => link.nodes()[self.local].save_data().map(<[u8]>::to_vec),
            Core::Gbc(link) => link.nodes()[self.local].save_data(),
            Core::Nds(link) => link.nodes()[self.local].save_data().map(<[u8]>::to_vec),
            // The memory card in the first slot.
            Core::Ps1(console) => console.save_data().map(<[u8]>::to_vec),
        }
    }

    /// False when the data was not put in (see `load_player_save_data`).
    pub fn load_save_data(&mut self, data: &[u8]) -> bool {
        self.load_player_save_data(self.local, data)
    }

    /// Restores another console's backup memory (a partner's save, on a link).
    /// False, with nothing changed, when it is for a PlayStation and has not the
    /// size of a memory card.
    pub fn load_player_save_data(&mut self, player: usize, data: &[u8]) -> bool {
        match &mut self.core {
            Core::Gba(link) => link.nodes_mut()[player].load_save_data(data),
            Core::Gbc(link) => link.nodes_mut()[player].load_save_data(data),
            Core::Nds(link) => link.nodes_mut()[player].load_save_data(data),
            Core::Ps1(console) => return console.load_save_data(data),
        }
        true
    }

    pub fn take_save_dirty(&mut self) -> bool {
        match &mut self.core {
            Core::Gba(link) => link.nodes_mut()[self.local].take_save_dirty(),
            Core::Gbc(link) => link.nodes_mut()[self.local].take_save_dirty(),
            Core::Nds(link) => link.nodes_mut()[self.local].take_save_dirty(),
            Core::Ps1(console) => console.take_save_dirty(),
        }
    }

    /// Serializes this player's console.
    pub fn save_state(&mut self) -> Vec<u8> {
        match &mut self.core {
            Core::Gba(link) => link.nodes()[self.local].save_state(),
            Core::Gbc(link) => link.nodes()[self.local].save_state(),
            Core::Nds(link) => link.nodes()[self.local].save_state(),
            Core::Ps1(console) => console.save_state(),
        }
    }

    /// Restores a state from `save_state`; throws when it does not belong to this game.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), JsError> {
        match &mut self.core {
            Core::Gba(link) => link.nodes_mut()[self.local].load_state(data),
            Core::Gbc(link) => link.nodes_mut()[self.local].load_state(data),
            Core::Nds(link) => link.nodes_mut()[self.local].load_state(data),
            Core::Ps1(console) => console.load_state(data),
        }
        .map_err(|e| JsError::new(&e.to_string()))?;
        // The state is of a program that ran; one that had stopped says so again.
        self.stopped = None;
        Ok(())
    }

    /// The requests a PlayStation's BIOS did not know, as text for a report. Empty
    /// for the other consoles.
    pub fn unknown_requests(&self) -> String {
        match &self.core {
            Core::Ps1(console) => console.unknown_requests().to_string(),
            _ => String::new(),
        }
    }

    /// How much the in-game link has done since the start: cable transfers,
    /// "data ready" wake-ups from the adapters, or wireless frames. Flat while a
    /// game's link is stuck.
    pub fn link_activity(&self) -> u32 {
        match &self.core {
            Core::Gba(link) => (link.transfers() + link.wakes()) as u32,
            Core::Gbc(link) => link.transfers() as u32,
            Core::Nds(link) => link.frames() as u32,
            Core::Ps1(_) => 0,
        }
    }

    /// A 32-bit digest of every console's state, to check that linked players agree.
    pub fn state_hash(&mut self) -> u32 {
        let h = match &mut self.core {
            Core::Gba(link) => link.state_hash(),
            Core::Gbc(link) => link.state_hash(),
            Core::Nds(link) => link.state_hash(),
            Core::Ps1(console) => console.state_hash(),
        };
        (h as u32) ^ ((h >> 32) as u32)
    }

    /// Sets every console's cartridge clock from a Unix timestamp in seconds.
    pub fn set_time(&mut self, unix_seconds: f64) {
        match &mut self.core {
            Core::Gba(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_time(unix_seconds as i64))
            }
            Core::Gbc(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_time(unix_seconds as i64))
            }
            Core::Nds(link) => {
                link.nodes_mut().iter_mut().for_each(|node| node.set_time(unix_seconds as i64))
            }
            // No clock a program could read.
            Core::Ps1(_) => {}
        }
    }

    pub fn title(&self) -> String {
        match &self.core {
            Core::Gba(link) => link.nodes()[self.local].title(),
            Core::Gbc(link) => link.nodes()[self.local].title(),
            Core::Nds(link) => link.nodes()[self.local].title().to_string(),
            // A program file names nothing.
            Core::Ps1(_) => String::new(),
        }
    }

    pub fn game_code(&self) -> String {
        match &self.core {
            Core::Gba(link) => link.nodes()[self.local].game_code(),
            Core::Gbc(link) => {
                if link.nodes()[self.local].is_color() { "GBC" } else { "GB" }.to_string()
            }
            Core::Nds(link) => link.nodes()[self.local].game_code().to_string(),
            Core::Ps1(_) => String::new(),
        }
    }
}

/// A DS firmware image (`image`, or Pipit's own when absent) with these user
/// settings written in: what games show as the player's name, favourite
/// colour (0–15), birthday and language (0 Japanese, 1 English, 2 French, 3
/// German, 4 Italian, 5 Spanish).
#[wasm_bindgen]
pub fn firmware_with_user(
    image: Option<Vec<u8>>,
    nickname: &str,
    color: u8,
    month: u8,
    day: u8,
    language: u8,
) -> Vec<u8> {
    let mut image = image.unwrap_or_else(pipit_nds::firmware::default_image);
    let user = pipit_nds::firmware::User {
        nickname: nickname.to_string(),
        color,
        birth_month: month,
        birth_day: day,
        language,
    };
    user.apply(&mut image);
    image
}

/// The user settings of a DS firmware image (Pipit's own when absent), tab-separated: nickname,
/// colour, birth month, birth day, language.
#[wasm_bindgen]
pub fn firmware_user(image: Option<Vec<u8>>) -> String {
    let u =
        pipit_nds::firmware::User::of(&image.unwrap_or_else(pipit_nds::firmware::default_image));
    let nickname: String = u.nickname.chars().filter(|c| *c != '\t').collect();
    format!("{nickname}\t{}\t{}\t{}\t{}", u.color, u.birth_month, u.birth_day, u.language)
}
