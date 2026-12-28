//! One console of any kind, for the commands that work on all. The file's
//! extension decides: `.gb` and `.gbc` are Game Boy games, `.nds` DS games,
//! the rest Game Boy Advance.

use std::path::Path;

use pipit_common::unanswered::{kind, Unanswered};
use pipit_gba::{Gba, Keys};
use pipit_gbc::Gbc;
use pipit_nds::Nds;

#[allow(clippy::large_enum_variant)]
pub enum Machine {
    Gba(Gba),
    Gbc(Gbc),
    Nds(Box<Nds>),
}

impl Machine {
    pub fn open(
        path: &Path,
        rom: Vec<u8>,
        bios: Option<Vec<u8>>,
        firmware: Option<Vec<u8>>,
    ) -> Self {
        if is_game_boy(path) {
            Machine::Gbc(Gbc::new(rom))
        } else if is_ds(path) {
            Machine::Nds(Box::new(Nds::new(rom, None, None, firmware)))
        } else {
            Machine::Gba(Gba::new(rom, bios))
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Machine::Gba(g) => Self::describe_gba(g),
            Machine::Gbc(g) => Self::describe_gbc(g),
            Machine::Nds(n) => Self::describe_nds(n),
        }
    }

    fn describe_nds(n: &Nds) -> String {
        format!(
            "{} [{}] ARM9 {:X}h bytes at {:08X} (entry {:08X}), ARM7 {:X}h bytes at {:08X} (entry {:08X})",
            n.title(),
            n.game_code(),
            n.bus.cart.arm9.size,
            n.bus.cart.arm9.ram_address,
            n.bus.cart.arm9.entry,
            n.bus.cart.arm7.size,
            n.bus.cart.arm7.ram_address,
            n.bus.cart.arm7.entry,
        )
    }

    fn describe_gba(g: &Gba) -> String {
        format!("{} [{}] save: {:?}", g.title(), g.game_code(), g.bus.cart.save_type())
    }

    fn describe_gbc(g: &Gbc) -> String {
        format!(
            "{} [{}] mapper: {:?}",
            g.title(),
            if g.is_color() { "GBC" } else { "GB" },
            g.bus.cart.mbc()
        )
    }

    pub fn run_frame(&mut self) {
        match self {
            Machine::Gba(g) => g.run_frame(),
            Machine::Gbc(g) => g.run_frame(),
            Machine::Nds(n) => n.run_frame(),
        }
    }

    pub fn step(&mut self) {
        match self {
            Machine::Gba(g) => g.step(),
            Machine::Gbc(g) => g.step(),
            Machine::Nds(n) => n.step(),
        }
    }

    /// The audio produced since the last call: interleaved stereo i16 at 32768 Hz.
    pub fn drain_audio(&mut self) -> Vec<i16> {
        match self {
            Machine::Gba(g) => g.drain_audio(),
            Machine::Gbc(g) => g.drain_audio(),
            Machine::Nds(n) => n.drain_audio(),
        }
    }

    /// One instruction of the DS's ARM7 (the only machine with a second CPU).
    pub fn step7(&mut self) {
        match self {
            Machine::Nds(n) => n.step7(),
            _ => self.step(),
        }
    }

    pub fn set_keys(&mut self, keys: Keys) {
        match self {
            Machine::Gba(g) => g.set_keys(keys),
            // The Game Boy's eight keys are the Advance's low byte.
            Machine::Gbc(g) => g.set_keys(keys.0 as u8),
            // The DS adds X and Y above the Advance's ten.
            Machine::Nds(n) => n.set_keys(pipit_nds::Keys(keys.0)),
        }
    }

    pub fn framebuffer(&self) -> &[u32] {
        match self {
            Machine::Gba(g) => g.framebuffer(),
            Machine::Gbc(g) => g.framebuffer(),
            Machine::Nds(n) => n.framebuffer(),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            Machine::Gba(_) => (pipit_gba::SCREEN_WIDTH as u32, pipit_gba::SCREEN_HEIGHT as u32),
            Machine::Gbc(_) => (pipit_gbc::SCREEN_WIDTH as u32, pipit_gbc::SCREEN_HEIGHT as u32),
            Machine::Nds(_) => {
                (pipit_nds::SCREEN_WIDTH as u32, pipit_nds::SCREEN_HEIGHT as u32 * 2)
            }
        }
    }

    pub fn load_save_data(&mut self, data: &[u8]) {
        match self {
            Machine::Gba(g) => g.load_save_data(data),
            Machine::Gbc(g) => g.load_save_data(data),
            Machine::Nds(n) => n.load_save_data(data),
        }
    }

    pub fn save_data(&self) -> Option<Vec<u8>> {
        match self {
            Machine::Gba(g) => g.save_data().map(<[u8]>::to_vec),
            Machine::Gbc(g) => g.save_data(),
            Machine::Nds(n) => n.save_data().map(<[u8]>::to_vec),
        }
    }

    /// The pen on the DS's bottom screen, or lifted; nothing on other machines.
    pub fn set_touch(&mut self, touch: Option<(u8, u8)>) {
        if let Machine::Nds(n) = self {
            n.set_touch(touch);
        }
    }

    /// What is in the DS's GBA slot; nothing on other machines.
    pub fn set_slot2(&mut self, slot2: pipit_nds::Slot2) {
        if let Machine::Nds(n) = self {
            n.set_slot2(slot2);
        }
    }

    /// The save memory of the GBA cartridge in the DS's slot, if any.
    pub fn slot2_save_data(&self) -> Option<&[u8]> {
        match self {
            Machine::Nds(n) => n.slot2_save_data(),
            _ => None,
        }
    }

    /// Whether the DS's Rumble Pak moved since the last call.
    pub fn take_rumble(&mut self) -> bool {
        match self {
            Machine::Nds(n) => n.take_rumble(),
            _ => false,
        }
    }

    /// Names the DS card's save chip; nothing on other machines.
    pub fn set_save_type(&mut self, kind: pipit_nds::backup::Kind, size: usize) {
        if let Machine::Nds(n) = self {
            n.set_save_type(kind, size);
        }
    }

    /// The DS firmware image; empty on other machines.
    pub fn firmware(&self) -> &[u8] {
        match self {
            Machine::Nds(n) => n.firmware(),
            _ => &[],
        }
    }

    pub fn take_firmware_dirty(&mut self) -> bool {
        match self {
            Machine::Nds(n) => n.take_firmware_dirty(),
            _ => false,
        }
    }

    pub fn peek(&mut self, addr: u32) -> u8 {
        match self {
            Machine::Gba(g) => g.bus.load8(addr),
            Machine::Gbc(g) => g.bus.peek(addr as u16),
            Machine::Nds(n) => {
                let time = n.bus.time;
                let value = n.bus.read9_8(addr, true);
                n.bus.time = time;
                value
            }
        }
    }

    /// A byte as the DS's ARM7 sees it (other machines have one view only).
    pub fn peek7(&mut self, addr: u32) -> u8 {
        match self {
            Machine::Nds(n) => {
                let time = n.bus.time;
                let value = n.bus.read7_8(addr, true);
                n.bus.time = time;
                value
            }
            _ => self.peek(addr),
        }
    }

    pub fn instructions(&self) -> u64 {
        match self {
            Machine::Gba(g) => g.cpu.instructions,
            Machine::Gbc(g) => g.cpu.instructions,
            Machine::Nds(n) => n.instructions(),
        }
    }

    /// What the game asked for that Pipit could not answer, one line each; empty
    /// when there was nothing.
    pub fn unanswered(&self) -> Vec<String> {
        match self {
            Machine::Gba(g) => describe_unanswered(g.unanswered(), &[]),
            Machine::Gbc(g) => describe_unanswered(g.unanswered(), &[]),
            Machine::Nds(n) => describe_unanswered(n.unanswered(), &[" (ARM9)", " (ARM7)"]),
        }
    }

    /// The CPU's registers, for `--regs`.
    pub fn registers(&self) -> String {
        match self {
            Machine::Gba(g) => {
                let mut out = String::new();
                for (i, v) in g.cpu.regs.iter().enumerate() {
                    out.push_str(&format!("r{i:<2}={v:08X} "));
                    if i % 4 == 3 {
                        out.push('\n');
                    }
                }
                out + &format!(
                    "cpsr={:08X} pc={:08X} cycles={}",
                    g.cpu.cpsr,
                    g.cpu.pc(),
                    g.bus.scheduler.now()
                )
            }
            Machine::Gbc(g) => format!(
                "AF={:04X} BC={:04X} DE={:04X} HL={:04X} SP={:04X} PC={:04X} IME={} cycles={}",
                g.cpu.af(),
                g.cpu.bc(),
                g.cpu.de(),
                g.cpu.hl(),
                g.cpu.sp,
                g.cpu.pc,
                u8::from(g.cpu.ime),
                g.bus.cycles
            ),
            Machine::Nds(n) => {
                let mut out = String::new();
                for (name, cpu) in [("ARM9", &n.arm9), ("ARM7", &n.arm7)] {
                    out.push_str(&format!("{name}:\n"));
                    for (i, v) in cpu.regs.iter().enumerate() {
                        out.push_str(&format!("r{i:<2}={v:08X} "));
                        if i % 4 == 3 {
                            out.push('\n');
                        }
                    }
                    out.push_str(&format!("cpsr={:08X} pc={:08X}\n", cpu.cpsr, cpu.pc()));
                }
                out + &format!("cycles={}", n.bus.scheduler.now())
            }
        }
    }

    /// `trace_line` for the DS's ARM7.
    pub fn trace_line7(&mut self) -> String {
        match self {
            Machine::Nds(n) => {
                let r = &n.arm7.regs;
                format!(
                    "ARM7 {:08X} {:08X} [{}] r0={:08X} r1={:08X} r2={:08X} r3={:08X} r12={:08X} sp={:08X} lr={:08X} cpsr={:08X}",
                    n.arm7.pc(),
                    n.arm7.next_opcode(),
                    if n.arm7.is_thumb() { "T" } else { "A" },
                    r[0], r[1], r[2], r[3], r[12], r[13], r[14], n.arm7.cpsr
                )
            }
            _ => self.trace_line(),
        }
    }

    /// One line per instruction about to run, for `--trace`.
    pub fn trace_line(&mut self) -> String {
        match self {
            Machine::Gba(g) => {
                let r = &g.cpu.regs;
                format!(
                    "{:08X} {:08X} [{}] r0={:08X} r1={:08X} r2={:08X} r3={:08X} r12={:08X} sp={:08X} lr={:08X} cpsr={:08X}",
                    g.cpu.pc(),
                    g.cpu.next_opcode(),
                    if g.cpu.is_thumb() { "T" } else { "A" },
                    r[0], r[1], r[2], r[3], r[12], r[13], r[14], g.cpu.cpsr
                )
            }
            Machine::Gbc(g) => format!(
                "{:04X} {:02X} AF={:04X} BC={:04X} DE={:04X} HL={:04X} SP={:04X}",
                g.cpu.pc,
                g.bus.peek(g.cpu.pc),
                g.cpu.af(),
                g.cpu.bc(),
                g.cpu.de(),
                g.cpu.hl(),
                g.cpu.sp
            ),
            Machine::Nds(n) => {
                let r = &n.arm9.regs;
                format!(
                    "{:08X} {:08X} [{}] r0={:08X} r1={:08X} r2={:08X} r3={:08X} r12={:08X} sp={:08X} lr={:08X} cpsr={:08X} | ARM7 {:08X}",
                    n.arm9.pc(),
                    n.arm9.next_opcode(),
                    if n.arm9.is_thumb() { "T" } else { "A" },
                    r[0], r[1], r[2], r[3], r[12], r[13], r[14], n.arm9.cpsr, n.arm7.pc()
                )
            }
        }
    }
}

/// `units` names the processors of a console that has several.
fn describe_unanswered(list: &Unanswered, units: &[&str]) -> Vec<String> {
    let mut lines: Vec<String> = list
        .entries()
        .map(|e| {
            let (unit, count) = (units.get(usize::from(e.unit)).unwrap_or(&""), e.count);
            let name = match e.kind {
                // These never have a number.
                kind::UNDEFINED_ARM => return format!("undefined-arm{unit} x{count}"),
                kind::UNDEFINED_THUMB => return format!("undefined-thumb{unit} x{count}"),
                kind::ILLEGAL_INSTRUCTION => return format!("illegal-instruction{unit} x{count}"),
                kind::BIOS_CALL => "bios-call",
                kind::CARTRIDGE => "cartridge",
                kind::REGISTER => "register",
                kind::SAVE_COMMAND => "save-command",
                kind::CARD_COMMAND => "card-command",
                kind::FIRMWARE_COMMAND => "firmware-command",
                kind::COMMAND_3D => "3d-command",
                kind::MICROPHONE => "microphone",
                other => return format!("kind-{other} 0x{:02X}{unit} x{count}", e.number),
            };
            format!("{name} 0x{:02X}{unit} x{count}", e.number)
        })
        .collect();
    if list.more() > 0 {
        lines.push(format!("({} more did not fit the record)", list.more()));
    }
    lines
}

pub fn is_ds(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
        Some("nds")
    )
}

/// Consoles on a link cable, of either kind.
#[allow(clippy::large_enum_variant)]
pub enum AnyLink {
    Gba(pipit_gba::Link),
    Gbc(pipit_gbc::Link),
    Nds(pipit_nds::Link),
}

impl AnyLink {
    /// Joins the consoles; every ROM must be for the same kind of console.
    pub fn open(
        paths: &[std::path::PathBuf],
        roms: Vec<Vec<u8>>,
        bios: Option<Vec<u8>>,
        wireless: bool,
    ) -> anyhow::Result<Self> {
        let kinds = paths.iter().map(|p| (is_game_boy(p), is_ds(p))).collect::<Vec<_>>();
        anyhow::ensure!(kinds.iter().all(|&k| k == kinds[0]), "mixed kinds of console");
        if kinds[0].1 {
            anyhow::ensure!(!wireless, "DS consoles are wireless already");
            anyhow::ensure!(
                roms.len() <= pipit_nds::link::MAX_NODES,
                "at most sixteen DS consoles"
            );
            let nodes = roms.into_iter().map(|rom| Nds::new(rom, None, None, None)).collect();
            Ok(AnyLink::Nds(pipit_nds::Link::new(nodes)))
        } else if kinds[0].0 {
            anyhow::ensure!(roms.len() == 2, "a Game Boy link cable joins exactly two consoles");
            anyhow::ensure!(!wireless, "Game Boy games have no Wireless Adapter");
            Ok(AnyLink::Gbc(pipit_gbc::Link::new(roms.into_iter().map(Gbc::new).collect())))
        } else {
            anyhow::ensure!(roms.len() <= 4, "a link cable joins at most four consoles");
            let nodes = roms.into_iter().map(|rom| Gba::new(rom, bios.clone())).collect();
            Ok(AnyLink::Gba(if wireless {
                pipit_gba::Link::wireless(nodes)
            } else {
                pipit_gba::Link::new(nodes)
            }))
        }
    }

    /// A byte of a console's memory, as the CPU would read it.
    pub fn peek(&mut self, player: usize, addr: u32) -> u8 {
        match self {
            AnyLink::Gba(link) => link.nodes_mut()[player].bus.load8(addr),
            AnyLink::Gbc(link) => link.nodes_mut()[player].bus.peek(addr as u16),
            AnyLink::Nds(link) => {
                let n = &mut link.nodes_mut()[player];
                let time = n.bus.time;
                let value = n.bus.read9_8(addr, true);
                n.bus.time = time;
                value
            }
        }
    }

    /// Records Wireless Adapter traffic (GBA) or the frames on the air (DS).
    pub fn set_trace_rfu(&mut self, on: bool) {
        match self {
            AnyLink::Gba(link) => link.set_trace(on),
            AnyLink::Nds(link) => link.set_trace(on),
            AnyLink::Gbc(_) => {}
        }
    }

    pub fn take_rfu_log(&mut self) -> Vec<String> {
        match self {
            AnyLink::Gba(link) => link.take_log(),
            AnyLink::Nds(link) => link.take_log(),
            AnyLink::Gbc(_) => Vec::new(),
        }
    }

    pub fn players(&self) -> usize {
        match self {
            AnyLink::Gba(link) => link.nodes().len(),
            AnyLink::Gbc(link) => link.nodes().len(),
            AnyLink::Nds(link) => link.nodes().len(),
        }
    }

    pub fn describe(&self, player: usize) -> String {
        match self {
            AnyLink::Gba(link) => Machine::describe_gba(&link.nodes()[player]),
            AnyLink::Gbc(link) => Machine::describe_gbc(&link.nodes()[player]),
            AnyLink::Nds(link) => Machine::describe_nds(&link.nodes()[player]),
        }
    }

    pub fn run_frame(&mut self) {
        match self {
            AnyLink::Gba(link) => link.run_frame(),
            AnyLink::Gbc(link) => link.run_frame(),
            AnyLink::Nds(link) => link.run_frame(),
        }
    }

    pub fn set_keys(&mut self, player: usize, keys: Keys) {
        match self {
            AnyLink::Gba(link) => link.nodes_mut()[player].set_keys(keys),
            AnyLink::Gbc(link) => link.nodes_mut()[player].set_keys(keys.0 as u8),
            AnyLink::Nds(link) => link.nodes_mut()[player].set_keys(pipit_nds::Keys(keys.0)),
        }
    }

    pub fn framebuffer(&self, player: usize) -> &[u32] {
        match self {
            AnyLink::Gba(link) => link.nodes()[player].framebuffer(),
            AnyLink::Gbc(link) => link.nodes()[player].framebuffer(),
            AnyLink::Nds(link) => link.nodes()[player].framebuffer(),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            AnyLink::Gba(_) => (pipit_gba::SCREEN_WIDTH as u32, pipit_gba::SCREEN_HEIGHT as u32),
            AnyLink::Gbc(_) => (pipit_gbc::SCREEN_WIDTH as u32, pipit_gbc::SCREEN_HEIGHT as u32),
            AnyLink::Nds(_) => {
                (pipit_nds::SCREEN_WIDTH as u32, pipit_nds::SCREEN_HEIGHT as u32 * 2)
            }
        }
    }

    pub fn load_save_data(&mut self, player: usize, data: &[u8]) {
        match self {
            AnyLink::Gba(link) => link.nodes_mut()[player].load_save_data(data),
            AnyLink::Gbc(link) => link.nodes_mut()[player].load_save_data(data),
            AnyLink::Nds(link) => link.nodes_mut()[player].load_save_data(data),
        }
    }

    pub fn save_data(&self, player: usize) -> Option<Vec<u8>> {
        match self {
            AnyLink::Gba(link) => link.nodes()[player].save_data().map(<[u8]>::to_vec),
            AnyLink::Gbc(link) => link.nodes()[player].save_data(),
            AnyLink::Nds(link) => link.nodes()[player].save_data().map(<[u8]>::to_vec),
        }
    }

    pub fn transfers(&self) -> u64 {
        match self {
            AnyLink::Gba(link) => link.transfers(),
            AnyLink::Gbc(link) => link.transfers(),
            AnyLink::Nds(link) => link.frames(),
        }
    }

    pub fn save_state(&self) -> Vec<u8> {
        match self {
            AnyLink::Gba(link) => link.save_state(),
            AnyLink::Gbc(link) => link.save_state(),
            AnyLink::Nds(link) => link.save_state(),
        }
    }

    pub fn load_state(&mut self, data: &[u8]) -> anyhow::Result<()> {
        match self {
            AnyLink::Gba(link) => link.load_state(data),
            AnyLink::Gbc(link) => link.load_state(data),
            AnyLink::Nds(link) => link.load_state(data),
        }
        .map_err(|e| anyhow::anyhow!("{e}"))
    }

    /// A digest of every console's state.
    pub fn state_hash(&self) -> u64 {
        match self {
            AnyLink::Gba(link) => link.state_hash(),
            AnyLink::Gbc(link) => link.state_hash(),
            AnyLink::Nds(link) => link.state_hash(),
        }
    }

    /// Each transfer completed since the last call, as the word from each console.
    pub fn take_transfers(&mut self) -> Vec<Vec<u16>> {
        match self {
            AnyLink::Gba(link) => link.take_transfers().into_iter().map(|w| w.to_vec()).collect(),
            AnyLink::Gbc(link) => {
                link.take_transfers().into_iter().map(|b| b.map(u16::from).to_vec()).collect()
            }
            AnyLink::Nds(_) => Vec::new(),
        }
    }
}

pub fn is_game_boy(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
        Some("gb" | "gbc")
    )
}
