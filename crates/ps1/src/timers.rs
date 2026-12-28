//! The root counters. How many there are is a parameter, and what each counts
//! and which blank signal gates it comes through [`Clocks`], so nothing here
//! names another device.
//!
//! A counter is not ticked. It keeps its value at some tick of its clock and
//! works out later values, going from one thing that happens (a target reached,
//! a wrap, a reset) to the next. The rules are psx-spx's, corrected by what
//! nugget's `irq-modes` and `timers` measured on consoles.

use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

/// What the counters of a console are connected to. `mode` is the counter's mode
/// register, whose bits 8 and 9 choose among its clocks.
pub trait Clocks {
    /// The ticks of the counter's clock up to and including `clock`.
    fn ticks(&self, counter: usize, mode: u32, clock: u64) -> u64;
    /// The first cycle at which `ticks` is `count`; `u64::MAX` when only the
    /// device can tell, which then calls [`Timers::advance`] at every tick.
    fn clock_of(&self, counter: usize, mode: u32, count: u64) -> u64;
    /// The state of the blank signal that gates it, `None` without one.
    fn blank(&self, counter: usize) -> Option<bool>;
}

/// Mode bits (psx-spx).
const SYNC: u32 = 1 << 0;
const RESET_AT_TARGET: u32 = 1 << 3;
const IRQ_AT_TARGET: u32 = 1 << 4;
const IRQ_AT_END: u32 = 1 << 5;
const REPEAT: u32 = 1 << 6;
const TOGGLE: u32 = 1 << 7;
/// Reads 0 while the counter asks for its interrupt.
const NOT_ASKING: u32 = 1 << 10;
const REACHED_TARGET: u32 = 1 << 11;
const REACHED_END: u32 = 1 << 12;
/// The bits a write sets.
const WRITABLE: u32 = 0x3FF;

const END: u32 = 0xFFFF;
/// Ticks in the cycles up to this many after a write, or after the cycle in which
/// the target was reached, are lost (nugget `target_reset_waveform`).
const HOLD: u64 = 2;
/// The interrupt comes this long after the counter reached its value, and in pulse
/// mode bit 10 is low for as long (nugget `pulse_is_two_cycles`).
const PULSE: u64 = 2;
const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Counter {
    /// The count at tick `base` of its clock.
    pub(crate) value: u32,
    pub(crate) base: u64,
    pub(crate) target: u32,
    pub(crate) mode: u32,
    /// Mode bits 11 and 12, until they are read.
    pub(crate) reached: u32,
    /// Bit 10 in toggle mode.
    pub(crate) high: bool,
    /// It has interrupted since the last write; without `REPEAT` that was all.
    pub(crate) fired: bool,
    /// When the interrupt on its way comes.
    pub(crate) irq_at: u64,
    /// When bit 10 last went low in pulse mode.
    pub(crate) low_from: u64,
    /// When the count goes back to 0, after reaching the target.
    pub(crate) reset_at: u64,
    /// The gate's last state.
    pub(crate) blank: Option<bool>,
    /// Sync mode 3: the end of blanking has not come yet.
    pub(crate) waiting: bool,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            value: 0,
            base: 0,
            target: 0,
            mode: 0,
            reached: 0,
            high: true,
            fired: false,
            irq_at: NEVER,
            low_from: NEVER,
            reset_at: NEVER,
            blank: None,
            waiting: false,
        }
    }
}

/// One counter with its connections.
struct Wired<'a, C> {
    counter: &'a mut Counter,
    clocks: &'a C,
    n: usize,
}

impl Counter {
    /// With a target of 0 the target reset holds the count at 0.
    fn held(&self) -> bool {
        self.mode & RESET_AT_TARGET != 0 && self.target == 0 && self.value == 0
    }

    fn running(&self) -> bool {
        let gate = match (self.mode & SYNC != 0, self.mode >> 1 & 3, self.blank) {
            (false, ..) => true,
            // Without a blank signal the modes stop it or do nothing.
            (_, sync, None) => sync == 1 || sync == 2,
            (_, 0, Some(blank)) => !blank,
            (_, 1, _) => true,
            (_, 2, Some(blank)) => blank,
            _ => !self.waiting,
        };
        gate && self.reset_at == NEVER && !self.held()
    }

    /// The count at `clock`, with everything before it dealt with.
    fn count(&self, n: usize, clocks: &impl Clocks, clock: u64) -> u32 {
        if !self.running() {
            return self.value;
        }
        let ticks = clocks.ticks(n, self.mode, clock).saturating_sub(self.base);
        (self.value + ticks as u32) & END
    }

    /// When the count next reaches something, or goes back to 0.
    fn next_change(&self, n: usize, clocks: &impl Clocks) -> u64 {
        if self.reset_at != NEVER {
            return self.reset_at;
        }
        if !self.running() {
            return NEVER;
        }
        clocks.clock_of(n, self.mode, self.base + u64::from(self.next_value() - self.value))
    }

    /// The next count that matters: the target, FFFFh, or 10000h for the wrap.
    fn next_value(&self) -> u32 {
        let next = if self.value < END { END } else { END + 1 };
        if self.target > self.value {
            next.min(self.target)
        } else {
            next
        }
    }

    fn may_interrupt(&self) -> bool {
        self.mode & (IRQ_AT_TARGET | IRQ_AT_END) != 0 && (self.mode & REPEAT != 0 || !self.fired)
    }
}

impl<C: Clocks> Wired<'_, C> {
    fn count(&self, clock: u64) -> u32 {
        self.counter.count(self.n, self.clocks, clock)
    }

    fn ticks(&self, clock: u64) -> u64 {
        self.clocks.ticks(self.n, self.counter.mode, clock)
    }

    /// Makes the count at `clock` the one kept, before something changes how it
    /// goes on. A hold that has not ended stays.
    fn settle(&mut self, clock: u64) {
        let value = self.count(clock);
        let ticks = self.ticks(clock);
        self.counter.value = value;
        self.counter.base = self.counter.base.max(ticks);
    }

    /// The count is `value` and goes on after the hold.
    fn start(&mut self, value: u32, held_until: u64) {
        self.counter.value = value;
        self.counter.base = self.ticks(held_until);
        self.counter.reset_at = NEVER;
    }

    /// The count has just become equal to the target.
    fn hit(&mut self, at: u64) {
        self.counter.reached |= REACHED_TARGET;
        if self.counter.mode & RESET_AT_TARGET != 0 && !self.counter.held() {
            self.counter.reset_at = at + 1;
        }
        self.ask(at, IRQ_AT_TARGET);
    }

    fn ask(&mut self, at: u64, reason: u32) {
        if self.counter.mode & reason != 0 && self.counter.may_interrupt() {
            self.counter.fired = true;
            self.counter.irq_at = at + PULSE;
        }
    }

    /// Goes on to `clock`. Returns whether it asked for its interrupt.
    fn advance(&mut self, clock: u64) -> bool {
        let mut asked = false;
        loop {
            let change = self.counter.next_change(self.n, self.clocks);
            if change.min(self.counter.irq_at) > clock {
                return asked;
            }
            if self.counter.irq_at <= change {
                if self.counter.mode & TOGGLE != 0 {
                    // Only every second time, when bit 10 goes low.
                    self.counter.high = !self.counter.high;
                    asked |= !self.counter.high;
                } else {
                    self.counter.low_from = self.counter.irq_at;
                    asked = true;
                }
                self.counter.irq_at = NEVER;
                continue;
            }
            if self.counter.reset_at != NEVER {
                self.start(0, change + HOLD - 1);
                continue;
            }
            let value = self.counter.next_value();
            self.counter.base += u64::from(value - self.counter.value);
            self.counter.value = value & END;
            if value == END {
                self.counter.reached |= REACHED_END;
                self.ask(change, IRQ_AT_END);
            }
            if self.counter.value == self.counter.target {
                self.hit(change);
            }
        }
    }

    /// The blank signal may have changed.
    fn signal(&mut self, clock: u64) {
        let blank = self.clocks.blank(self.n);
        if blank == self.counter.blank {
            return;
        }
        self.settle(clock);
        let was_running = self.counter.running();
        self.counter.blank = blank;
        // Modes 1 to 3 act where blanking ends (nugget `hblank_gates`).
        if blank == Some(false) && self.counter.mode & SYNC != 0 {
            match self.counter.mode >> 1 & 3 {
                1 | 2 => {
                    let was_at_target = self.counter.value == self.counter.target;
                    self.start(0, clock + HOLD);
                    if self.counter.target == 0 && !was_at_target {
                        self.hit(clock);
                    }
                }
                3 => self.counter.waiting = false,
                _ => {}
            }
        }
        if !was_running && self.counter.running() {
            self.counter.base = self.counter.base.max(self.ticks(clock));
        }
    }

    fn write(&mut self, register: u32, value: u32, clock: u64) {
        let value = value & 0xFFFF;
        let was_at_target = self.count(clock) == self.counter.target;
        match register {
            0 => {
                // Lost while the target reset holds the count at 0 (nugget
                // `target_at_the_ends_with_reset`).
                if self.counter.held() {
                    return;
                }
                self.counter.fired = false;
                self.counter.high = true;
                self.start(value, clock + HOLD);
            }
            1 => {
                // Bits 11 and 12 stay (nugget `mode_write_keeps_the_flags`).
                self.counter.mode = value & WRITABLE;
                self.counter.fired = false;
                self.counter.high = true;
                self.counter.irq_at = NEVER;
                self.counter.low_from = NEVER;
                self.counter.blank = self.clocks.blank(self.n);
                self.counter.waiting = true;
                self.start(0, clock + HOLD);
            }
            _ => {
                self.settle(clock);
                let was_held = self.counter.held();
                self.counter.target = value;
                if was_held && !self.counter.held() {
                    self.start(0, clock + HOLD);
                }
            }
        }
        // A hit is the two becoming equal, by a write as well (nugget
        // `hit_when_they_become_equal`).
        if self.counter.value == self.counter.target && !was_at_target {
            self.hit(clock);
        }
    }

    fn read(&mut self, register: u32, clock: u64) -> u32 {
        let count = self.count(clock);
        match register {
            0 => count,
            1 => {
                let equal = if count == self.counter.target { REACHED_TARGET } else { 0 };
                let asking = if self.counter.mode & TOGGLE != 0 {
                    !self.counter.high
                } else {
                    clock.checked_sub(self.counter.low_from).is_some_and(|since| since < PULSE)
                };
                let reached = std::mem::take(&mut self.counter.reached) | equal;
                self.counter.mode | reached | if asking { 0 } else { NOT_ASKING }
            }
            2 => self.counter.target,
            _ => 0,
        }
    }
}

/// `N` counters. All calls must come in the order of their `clock`, and
/// [`Timers::advance`] with the same one before any other.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timers<const N: usize> {
    #[serde(with = "snapshot::array")]
    pub(crate) counters: [Counter; N],
}

impl<const N: usize> Default for Timers<N> {
    fn default() -> Self {
        Self { counters: [Counter::default(); N] }
    }
}

impl<const N: usize> Timers<N> {
    fn wired<'a, C: Clocks>(
        &'a mut self,
        clocks: &'a C,
    ) -> impl Iterator<Item = Wired<'a, C>> + 'a {
        self.counters.iter_mut().enumerate().map(move |(n, counter)| Wired { counter, clocks, n })
    }

    /// Goes on to `clock`. Returns the counters that asked for an interrupt, one
    /// bit each.
    pub fn advance(&mut self, clock: u64, clocks: &impl Clocks) -> u32 {
        self.wired(clocks).fold(0, |asked, mut w| asked | u32::from(w.advance(clock)) << w.n)
    }

    /// Tells the counters that a blank signal may have changed at `clock`.
    pub fn signal(&mut self, clock: u64, clocks: &impl Clocks) {
        self.wired(clocks).for_each(|mut w| w.signal(clock));
    }

    /// The cycle at which `advance` has to be called for the next interrupt.
    pub fn next_event(&self, clocks: &impl Clocks) -> u64 {
        let next = self.counters.iter().enumerate().map(|(n, counter)| {
            let change =
                if counter.may_interrupt() { counter.next_change(n, clocks) } else { NEVER };
            change.min(counter.irq_at)
        });
        next.min().unwrap_or(NEVER)
    }

    /// `offset` is a multiple of 4: 10h for each counter, with count, mode and
    /// target. The upper halves are leftovers of the bus on a console, 0 here.
    pub fn read(&mut self, offset: u32, clock: u64, clocks: &impl Clocks) -> u32 {
        let n = (offset >> 4) as usize;
        match self.counters.get_mut(n) {
            Some(counter) => Wired { counter, clocks, n }.read(offset >> 2 & 3, clock),
            None => 0,
        }
    }

    pub fn write(&mut self, offset: u32, value: u32, clock: u64, clocks: &impl Clocks) {
        let n = (offset >> 4) as usize;
        let register = offset >> 2 & 3;
        if let Some(counter) = self.counters.get_mut(n).filter(|_| register != 3) {
            Wired { counter, clocks, n }.write(register, value, clock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two counters: the first on the cycles or, with mode bit 8, an eighth of
    /// them, gated by `blank`; the second on `lines`, counted from outside.
    #[derive(Default)]
    struct Bench {
        blank: bool,
        lines: u64,
        line_at: u64,
    }

    impl Clocks for Bench {
        fn ticks(&self, counter: usize, mode: u32, clock: u64) -> u64 {
            match (counter, mode >> 8 & 1) {
                (1, _) => self.lines,
                (_, 0) => clock,
                _ => clock / 8,
            }
        }
        fn clock_of(&self, counter: usize, mode: u32, count: u64) -> u64 {
            match (counter, mode >> 8 & 1) {
                (1, _) if count <= self.lines => self.line_at,
                (1, _) => NEVER,
                (_, 0) => count,
                _ => count * 8,
            }
        }
        fn blank(&self, counter: usize) -> Option<bool> {
            (counter == 0).then_some(self.blank)
        }
    }

    const COUNT: u32 = 0;
    const MODE: u32 = 4;
    const TARGET: u32 = 8;

    /// The counters with the target and mode of the first written at cycle 0.
    fn started(target: u32, mode: u32) -> (Timers<2>, Bench) {
        let (mut timers, bench) = (Timers::default(), Bench::default());
        timers.write(MODE, 0, 0, &bench);
        timers.write(TARGET, target, 0, &bench);
        timers.write(MODE, mode, 0, &bench);
        timers.read(MODE, 0, &bench);
        (timers, bench)
    }

    fn read(timers: &mut Timers<2>, bench: &Bench, register: u32, clock: u64) -> u32 {
        timers.advance(clock, bench);
        timers.read(register, clock, bench)
    }

    /// The cycles up to `end` at which the first counter interrupts, going from
    /// one `next_event` to the next as the console does.
    fn interrupts(timers: &mut Timers<2>, bench: &Bench, end: u64) -> Vec<u64> {
        let mut out = Vec::new();
        loop {
            let at = timers.next_event(bench);
            if at > end {
                return out;
            }
            if timers.advance(at, bench) & 1 != 0 {
                out.push(at);
            }
        }
    }

    #[test]
    fn a_target_reset_takes_two_cycles_more_than_the_target() {
        let (mut timers, bench) = started(3, RESET_AT_TARGET);
        let counts: Vec<_> = (1..14).map(|c| read(&mut timers, &bench, COUNT, c)).collect();
        assert_eq!(counts, [0, 0, 1, 2, 3, 0, 0, 1, 2, 3, 0, 0, 1]);

        // Looking only once gives the same.
        let (mut timers, bench) = started(3, RESET_AT_TARGET);
        assert_eq!(read(&mut timers, &bench, COUNT, 13), 1);
    }

    #[test]
    fn on_a_slower_clock_the_reset_costs_nothing() {
        let (mut timers, bench) = started(5, RESET_AT_TARGET | 1 << 8);
        assert_eq!(read(&mut timers, &bench, COUNT, 5 * 8), 5);
        assert_eq!(read(&mut timers, &bench, COUNT, 5 * 8 + 1), 0);
        assert_eq!(read(&mut timers, &bench, COUNT, 5 * 8 * 1000 + 8), 1);
    }

    #[test]
    fn without_a_reset_it_wraps_after_ffffh() {
        let (mut timers, bench) = started(0x100, 0);
        assert_eq!(read(&mut timers, &bench, COUNT, 0x1_0001), 0xFFFF);
        assert_eq!(read(&mut timers, &bench, COUNT, 0x1_0002), 0);
        let mode = read(&mut timers, &bench, MODE, 0x1_0003);
        assert_eq!(mode, NOT_ASKING | REACHED_TARGET | REACHED_END);
        assert_eq!(read(&mut timers, &bench, MODE, 0x1_0004), NOT_ASKING, "cleared by reading");
    }

    #[test]
    fn interrupts_once_or_repeated_as_a_pulse_or_every_second_time() {
        let at_target = RESET_AT_TARGET | IRQ_AT_TARGET;
        // The target is reached at 102, then every 102 cycles.
        for (mode, expected) in [
            (at_target, vec![104]),
            (at_target | REPEAT, vec![104, 206, 308, 410]),
            (at_target | REPEAT | TOGGLE, vec![104, 308]),
            (at_target | TOGGLE, vec![104]),
            (RESET_AT_TARGET | IRQ_AT_END | REPEAT, vec![]),
        ] {
            let (mut timers, bench) = started(100, mode);
            assert_eq!(interrupts(&mut timers, &bench, 500), expected, "mode {mode:02X}");
        }
        let (mut timers, bench) = started(100, IRQ_AT_END | REPEAT);
        assert_eq!(interrupts(&mut timers, &bench, 0x2_0010), [0x1_0003, 0x2_0003]);
    }

    #[test]
    fn bit_10_is_low_for_a_pulse_or_until_the_next_toggle() {
        let pulse = RESET_AT_TARGET | IRQ_AT_TARGET | REPEAT;
        let (mut timers, bench) = started(16, pulse);
        let low: Vec<_> =
            (1..40).filter(|&c| read(&mut timers, &bench, MODE, c) & NOT_ASKING == 0).collect();
        assert_eq!(low, [20, 21, 38, 39], "the target is reached at 18 and 36");

        let (mut timers, bench) = started(16, pulse & !REPEAT | TOGGLE);
        assert_eq!(read(&mut timers, &bench, MODE, 19) & NOT_ASKING, NOT_ASKING);
        assert_eq!(read(&mut timers, &bench, MODE, 500) & NOT_ASKING, 0);
        timers.write(COUNT, 0, 501, &bench);
        assert_eq!(read(&mut timers, &bench, MODE, 502) & NOT_ASKING, NOT_ASKING);
    }

    #[test]
    fn a_hit_is_count_and_target_becoming_equal() {
        let (mut timers, mut bench) = started(0, 0);
        let line = |bench: &mut Bench, clock| {
            bench.lines += 1;
            bench.line_at = clock;
        };
        timers.write(0x10 + TARGET, 2, 10, &bench);
        timers.write(0x10 + MODE, IRQ_AT_TARGET | REPEAT, 10, &bench);
        let mut asked = Vec::new();
        for clock in (100..400).step_by(100) {
            line(&mut bench, clock);
            asked.push(timers.advance(clock + 10, &bench));
            if clock == 200 {
                // The same again is no hit; away and back is one.
                timers.write(0x10 + TARGET, 2, 220, &bench);
                assert_eq!(timers.advance(230, &bench), 0);
                timers.write(0x10 + TARGET, 9, 240, &bench);
                timers.write(0x10 + TARGET, 2, 250, &bench);
                assert_eq!(timers.advance(260, &bench), 2);
                for clock in [270, 280] {
                    let mode = timers.read(0x10 + MODE, clock, &bench);
                    assert_ne!(mode & REACHED_TARGET, 0, "still equal");
                }
            }
        }
        assert_eq!(asked, [0, 2, 0]);
    }

    #[test]
    fn a_target_of_0_holds_the_count_until_another_is_written() {
        let (mut timers, bench) = started(0, RESET_AT_TARGET);
        timers.write(COUNT, 0x100, 50, &bench);
        assert_eq!(read(&mut timers, &bench, COUNT, 60), 0);
        timers.write(TARGET, 0x4000, 100, &bench);
        assert_eq!(read(&mut timers, &bench, COUNT, 110), 8);
    }

    #[test]
    fn the_four_gates() {
        // The counts where blanking starts and ends, twice.
        for (sync, counts) in [
            (0, [98, 98, 248, 248]),
            (1, [98, 148, 148, 198]),
            (2, [0, 50, 0, 50]),
            (3, [0, 0, 150, 200]),
        ] {
            let (mut timers, mut bench) = started(0xFFFF, SYNC | sync << 1);
            let seen = [(100, true), (150, false), (300, true), (350, false)].map(|(at, blank)| {
                let count = read(&mut timers, &bench, COUNT, at);
                bench.blank = blank;
                timers.signal(at, &bench);
                count
            });
            assert_eq!(seen, counts, "sync mode {sync}");
        }
    }

    #[test]
    fn a_counter_without_a_gate_stops_or_runs() {
        for (sync, runs) in [(0, false), (1, true), (2, true), (3, false)] {
            let (mut timers, mut bench) = started(0, 0);
            timers.write(0x10 + MODE, SYNC | sync << 1, 0, &bench);
            (bench.lines, bench.line_at) = (7, 50);
            timers.advance(60, &bench);
            assert_eq!(timers.read(0x10, 60, &bench), if runs { 7 } else { 0 }, "sync mode {sync}");
        }
    }
}
