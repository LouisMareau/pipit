//! The DMA controller. How many channels there are is a parameter, and what is at
//! the other end of each comes through [`Host`], so nothing here names a device.
//!
//! A transfer runs in slices: a whole burst, one window of a chopped burst, one
//! block, or one node of a list. The processor stands still for a slice and runs
//! at least one instruction before the next. (On a console it goes on from its
//! cache meanwhile.)
//!
//! The rules are psx-spx's, corrected by what nugget's DMA tests (`edges`,
//! `ram-edge`, `priority`, `arbitration`) measured on consoles.

use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

/// What a controller is connected to.
pub trait Host {
    /// The device asks for a transfer.
    fn ready(&self, channel: usize) -> bool;
    /// Hands a word from memory to the device at `clock`, which moves on if the
    /// device makes the transfer wait.
    fn give(&mut self, channel: usize, clock: &mut u64, word: u32);
    /// Takes a word from the device, `None` if there is nothing to write. For the
    /// channel that clears a list, `below` is the address of the next word, or
    /// the end marker.
    fn take(&mut self, channel: usize, below: u32) -> Option<u32>;
    /// The cycles a slice of `words` takes.
    fn cost(&self, channel: usize, words: u32) -> u64;
    /// Whether there is memory at a word's address.
    fn reaches(&self, address: u32) -> bool;
    fn load(&self, address: u32) -> u32;
    fn store(&mut self, address: u32, word: u32);
}

/// Channel control (psx-spx): direction, step, chopping, mode, windows, running,
/// start without waiting for the device, and hold such a start back.
const FROM_MEMORY: u32 = 1 << 0;
const DOWNWARDS: u32 = 1 << 1;
const CHOPPED: u32 = 1 << 8;
const START: u32 = 1 << 24;
const FORCE: u32 = 1 << 28;
const PAUSE: u32 = 1 << 29;
/// The control bits that exist (psx-spx): 0, 1, 8-10, 16-18, 20-22, 24, 28-30.
const CONTROL: u32 = 0x7177_0703;

const BURST: u32 = 0;
const BLOCKS: u32 = 1;
const LIST: u32 = 2;

/// Addresses are 24 bits; this one also ends a list (psx-spx).
pub(crate) const LIST_END: u32 = 0x00FF_FFFF;

/// The interrupt register: 0-5 ask for one after every block or node, 15 is the
/// bus error, 16-22 switch the channels on and 23 all of them. 24-30 are the
/// channels' flags. 31 is worked out. Bit 6 reads 0 (nugget `perblock_bits_readback`).
const DICR_SETTINGS: u32 = 0x00FF_803F;
const DICR_ERROR: u32 = 1 << 15;
const DICR_ON: u32 = 1 << 23;
const DICR_FLAGS: u32 = 0x7F00_0000;
const DICR_MASTER: u32 = 1 << 31;

const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Channel {
    pub(crate) address: u32,
    pub(crate) count: u32,
    pub(crate) control: u32,
    /// A burst has begun, and goes on whatever the device or `PAUSE` says.
    pub(crate) begun: bool,
    /// The processor's window of a chopped burst ends here.
    pub(crate) waits_until: u64,
    /// When it last had a slice.
    pub(crate) served: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dma<const N: usize> {
    #[serde(with = "snapshot::array")]
    pub(crate) channels: [Channel; N],
    /// `DPCR`: a priority and an on switch for each channel.
    pub(crate) enable: u32,
    /// `DICR`, without bit 31.
    pub(crate) interrupt: u32,
    /// No slice begins before this.
    pub(crate) free_at: u64,
}

/// The channels off, with priorities in order: `DPCR` after a reset (psx-spx).
impl<const N: usize> Default for Dma<N> {
    fn default() -> Self {
        Self { channels: [Channel::default(); N], enable: 0x0765_4321, interrupt: 0, free_at: 0 }
    }
}

/// `count` words, where 0 means 10000h (psx-spx).
fn words(count: u32) -> u32 {
    match count & 0xFFFF {
        0 => 0x1_0000,
        words => words,
    }
}

/// There is no memory at an address the transfer came to.
struct Outside;

impl Channel {
    fn mode(&self) -> u32 {
        self.control >> 9 & 3
    }

    fn stepped(&self, address: u32, words: u32) -> u32 {
        let bytes = 4 * words;
        let address = address & !3;
        if self.control & DOWNWARDS != 0 {
            address.wrapping_sub(bytes) & LIST_END
        } else {
            address.wrapping_add(bytes) & LIST_END
        }
    }

    /// Moves `words` from `address` on, beginning at `clock`, which moves on by
    /// the time the device made it wait. What went before the end of memory stays.
    fn copy(
        &self,
        n: usize,
        clock: &mut u64,
        address: u32,
        words: u32,
        host: &mut impl Host,
    ) -> Result<(), Outside> {
        let mut address = address & !3;
        for done in 0..words {
            if !host.reaches(address) {
                return Err(Outside);
            }
            let next = self.stepped(address, 1);
            if self.control & FROM_MEMORY != 0 {
                let taken = host.cost(n, done);
                let mut now = *clock + taken;
                host.give(n, &mut now, host.load(address));
                *clock = now - taken;
            } else if let Some(word) = host.take(n, if done + 1 == words { LIST_END } else { next })
            {
                host.store(address, word);
            }
            address = next;
        }
        Ok(())
    }
}

impl<const N: usize> Dma<N> {
    /// `offset` is a multiple of 4: 10h for each channel, then the two registers
    /// they share.
    pub(crate) fn read(&self, offset: u32) -> u32 {
        let register = offset & 0xC;
        match self.channels.get((offset >> 4) as usize) {
            Some(channel) => match register {
                0 => channel.address,
                4 => channel.count,
                // The control register is there twice (psx-spx).
                _ => channel.control,
            },
            None => match register {
                0 => self.enable,
                4 => self.interrupt | self.master(),
                // Two registers of unknown use, 0 here.
                _ => 0,
            },
        }
    }

    /// Writes a whole register. Returns whether that asked for the interrupt.
    pub(crate) fn write(&mut self, offset: u32, value: u32) -> bool {
        let register = offset & 0xC;
        match self.channels.get_mut((offset >> 4) as usize) {
            Some(channel) => match register {
                0 => channel.address = value & LIST_END,
                4 => channel.count = value,
                _ => {
                    channel.control = value & CONTROL;
                    if value & START == 0 {
                        channel.begun = false;
                        channel.waits_until = 0;
                    }
                }
            },
            None => match register {
                0 => self.enable = value,
                4 => {
                    let flags = self.interrupt & DICR_FLAGS & !value;
                    return self.set_interrupt(value & DICR_SETTINGS | flags);
                }
                _ => {}
            },
        }
        false
    }

    fn master(&self) -> u32 {
        let flagged = self.interrupt & DICR_ON != 0 && self.interrupt & DICR_FLAGS != 0;
        if flagged || self.interrupt & DICR_ERROR != 0 {
            DICR_MASTER
        } else {
            0
        }
    }

    /// The interrupt comes when bit 31 goes from 0 to 1.
    fn set_interrupt(&mut self, value: u32) -> bool {
        let before = self.master();
        self.interrupt = value;
        before == 0 && self.master() != 0
    }

    /// Whether the channel could have a slice, but for the time.
    fn startable(&self, n: usize, host: &impl Host) -> bool {
        let channel = &self.channels[n];
        let on = self.enable >> (4 * n + 3) & 1 != 0;
        if !on || channel.control & START == 0 || channel.mode() > LIST {
            return false;
        }
        // Holding back works on a burst the device did not ask for (nugget
        // `forced_burst_pause`, `forced_pause_with_dreq`).
        let held = channel.mode() == BURST && channel.control & PAUSE != 0;
        channel.begun || host.ready(n) || channel.control & FORCE != 0 && !held
    }

    /// The cycle at which [`Dma::slice`] has to be called.
    pub(crate) fn next_event(&self, host: &impl Host) -> u64 {
        (0..N)
            .filter(|&n| self.startable(n, host))
            .map(|n| self.channels[n].waits_until.max(self.free_at))
            .min()
            .unwrap_or(NEVER)
    }

    /// The channel to serve: the lowest number in `DPCR`, and among equal ones the
    /// channel served longest ago (nugget `arbitration`).
    fn pick(&self, clock: u64, host: &impl Host) -> Option<usize> {
        (0..N)
            .filter(|&n| self.channels[n].waits_until <= clock && self.startable(n, host))
            .min_by_key(|&n| (self.enable >> (4 * n) & 7, self.channels[n].served, N - n))
    }

    /// Runs one slice at `clock` and moves it on by the time that took. Returns
    /// whether it asked for the interrupt.
    pub(crate) fn slice(&mut self, clock: &mut u64, host: &mut impl Host) -> bool {
        let Some(n) = self.pick(*clock, host) else {
            return false;
        };
        let asked_for = host.ready(n);
        let channel = &mut self.channels[n];
        let (address, mode) = (channel.address, channel.mode());

        // `FORCE` goes out when the transfer begins. The device's request leaves it
        // in a burst that is held back, and `PAUSE` keeps it for every block and
        // node until the end (nugget `forced_pause_with_dreq`, `forced_list`).
        let paused = channel.control & PAUSE != 0;
        if !paused || mode == BURST && !asked_for && !channel.begun {
            channel.control &= !FORCE;
        }

        let mut window = 0;
        let (moved, result, ended) = match mode {
            BURST => {
                channel.begun = true;
                let all = words(channel.count);
                let chopped = channel.control & CHOPPED != 0;
                let size = if chopped { all.min(1 << (channel.control >> 16 & 7)) } else { all };
                let result = channel.copy(n, clock, address, size, host);
                // Only a chopped one shows how far it is (psx-spx).
                if chopped && result.is_ok() {
                    channel.address = channel.stepped(address, size);
                    channel.count = channel.count & 0xFFFF_0000 | (all - size) & 0xFFFF;
                    window = 1 << (channel.control >> 20 & 7);
                }
                (size, result, size == all)
            }
            BLOCKS => {
                let size = words(channel.count);
                let result = channel.copy(n, clock, address, size, host);
                if result.is_ok() {
                    channel.address = channel.stepped(address, size);
                    channel.count = channel.count.wrapping_sub(0x1_0000);
                }
                (size, result, channel.count >> 16 == 0)
            }
            _ => {
                if host.reaches(address & !3) {
                    let header = host.load(address & !3);
                    let size = header >> 24;
                    let result = channel.copy(n, clock, (address & !3) + 4, size, host);
                    if result.is_ok() {
                        channel.address = header & LIST_END;
                    }
                    (size + 1, result, header & LIST_END == LIST_END)
                } else {
                    (1, Err(Outside), true)
                }
            }
        };

        *clock += host.cost(n, moved);
        // One cycle on, so that an instruction comes in between.
        self.free_at = *clock + 1;
        channel.served = *clock;
        channel.waits_until = *clock + window;

        let mut interrupt = self.interrupt;
        let ended = ended || result.is_err();
        if ended {
            channel.control &= !START;
            channel.begun = false;
            channel.waits_until = 0;
            if mode != BURST {
                channel.control &= !FORCE;
            }
        }
        if result.is_err() {
            interrupt |= DICR_ERROR;
        }
        // The channel's own switch is enough for its flag (nugget
        // `dicr_flag_channel_enable_only`).
        let each_unit = mode != BURST && interrupt >> n & 1 != 0;
        if (ended || each_unit) && interrupt >> (16 + n) & 1 != 0 {
            interrupt |= 1 << (24 + n);
        }
        self.set_interrupt(interrupt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 64 words of memory and a device per channel that remembers what it is given
    /// and hands out 100, 101, … A word costs a cycle.
    struct Bench {
        memory: [u32; 64],
        given: Vec<(usize, u32)>,
        next: u32,
        ready: bool,
        /// Cycles it makes every word given to it wait.
        wait: u64,
    }

    impl Bench {
        fn new() -> Self {
            let memory = std::array::from_fn(|i| i as u32);
            Self { memory, given: Vec::new(), next: 100, ready: true, wait: 0 }
        }
    }

    impl Host for Bench {
        fn ready(&self, _: usize) -> bool {
            self.ready
        }
        fn give(&mut self, channel: usize, clock: &mut u64, word: u32) {
            *clock += self.wait;
            self.given.push((channel, word));
        }
        fn take(&mut self, _: usize, _: u32) -> Option<u32> {
            self.next += 1;
            Some(self.next - 1)
        }
        fn cost(&self, _: usize, words: u32) -> u64 {
            u64::from(words)
        }
        fn reaches(&self, address: u32) -> bool {
            address < 256
        }
        fn load(&self, address: u32) -> u32 {
            self.memory[address as usize / 4]
        }
        fn store(&mut self, address: u32, word: u32) {
            self.memory[address as usize / 4] = word;
        }
    }

    const ON: u32 = 0x8888_8888;
    const TO_DEVICE: u32 = START | FROM_MEMORY;

    /// Three channels rather than seven: the count is a parameter.
    fn set_up(n: u32, address: u32, count: u32, control: u32) -> (Dma<3>, Bench) {
        let mut dma = Dma::default();
        dma.write(0x30, ON);
        start(&mut dma, n, address, count, control);
        (dma, Bench::new())
    }

    fn start(dma: &mut Dma<3>, n: u32, address: u32, count: u32, control: u32) {
        dma.write(n << 4, address);
        dma.write(n << 4 | 4, count);
        dma.write(n << 4 | 8, control);
    }

    /// Runs slices as they come due. Returns when each began and how long it took.
    fn run(dma: &mut Dma<3>, bench: &mut Bench) -> Vec<(u64, u64)> {
        let mut clock = 0;
        let mut out = Vec::new();
        while dma.next_event(bench) != NEVER && out.len() < 100 {
            clock = clock.max(dma.next_event(bench));
            let from = clock;
            dma.slice(&mut clock, bench);
            out.push((from, clock - from));
        }
        out
    }

    fn registers(dma: &Dma<3>, n: u32) -> [u32; 3] {
        [0, 4, 8].map(|register| dma.read(n << 4 | register))
    }

    fn sent(bench: &Bench) -> Vec<u32> {
        bench.given.iter().map(|&(_, word)| word).collect()
    }

    #[test]
    fn a_burst_goes_in_one_and_leaves_its_registers() {
        let (mut dma, mut bench) = set_up(1, 0x11, 4, TO_DEVICE | FORCE);
        assert_eq!(run(&mut dma, &mut bench), [(0, 4)]);
        assert_eq!(bench.given, [(1, 4), (1, 5), (1, 6), (1, 7)]);
        assert_eq!(registers(&dma, 1), [0x11, 4, FROM_MEMORY]);

        let (mut dma, mut bench) = set_up(0, 0x20, 3, START | DOWNWARDS);
        run(&mut dma, &mut bench);
        assert_eq!(bench.memory[5..10], [5, 102, 101, 100, 9]);
    }

    #[test]
    fn a_device_can_make_a_transfer_wait() {
        let (mut dma, mut bench) = set_up(2, 0x10, 2 << 16 | 2, TO_DEVICE | BLOCKS << 9);
        bench.wait = 5;
        assert_eq!(run(&mut dma, &mut bench), [(0, 12), (13, 12)]);
        assert_eq!(sent(&bench), [4, 5, 6, 7]);
    }

    #[test]
    fn a_chopped_burst_lets_instructions_in() {
        // Windows of 4 words, and 16 cycles for the processor.
        let control = CHOPPED | 2 << 16 | 4 << 20;
        let (mut dma, mut bench) = set_up(1, 0x10, 10, TO_DEVICE | control);
        assert_eq!(run(&mut dma, &mut bench), [(0, 4), (20, 4), (40, 2)]);
        assert_eq!(sent(&bench), (4..14).collect::<Vec<_>>());
        assert_eq!(registers(&dma, 1), [0x38, 0, control | FROM_MEMORY]);
    }

    #[test]
    fn blocks_both_ways_and_both_directions() {
        let blocks = BLOCKS << 9;
        let (mut dma, mut bench) = set_up(2, 0x10, 3 << 16 | 2, TO_DEVICE | blocks);
        assert_eq!(run(&mut dma, &mut bench), [(0, 2), (3, 2), (6, 2)]);
        assert_eq!(sent(&bench), [4, 5, 6, 7, 8, 9]);
        assert_eq!(registers(&dma, 2), [0x28, 2, FROM_MEMORY | blocks]);

        let (mut dma, mut bench) = set_up(2, 0x10, 2 << 16 | 2, START | DOWNWARDS | blocks);
        run(&mut dma, &mut bench);
        assert_eq!(bench.memory[..6], [0, 103, 102, 101, 100, 5]);
        assert_eq!(dma.read(0x20), 0);
    }

    #[test]
    fn blocks_wait_for_the_device_and_a_forced_one_goes_alone() {
        let (mut dma, mut bench) = set_up(2, 0x10, 3 << 16 | 2, TO_DEVICE | BLOCKS << 9 | FORCE);
        bench.ready = false;
        assert_eq!(run(&mut dma, &mut bench).len(), 1);
        assert_eq!(registers(&dma, 2), [0x18, 2 << 16 | 2, TO_DEVICE | BLOCKS << 9]);
        // Stopped in between it stays where it is, and goes on when started again.
        dma.write(0x28, FROM_MEMORY | BLOCKS << 9);
        bench.ready = true;
        assert_eq!(run(&mut dma, &mut bench), []);
        dma.write(0x28, TO_DEVICE | BLOCKS << 9);
        assert_eq!(run(&mut dma, &mut bench).len(), 2);
        assert_eq!(sent(&bench), [4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn a_list_goes_node_by_node() {
        let (mut dma, mut bench) = set_up(0, 0x40, 0x1234, TO_DEVICE | LIST << 9);
        bench.memory[16] = 2 << 24 | 0x83; // the low bits of a link do not count
        bench.memory[32] = 0x20;
        bench.memory[8] = 1 << 24 | LIST_END;
        assert_eq!(run(&mut dma, &mut bench), [(0, 3), (4, 1), (6, 2)]);
        assert_eq!(sent(&bench), [17, 18, 9]);
        assert_eq!(registers(&dma, 0), [LIST_END, 0x1234, FROM_MEMORY | LIST << 9]);
    }

    #[test]
    fn a_list_without_an_end_goes_on_without_hanging() {
        let (mut dma, mut bench) = set_up(0, 0x40, 0, TO_DEVICE | LIST << 9);
        bench.memory[16] = 0x40;
        assert_eq!(run(&mut dma, &mut bench).len(), 100);
        assert_eq!(dma.read(8) & START, START);
    }

    #[test]
    fn the_lowest_number_goes_first_then_the_one_that_waited() {
        let blocks = TO_DEVICE | BLOCKS << 9;
        let order = |enable| {
            let (mut dma, mut bench) = set_up(0, 0, 2 << 16 | 1, blocks);
            start(&mut dma, 2, 0, 2 << 16 | 1, blocks);
            dma.write(0x30, enable);
            run(&mut dma, &mut bench);
            bench.given.iter().map(|&(n, _)| n).collect::<Vec<_>>()
        };
        assert_eq!(order(0x809), [2, 2, 0, 0]);
        assert_eq!(order(0x908), [0, 0, 2, 2]);
        assert_eq!(order(0x808), [2, 0, 2, 0], "the higher channel, then by turns");
        assert_eq!(order(0x009), [0, 0], "the other is off");
    }

    #[test]
    fn a_held_burst_waits_and_a_running_one_does_not() {
        let control = CHOPPED | FROM_MEMORY;
        let (mut dma, mut bench) = set_up(1, 0, 3, START | FORCE | PAUSE | control);
        bench.ready = false;
        assert_eq!(dma.next_event(&bench), NEVER);
        assert_ne!(dma.read(0x18) & FORCE, 0);
        dma.write(0x18, START | FORCE | control);
        dma.slice(&mut 0, &mut bench);
        assert_eq!(dma.read(0x18), START | control);
        dma.write(0x18, START | PAUSE | control);
        assert_eq!(run(&mut dma, &mut bench).len(), 2);
    }

    #[test]
    fn the_interrupt_comes_once_when_bit_31_rises() {
        const DICR: u32 = 0x34;
        let once = |dicr| {
            let (mut dma, mut bench) = set_up(1, 0, 2 << 16 | 1, TO_DEVICE | BLOCKS << 9);
            dma.write(DICR, dicr);
            let mut clock = 0;
            let asked = [0, 0].map(|_| dma.slice(&mut clock, &mut bench));
            (asked, dma.read(DICR), dma)
        };
        let channel = 1 << 17;
        let (asked, dicr, mut dma) = once(DICR_ON | channel);
        assert_eq!((asked, dicr), ([false, true], DICR_MASTER | 1 << 25 | DICR_ON | channel));
        assert!(!dma.write(DICR, channel), "off");
        assert_eq!(dma.read(DICR), 1 << 25 | channel, "the flag stays");
        assert!(dma.write(DICR, DICR_ON), "on again");
        dma.write(DICR, 1 << 25 | DICR_ON);
        assert_eq!(dma.read(DICR), DICR_ON, "acknowledged by writing 1");
        assert!(dma.write(DICR, DICR_ERROR));
        assert!(!dma.write(DICR, DICR_ERROR | DICR_ON));

        // After every block, but still once as long as nobody acknowledges.
        assert_eq!(once(DICR_ON | channel | 1 << 1).0, [true, false]);
        assert_eq!(once(channel).0, [false, false]);
        assert_eq!(once(DICR_ON).1, DICR_ON, "no flag without the channel's switch");
    }

    #[test]
    fn the_end_of_memory_stops_a_transfer() {
        let (mut dma, mut bench) = set_up(2, 0xF0, 2 << 16 | 8, TO_DEVICE | BLOCKS << 9);
        run(&mut dma, &mut bench);
        assert_eq!(sent(&bench), [60, 61, 62, 63]);
        assert_eq!(registers(&dma, 2), [0xF0, 2 << 16 | 8, FROM_MEMORY | BLOCKS << 9]);
        assert_eq!(dma.read(0x34), DICR_MASTER | DICR_ERROR);
    }

    #[test]
    fn a_count_of_0_is_10000h() {
        let (mut dma, mut bench) = set_up(0, 0, 0, TO_DEVICE | BLOCKS << 9);
        dma.channels[0].count = 1; // 10000h blocks of a word
        dma.slice(&mut 0, &mut bench);
        assert_eq!(dma.read(4), 0xFFFF_0001);
        assert_eq!(dma.read(8) & START, START);
        assert_eq!(words(0), 0x1_0000);
    }
}
