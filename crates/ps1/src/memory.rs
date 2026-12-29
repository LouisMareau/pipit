//! The memory map and what each access costs.

use crate::bios;
use crate::card::Card;
use crate::dma::Dma;
use crate::events::{self, Due};
use crate::exe::Program;
use crate::gpu::{Gpu, Vram};
use crate::irq::Irq;
use crate::placeholders::{self, Cop2};
use crate::requests::Requests;
use crate::sio::{Cards, Port};
use crate::standin::{self, Interrupts, Stop};
use crate::timers::Timers;
use crate::video::Video;
use pipit_common::snapshot;
use pipit_mips::{BusError, Cpu};
use serde::{Deserialize, Serialize};

// Sizes from psx-spx, "Memory Map" (docs/sources.md): 2048K of main RAM, 1K of
// scratchpad, 512K of BIOS ROM.
pub const RAM_SIZE: usize = 2 << 20;
pub const SCRATCHPAD_SIZE: usize = 1 << 10;
pub const ROM_SIZE: usize = 512 << 10;

/// RAM repeats up to here with the setting the console starts with (nugget
/// `bus-boundary`). Of the others only a second bank has an effect.
pub(crate) const RAM_WINDOW: u32 = 8 << 20;
/// The end of the second bank, where consoles have no memory.
const SECOND_BANK_END: u32 = 16 << 20;

/// Cycles beyond the instruction's own. The card for exact timing replaces this
/// table. Stores cost nothing, because the queue they wait in is not modelled.
mod cost {
    /// A load from RAM (psx-spx).
    pub const RAM: u64 = 6;
    /// **Placeholder:** a load from the ROM, the expansion ports or a device.
    pub const DEVICE: u64 = 6;
    /// **Placeholder:** the first word of an instruction fetch.
    pub const FETCH: u64 = 6;
    /// **Placeholder:** each further word of a cache fill.
    pub const FETCH_NEXT: u64 = 1;
}

/// The memory control registers at 1F801000h as start-up code leaves them (the
/// values of nugget `bus-boundary`, except the eighth, which its own start code
/// changes; that one is psx-spx's): the addresses of two expansion areas, then
/// timing and size of each device. They have no effect yet.
const MEMORY_CONTROL: [u32; 9] = [
    0x1F00_0000,
    0x1F80_2000,
    0x0013_243F,
    0x0000_3022,
    0x0013_243F,
    0x2009_31E1,
    0x0002_0843,
    0x0007_0777,
    0x0003_1125,
];
/// The RAM setting at 1F801060h: 2 MB, repeated to 8 MB (psx-spx).
const RAM_CONTROL: u32 = 0x0000_0B88;
/// With these set there are two banks of 8 MB (nugget `list-end-window`).
const SECOND_BANK: u32 = 0xF << 8;

/// Whose program is in the ROM, and so who answers a `break` with a number of
/// Pipit's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Bios {
    /// There is none, but the test scaffolding.
    #[default]
    None,
    /// Pipit's own, which calls into Rust.
    Pipit,
    /// The player's file. Nobody answers: such a `break` is an exception.
    Player,
}

/// Everything the processor reaches. The arrays never move: see [`crate::Ps1`].
#[derive(Serialize, Deserialize)]
pub struct Bus {
    #[serde(with = "snapshot::bytes_box")]
    pub ram: Box<[u8; RAM_SIZE]>,
    #[serde(with = "snapshot::bytes_box")]
    pub scratchpad: Box<[u8; SCRATCHPAD_SIZE]>,
    /// Not saved: a state is refused where the BIOS is another (`Ps1::program_id`).
    #[serde(skip, default = "placeholders::rom")]
    pub rom: Box<[u8; ROM_SIZE]>,
    /// Goes with the ROM.
    #[serde(skip)]
    pub(crate) bios: Bios,
    /// What the BIOS is to start. Goes with the ROM too.
    #[serde(skip)]
    pub(crate) program: Option<Program>,
    /// The player's BIOS has still to come to where programs begin. `program` is
    /// put in place then.
    pub(crate) program_due: bool,
    pub irq: Irq,
    pub dma: Dma<7>,
    pub timers: Timers<3>,
    pub video: Video,
    pub gpu: Gpu,
    pub vram: Vram,
    pub(crate) port: Port,
    pub(crate) cards: Cards,
    pub(crate) due: Due,
    pub(crate) memory_control: [u32; 9],
    pub(crate) ram_control: u32,
    pub(crate) cop2: Cop2,
    pub(crate) interrupts: Interrupts,
    /// Why the program stopped, if it did.
    pub(crate) stop: Option<Stop>,
    /// Printed and not yet taken. What was printed cannot be taken back, so it
    /// is not part of a state.
    #[serde(skip)]
    pub(crate) text: Vec<u8>,
    /// What the BIOS did not know. Not part of a state either.
    #[serde(skip)]
    pub(crate) unknown: Requests,
}

/// Zeros built on the heap: a large array on the stack is too much for WebAssembly.
pub(crate) fn zeroed<const N: usize>() -> Box<[u8; N]> {
    match vec![0; N].into_boxed_slice().try_into() {
        Ok(array) => array,
        Err(_) => unreachable!("the vector has N elements"),
    }
}

/// What an address belongs to, with the offset inside it.
#[derive(Clone, Copy)]
enum Area {
    Ram(usize),
    Scratchpad(usize),
    Rom(usize),
    /// 1F801000h-1F801FFFh, where something answers.
    Io(u32),
    /// The expansion ports, with nothing plugged in.
    Expansion,
}

impl Area {
    #[inline]
    fn of(addr: u32) -> Result<Self, BusError> {
        // The first 512 MB, seen again at 80000000h and A0000000h.
        if !matches!(addr >> 29, 0 | 4 | 5) {
            return Err(BusError);
        }
        let physical = addr & 0x1FFF_FFFF;
        if physical < RAM_WINDOW {
            return Ok(Self::Ram(physical as usize % RAM_SIZE));
        }
        // Which addresses answer was measured by nugget `bus-boundary` and is
        // expected by its `io-map`.
        match physical {
            0x1F00_0000..=0x1F07_FFFF | 0x1F80_2000..=0x1F80_20FF | 0x1FA0_0000..=0x1FA0_0003 => {
                Ok(Self::Expansion)
            }
            // Not through A0000000h.
            0x1F80_0000..=0x1F80_03FF if addr >> 29 != 5 => {
                Ok(Self::Scratchpad(physical as usize % SCRATCHPAD_SIZE))
            }
            0x1F80_1000..=0x1F80_1FFF => match physical & 0xFFF {
                offset @ (0x000..=0x023
                | 0x040..=0x063
                | 0x070..=0x077
                | 0x080..=0x13F
                | 0x800..=0x803
                | 0x810..=0x817
                | 0x820..=0x827
                | 0xC00..=0xFFF) => Ok(Self::Io(offset)),
                _ => Err(BusError),
            },
            0x1FC0_0000..=0x1FC7_FFFF => Ok(Self::Rom(physical as usize % ROM_SIZE)),
            _ => Err(BusError),
        }
    }
}

/// `width` bytes at `at`, the lowest first.
#[inline]
fn load(memory: &[u8], at: usize, width: u32) -> u32 {
    let bytes = &memory[at..at + width as usize];
    match *bytes {
        [a, b, c, d] => u32::from_le_bytes([a, b, c, d]),
        [a, b, c] => u32::from_le_bytes([a, b, c, 0]),
        [a, b] => u32::from_le_bytes([a, b, 0, 0]),
        _ => u32::from(bytes[0]),
    }
}

#[inline]
fn store(memory: &mut [u8], at: usize, width: u32, value: u32) {
    let width = width as usize;
    memory[at..at + width].copy_from_slice(&value.to_le_bytes()[..width]);
}

impl Bus {
    pub(crate) fn new() -> Self {
        let video = Video::default();
        let port = Port::default();
        let due = Due {
            video: video.next_event(),
            timers: u64::MAX,
            dma: u64::MAX,
            port: port.next_event(),
        };
        Self {
            ram: zeroed(),
            scratchpad: zeroed(),
            rom: placeholders::rom(),
            bios: Bios::None,
            program: None,
            program_due: false,
            irq: Irq::default(),
            dma: events::new_dma(),
            timers: Timers::default(),
            video,
            gpu: Gpu::default(),
            vram: Vram::default(),
            port,
            cards: [Some(Card::formatted()), None],
            due,
            memory_control: MEMORY_CONTROL,
            ram_control: RAM_CONTROL,
            cop2: Cop2::default(),
            interrupts: Interrupts::default(),
            stop: None,
            text: Vec::new(),
            unknown: Requests::default(),
        }
    }

    /// Takes over a saved bus, copying memory into the arrays already here.
    pub(crate) fn restore(&mut self, from: Bus) {
        // Named one by one, so that a new field cannot be forgotten.
        let Bus {
            ram,
            scratchpad,
            rom: _,
            bios: _,
            program: _,
            program_due,
            irq,
            dma,
            timers,
            video,
            gpu,
            vram,
            port,
            cards,
            due,
            memory_control,
            ram_control,
            cop2,
            interrupts,
            stop,
            text: _,
            unknown: _,
        } = from;
        self.program_due = program_due;
        self.ram.copy_from_slice(&ram[..]);
        self.scratchpad.copy_from_slice(&scratchpad[..]);
        self.irq = irq;
        self.dma = dma;
        self.timers = timers;
        self.video = video;
        self.gpu = gpu;
        self.vram.restore(&vram);
        self.port = port;
        for (now, saved) in self.cards.iter_mut().zip(cards) {
            *now = saved.map(|card| card.instead_of(now.as_ref()));
        }
        self.due = due;
        self.memory_control = memory_control;
        self.ram_control = ram_control;
        self.cop2 = cop2;
        self.interrupts = interrupts;
        self.stop = stop;
    }

    /// Rule: every write to RAM goes through here, by the processor, DMA and the
    /// loader alike. A translator will have to notice changed code in one place.
    #[inline]
    pub(crate) fn write_ram(&mut self, at: usize, width: u32, value: u32) {
        store(&mut self.ram[..], at, width, value);
    }

    /// A byte of RAM, scratchpad or ROM, without cost or side effects.
    pub fn peek(&self, addr: u32) -> Option<u8> {
        match Area::of(addr) {
            Ok(Area::Ram(at)) => Some(self.ram[at]),
            Ok(Area::Scratchpad(at)) => Some(self.scratchpad[at]),
            Ok(Area::Rom(at)) => Some(self.rom[at]),
            _ => None,
        }
    }

    pub fn peek_word(&self, addr: u32) -> Option<u32> {
        let mut bytes = [0; 4];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = self.peek(addr.wrapping_add(i as u32))?;
        }
        Some(u32::from_le_bytes(bytes))
    }

    /// The word at `at`, below `RAM_SIZE`.
    pub(crate) fn ram_word(&self, at: usize) -> u32 {
        load(&self.ram[..], at, 4)
    }

    pub(crate) fn has_second_bank(&self) -> bool {
        self.ram_control & SECOND_BANK == SECOND_BANK
    }

    /// An address nothing else answers: the second bank, if it is switched on, or
    /// nothing. What is read there is left over on the bus, all ones here.
    #[cold]
    fn beyond(&self, addr: u32) -> Result<(), BusError> {
        let bank = matches!(addr >> 29, 0 | 4 | 5) && addr & 0x1FFF_FFFF < SECOND_BANK_END;
        if bank && self.has_second_bank() {
            Ok(())
        } else {
            Err(BusError)
        }
    }

    /// Reads the word of a device at `offset`, a multiple of 4.
    fn read_io(&mut self, clock: u64, offset: u32) -> u32 {
        self.catch_up(clock);
        match offset {
            0x000..=0x023 => self.memory_control[offset as usize / 4],
            0x040..=0x04F => self.port.read(clock, offset - 0x040),
            0x060 => self.ram_control,
            0x070 | 0x074 => self.irq.read(offset == 0x074),
            0x080..=0x0FF => self.dma.read(offset - 0x080),
            0x100..=0x12F => self.read_timers(clock, offset - 0x100),
            0x810 | 0x814 => self.read_gpu(clock, offset == 0x814),
            _ => placeholders::read(offset),
        }
    }

    /// These registers take the whole word whatever the width of the store, moved
    /// up by the byte it starts at (psx-spx, "I/O Write Datasize"). The DMA counts
    /// and the controller port, whose registers are narrower, are the exceptions.
    fn write_io(&mut self, clock: &mut u64, offset: u32, width: u32, value: u32) {
        self.catch_up(*clock);
        let lane = 8 * (offset & 3);
        let offset = offset & !3;
        let word = value << lane;
        let written = u32::MAX >> (32 - 8 * width) << lane;
        match offset {
            0x000..=0x023 => self.memory_control[offset as usize / 4] = word,
            0x040..=0x04F => self.write_port(*clock, offset - 0x040, written, word),
            0x060 => self.ram_control = word,
            0x070 | 0x074 => self.irq.write(offset == 0x074, word),
            0x080..=0x0FF => {
                let offset = offset - 0x080;
                let word = if offset & 0xC == 4 && offset < 0x70 {
                    self.dma.read(offset) & !written | word & written
                } else {
                    word
                };
                self.write_dma(*clock, offset, word);
            }
            0x100..=0x12F => self.write_timers(*clock, offset - 0x100, word),
            0x810 | 0x814 => self.write_gpu(clock, offset == 0x814, word),
            _ => {}
        }
    }
}

impl pipit_mips::Bus for Bus {
    #[inline]
    fn read(&mut self, clock: &mut u64, addr: u32, width: u32) -> Result<u32, BusError> {
        let area = match Area::of(addr) {
            Ok(area) => area,
            Err(_) => {
                self.beyond(addr)?;
                *clock += cost::RAM;
                return Ok(u32::MAX);
            }
        };
        let (value, cycles) = match area {
            Area::Ram(at) => (load(&self.ram[..], at, width), cost::RAM),
            Area::Scratchpad(at) => (load(&self.scratchpad[..], at, width), 0),
            Area::Rom(at) => (load(&self.rom[..], at, width), cost::DEVICE),
            Area::Io(offset) => {
                (self.read_io(*clock, offset & !3) >> (8 * (offset & 3)), cost::DEVICE)
            }
            Area::Expansion => (u32::MAX, cost::DEVICE),
        };
        *clock += cycles;
        Ok(value)
    }

    #[inline]
    fn write(
        &mut self,
        clock: &mut u64,
        addr: u32,
        width: u32,
        value: u32,
    ) -> Result<(), BusError> {
        let Ok(area) = Area::of(addr) else {
            return self.beyond(addr);
        };
        match area {
            Area::Ram(at) => self.write_ram(at, width, value),
            Area::Scratchpad(at) => store(&mut self.scratchpad[..], at, width, value),
            Area::Io(offset) => self.write_io(clock, offset, width, value),
            Area::Rom(_) | Area::Expansion => {}
        }
        Ok(())
    }

    #[inline]
    fn fetch(
        &mut self,
        clock: &mut u64,
        addr: u32,
        want: u32,
        out: &mut [u32; 4],
    ) -> Result<u32, BusError> {
        // Only RAM fills more than the word asked for (nugget `rom_is_cached`).
        let count = match Area::of(addr)? {
            Area::Ram(at) => {
                for (i, word) in out.iter_mut().take(want as usize).enumerate() {
                    *word = load(&self.ram[..], at + 4 * i, 4);
                }
                want
            }
            Area::Rom(at) => {
                out[0] = load(&self.rom[..], at, 4);
                1
            }
            Area::Expansion => {
                out[0] = u32::MAX;
                1
            }
            Area::Scratchpad(_) | Area::Io(_) => return Err(BusError),
        };
        *clock += cost::FETCH + u64::from(count - 1) * cost::FETCH_NEXT;
        Ok(count)
    }

    #[inline]
    fn irq_line(&self) -> bool {
        self.irq.line()
    }

    #[inline]
    fn deadline(&self) -> u64 {
        // What was sent to be drawn is drawn before anything else happens.
        // A program that has stopped goes no further.
        if self.gpu.has_work() || self.stop.is_some() {
            0
        } else {
            self.first_event()
        }
    }

    fn breakpoint(&mut self, cpu: &mut Cpu, opcode: u32) -> bool {
        match self.bios {
            Bios::None => standin::call(cpu, self, opcode),
            Bios::Pipit => bios::call(cpu, self, opcode),
            Bios::Player => false,
        }
    }

    fn cop2_read(&mut self, _: &mut u64, reg: u32, control: bool) -> u32 {
        *self.cop2.register(reg, control)
    }

    fn cop2_write(&mut self, _: &mut u64, reg: u32, control: bool, value: u32) {
        *self.cop2.register(reg, control) = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pipit_mips::Bus as _;

    fn read(bus: &mut Bus, addr: u32, width: u32) -> Result<u32, BusError> {
        let mask = u32::MAX >> (32 - 8 * width);
        bus.read(&mut 0, addr, width).map(|v| v & mask)
    }

    #[test]
    fn ram_repeats_up_to_8_mb_in_three_regions() {
        let mut bus = Bus::new();
        bus.write(&mut 0, 0x0000_1234, 4, 0x1122_3344).unwrap();
        for addr in [0x1234, 0x20_1234, 0x60_1234, 0x8000_1234, 0xA040_1234] {
            assert_eq!(read(&mut bus, addr, 4), Ok(0x1122_3344), "{addr:08X}");
        }
        assert_eq!(read(&mut bus, 0x1235, 3), Ok(0x11_2233));
        for addr in [0x0080_0000, 0x2000_1234, 0x4000_1234, 0xC000_1234] {
            assert_eq!(read(&mut bus, addr, 4), Err(BusError), "{addr:08X}");
            assert_eq!(bus.write(&mut 0, addr, 4, 0), Err(BusError), "{addr:08X}");
        }
    }

    #[test]
    fn the_scratchpad_is_not_in_the_uncached_region_and_holds_no_code() {
        let mut bus = Bus::new();
        bus.write(&mut 0, 0x1F80_03FC, 4, 7).unwrap();
        assert_eq!(read(&mut bus, 0x9F80_03FC, 4), Ok(7));
        assert_eq!(read(&mut bus, 0xBF80_03FC, 4), Err(BusError));
        assert_eq!(read(&mut bus, 0x1F80_0400, 4), Err(BusError));
        assert_eq!(bus.fetch(&mut 0, 0x1F80_0000, 1, &mut [0; 4]), Err(BusError));
    }

    #[test]
    fn gaps_between_devices_are_bus_errors() {
        let mut bus = Bus::new();
        for addr in [
            0x1F80_1024,
            0x1F80_103C,
            0x1F80_1064,
            0x1F80_1078,
            0x1F80_1140,
            0x1F80_1804,
            0x1F80_1818,
            0x1F80_1828,
            0x1F80_2100,
            0x1F08_0000,
            0x1FA0_0004,
            0x1FC8_0000,
        ] {
            assert_eq!(read(&mut bus, addr, 4), Err(BusError), "{addr:08X}");
        }
        for addr in [0x1F80_1130, 0x1F80_1040, 0x1F80_1800, 0x1F80_1820, 0x1F80_1FFC] {
            assert_eq!(read(&mut bus, addr, 4), Ok(0), "{addr:08X}");
        }
        for addr in [0x1F00_0000, 0x1F07_FFFC, 0x1F80_2000, 0x1FA0_0000] {
            assert_eq!(read(&mut bus, addr, 4), Ok(u32::MAX), "{addr:08X}");
        }
        assert_eq!(read(&mut bus, 0x1F80_1814, 4), Ok(0x1480_2000), "graphics idle");
    }

    #[test]
    fn rom_cannot_be_written() {
        let mut bus = Bus::new();
        bus.write(&mut 0, 0xBFC0_0000, 4, 7).unwrap();
        assert_eq!(read(&mut bus, 0xBFC0_0000, 4), Ok(0));
    }

    #[test]
    fn a_narrow_store_writes_a_whole_register() {
        let mut bus = Bus::new();
        bus.write(&mut 0, 0x1F80_1074, 1, 0x0000_0765).unwrap();
        assert_eq!(read(&mut bus, 0x1F80_1074, 4), Ok(0x765));
        bus.write(&mut 0, 0x1F80_1000, 2, 0x1F12_3456).unwrap();
        assert_eq!(read(&mut bus, 0x1F80_1000, 4), Ok(0x1F12_3456));
        assert_eq!(read(&mut bus, 0x1F80_1002, 2), Ok(0x1F12));
        // A DMA count takes only the bytes stored.
        bus.write(&mut 0, 0x1F80_1084, 4, 0x1111_1111).unwrap();
        bus.write(&mut 0, 0x1F80_1086, 2, 0xAAAA_2222).unwrap();
        assert_eq!(read(&mut bus, 0x1F80_1084, 4), Ok(0x2222_1111));
    }

    /// PSF-3002 to PSF-3006, by the widths programs use.
    #[test]
    fn a_store_to_the_controller_port_writes_only_the_register_it_names() {
        let mut bus = Bus::new();
        let registers = [(0x1F80_104E, 0x88), (0x1F80_1048, 0x0D), (0x1F80_104A, 0x1003)];
        for (addr, value) in registers {
            bus.write(&mut 0, addr, 2, value).unwrap();
        }
        for (addr, value) in registers {
            assert_eq!(read(&mut bus, addr, 2), Ok(value), "{addr:08X}");
        }
        bus.write(&mut 0, 0x1F80_1040, 1, 0xFFFF_FF01).unwrap();
        // The interrupt, 1500 cycles later, and the answer.
        assert_eq!(bus.read(&mut 1499, 0x1F80_1070, 4), Ok(0));
        let mut clock = 1500;
        assert_eq!(bus.read(&mut clock, 0x1F80_1070, 4), Ok(1 << 7));
        assert_eq!(bus.read(&mut clock, 0x1F80_1040, 1), Ok(0xFF));
        assert_eq!(bus.read(&mut clock, 0x1F80_1044, 4).unwrap() & 2, 0, "it was taken");
    }

    #[test]
    fn dma_channel_6_writes_a_list_downwards() {
        let mut bus = Bus::new();
        let mut clock = 0;
        for (addr, value) in [
            (0x1F80_10F0, 1 << 27),
            (0x1F80_10E0, 0x1008),
            (0x1F80_10E4, 3),
            (0x1F80_10E8, 0x1100_0002),
        ] {
            bus.write(&mut clock, addr, 4, value).unwrap();
        }
        assert_eq!(clock, 0, "it waits for the end of the instruction");
        bus.run_events(&mut clock, &mut crate::Software);
        let words = [0x0FFC, 0x1000, 0x1004, 0x1008, 0x100C].map(|a| bus.peek_word(a).unwrap());
        assert_eq!(words, [0, 0x00FF_FFFF, 0x1000, 0x1004, 0]);
        assert_eq!(clock, 3);
    }

    #[test]
    fn only_ram_fills_more_than_one_word() {
        let mut bus = Bus::new();
        let mut out = [0; 4];
        assert_eq!(bus.fetch(&mut 0, 0x8000_0000, 4, &mut out), Ok(4));
        assert_eq!(bus.fetch(&mut 0, 0x9FC1_0000, 4, &mut out), Ok(1));
        assert_eq!(out[0], 0x03E0_0008);
        assert_eq!(bus.fetch(&mut 0, 0x1F80_1000, 1, &mut out), Err(BusError));
    }
}
