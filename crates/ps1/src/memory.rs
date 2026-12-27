//! The memory map and what each access costs.

use crate::dma::{ClearList, Dma, LIST_END};
use crate::irq::Irq;
use crate::placeholders::{self, Cop2};
use crate::standin::{self, Stop};
use pipit_common::snapshot;
use pipit_mips::{BusError, Cpu};
use serde::{Deserialize, Serialize};

pub const RAM_SIZE: usize = 2 << 20;
pub const SCRATCHPAD_SIZE: usize = 1 << 10;
pub const ROM_SIZE: usize = 512 << 10;

/// RAM repeats up to here with the setting the console starts with (nugget
/// `bus-boundary`). Changing that setting has no effect yet.
const RAM_WINDOW: u32 = 8 << 20;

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
    /// DMA channel 6, for each word (psx-spx).
    pub const DMA_WORD: u64 = 1;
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

/// Everything the processor reaches. The arrays never move: see [`crate::Ps1`].
#[derive(Serialize, Deserialize)]
pub struct Bus {
    #[serde(with = "snapshot::bytes_box")]
    pub ram: Box<[u8; RAM_SIZE]>,
    #[serde(with = "snapshot::bytes_box")]
    pub scratchpad: Box<[u8; SCRATCHPAD_SIZE]>,
    /// The same in every console, so it is not saved.
    #[serde(skip, default = "placeholders::rom")]
    pub rom: Box<[u8; ROM_SIZE]>,
    pub irq: Irq,
    pub dma: Dma,
    pub(crate) memory_control: [u32; 9],
    pub(crate) ram_control: u32,
    pub(crate) cop2: Cop2,
    /// Why the program stopped, if it did.
    pub(crate) stop: Option<Stop>,
    /// Printed and not yet taken. What was printed cannot be taken back, so it
    /// is not part of a state.
    #[serde(skip)]
    pub(crate) text: Vec<u8>,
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
        Self {
            ram: zeroed(),
            scratchpad: zeroed(),
            rom: placeholders::rom(),
            irq: Irq::default(),
            dma: Dma::default(),
            memory_control: MEMORY_CONTROL,
            ram_control: RAM_CONTROL,
            cop2: Cop2::default(),
            stop: None,
            text: Vec::new(),
        }
    }

    /// Takes over a saved bus, copying memory into the arrays already here.
    pub(crate) fn restore(&mut self, from: Bus) {
        // Named one by one, so that a new field cannot be forgotten.
        let Bus {
            ram,
            scratchpad,
            rom: _,
            irq,
            dma,
            memory_control,
            ram_control,
            cop2,
            stop,
            text: _,
        } = from;
        self.ram.copy_from_slice(&ram[..]);
        self.scratchpad.copy_from_slice(&scratchpad[..]);
        self.irq = irq;
        self.dma = dma;
        self.memory_control = memory_control;
        self.ram_control = ram_control;
        self.cop2 = cop2;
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

    /// Reads the word of a device at `offset`, a multiple of 4.
    fn read_io(&self, offset: u32) -> u32 {
        match offset {
            0x000..=0x023 => self.memory_control[offset as usize / 4],
            0x060 => self.ram_control,
            0x070 | 0x074 => self.irq.read(offset == 0x074),
            0x080..=0x0FF => self.dma.read(offset - 0x080),
            _ => placeholders::read(offset),
        }
    }

    /// These registers take the whole word whatever the width of the store, moved
    /// up by the byte it starts at (psx-spx, "I/O Write Datasize"). The DMA counts
    /// are the exception.
    fn write_io(&mut self, clock: &mut u64, offset: u32, width: u32, value: u32) {
        let lane = 8 * (offset & 3);
        let offset = offset & !3;
        let word = value << lane;
        match offset {
            0x000..=0x023 => self.memory_control[offset as usize / 4] = word,
            0x060 => self.ram_control = word,
            0x070 | 0x074 => self.irq.write(offset == 0x074, word),
            0x080..=0x0FF => {
                let offset = offset - 0x080;
                let word = if offset & 0xC == 4 && offset < 0x70 {
                    let written = u32::MAX >> (32 - 8 * width) << lane;
                    self.dma.read(offset) & !written | word & written
                } else {
                    word
                };
                if let Some(list) = self.dma.write(offset, word) {
                    self.clear_list(clock, &list);
                }
            }
            _ => {}
        }
    }

    /// DMA channel 6: each word holds the address of the one below it, and the
    /// last one ends the list.
    fn clear_list(&mut self, clock: &mut u64, list: &ClearList) {
        let mut address = list.address;
        for left in (0..list.words).rev() {
            let below = address.wrapping_sub(4) & 0x00FF_FFFC;
            // Beyond the RAM area nothing is written (psx-spx).
            if address < RAM_WINDOW {
                let value = if left == 0 { LIST_END } else { below };
                self.write_ram(address as usize % RAM_SIZE, 4, value);
            }
            address = below;
        }
        *clock += u64::from(list.words) * cost::DMA_WORD;
    }
}

impl pipit_mips::Bus for Bus {
    #[inline]
    fn read(&mut self, clock: &mut u64, addr: u32, width: u32) -> Result<u32, BusError> {
        let (value, cycles) = match Area::of(addr)? {
            Area::Ram(at) => (load(&self.ram[..], at, width), cost::RAM),
            Area::Scratchpad(at) => (load(&self.scratchpad[..], at, width), 0),
            Area::Rom(at) => (load(&self.rom[..], at, width), cost::DEVICE),
            Area::Io(offset) => (self.read_io(offset & !3) >> (8 * (offset & 3)), cost::DEVICE),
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
        match Area::of(addr)? {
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

    fn breakpoint(&mut self, cpu: &mut Cpu, opcode: u32) -> bool {
        standin::call(cpu, self, opcode)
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
        assert_eq!(read(&mut bus, 0x1F80_1814, 4), Ok(0x1C00_0000), "graphics ready");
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
