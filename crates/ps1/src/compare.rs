//! Runs one program on two backends from the same saved state and finds the
//! first step after which the two consoles are not the same.
//!
//! The interpreter is the reference. A translator to WebAssembly is checked by
//! giving it as the candidate; nothing here knows how a backend works.
//!
//! Memory is too big to compare after every step, so that happens now and then,
//! and a wrong byte can go unseen for a while or show up first in a register.
//! So the first sighting is not trusted: both go back to the last point where
//! everything was equal, and run again with everything compared at every step.

use crate::dma::{Channel, Dma};
use crate::gpu::Gpu;
use crate::video::Video;
use crate::{exe::ExeError, Backend, Bus, Config, Grain, Interpreter, Machine, Ps1};
use crate::{StateError, Stop};
use pipit_mips::{Cpu, Gte};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// What one step is. With `Block` a difference is only known to be somewhere
    /// in a block; it is for backends that cannot stop inside one.
    pub grain: Grain,
    /// RAM, scratchpad, video memory and cards are compared every this many steps, and at the end.
    pub full_every: u64,
    /// The comparison ends here if the program has not stopped before.
    pub max_steps: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self { grain: Grain::Instruction, full_every: 1024, max_steps: 1_000_000 }
    }
}

/// Two runs without a difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub steps: u64,
    /// Instructions run in those steps, by each of the two.
    pub instructions: u64,
    /// Why the program stopped, or `Limit` when the steps ran out.
    pub stop: Stop,
}

/// Why there is no [`Summary`].
#[derive(Debug)]
pub enum Failure {
    /// The program cannot be loaded.
    Program(ExeError),
    /// The state cannot be loaded, or belongs to another program.
    State(StateError),
    Difference(Box<Difference>),
}

/// The first step after which the two consoles were not the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// Counted from 1.
    pub step: u64,
    /// The last step after which everything is known to have been equal. It is the
    /// one before `step`, unless the difference did not come back when the steps
    /// were run again. A backend that kept something it should have forgotten does
    /// that, because going back resets it. The fault is then somewhere between.
    pub last_equal: u64,
    /// Where the step started.
    pub pc: u32,
    /// The instructions the reference ran in it, address and opcode. Empty when it
    /// only raised an exception in front of `pc`.
    pub code: Vec<(u32, u32)>,
    /// What differs after it; the first [`Difference::MOST_ITEMS`].
    pub items: Vec<Item>,
    /// How many more differ.
    pub more: usize,
}

/// One thing that differs, such as `r4`, `clock` or `ram[00012340]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub reference: String,
    pub candidate: String,
}

impl Difference {
    /// Two runs that went apart can differ in most of memory.
    pub const MOST_ITEMS: usize = 64;
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "different after step {}, which started at {:08X}", self.step, self.pc)?;
        if self.last_equal + 1 != self.step {
            writeln!(
                f,
                "  not exact: last equal after step {}, and no difference when run again",
                self.last_equal
            )?;
        }
        for (pc, opcode) in &self.code {
            writeln!(f, "  {pc:08X} {opcode:08X}")?;
        }
        if self.code.is_empty() {
            writeln!(f, "  an exception in front of the instruction")?;
        }
        for Item { name, reference, candidate } in &self.items {
            writeln!(f, "  {name}: reference {reference}, candidate {candidate}")?;
        }
        if self.more != 0 {
            writeln!(f, "  and {} more", self.more)?;
        }
        Ok(())
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Program(error) => error.fmt(f),
            Self::State(error) => error.fmt(f),
            Self::Difference(difference) => difference.fmt(f),
        }
    }
}

impl std::error::Error for Failure {}

/// Runs `program` from `state` on both backends, step by step.
pub fn compare<A: Backend<Bus>, B: Backend<Bus>>(
    program: &[u8],
    state: &[u8],
    reference: A,
    candidate: B,
    options: &Options,
) -> Result<Summary, Failure> {
    let mut pair = Pair {
        reference: Ps1::with_backend(program, reference).map_err(Failure::Program)?,
        candidate: Ps1::with_backend(program, candidate).map_err(Failure::Program)?,
        grain: options.grain,
    };
    pair.load(state).map_err(Failure::State)?;
    let before = pair.reference.machine.cpu.instructions;
    let mut equal = Equal { step: 0, state: state.to_vec() };
    let mut step = 0;
    loop {
        let Machine { cpu, bus } = &*pair.reference.machine;
        if step == options.max_steps || bus.stop.is_some() {
            let instructions = cpu.instructions - before;
            return Ok(Summary {
                steps: step,
                instructions,
                stop: bus.stop.unwrap_or(Stop::Limit),
            });
        }
        pair.step();
        step += 1;
        let ended = step == options.max_steps || pair.reference.machine.bus.stop.is_some();
        let full = ended || step % options.full_every.max(1) == 0;
        if !pair.same(full) {
            return Err(Failure::Difference(Box::new(pair.first_difference(&equal, step))));
        }
        if full && !ended {
            equal = Equal { step, state: pair.reference.save_state() };
        }
    }
}

/// A point where the two consoles were the same, memory included.
struct Equal {
    step: u64,
    state: Vec<u8>,
}

struct Pair<A, B> {
    reference: Ps1<A>,
    candidate: Ps1<B>,
    grain: Grain,
}

impl<A: Backend<Bus>, B: Backend<Bus>> Pair<A, B> {
    fn load(&mut self, state: &[u8]) -> Result<(), StateError> {
        self.reference.load_state(state)?;
        self.candidate.load_state(state)
    }

    fn step(&mut self) {
        step(&mut self.reference, self.grain);
        step(&mut self.candidate, self.grain);
    }

    fn same(&self, memory: bool) -> bool {
        let (a, b) = (&*self.reference.machine, &*self.candidate.machine);
        let (a_devices, a_memory) = parts(&a.bus);
        let (b_devices, b_memory) = parts(&b.bus);
        a.cpu == b.cpu && a_devices == b_devices && (!memory || a_memory == b_memory)
    }

    /// Everything that differs now: the first items, and how many more.
    fn items(&self) -> (Vec<Item>, usize) {
        let (a, b) = (&*self.reference.machine, &*self.candidate.machine);
        let mut found = Vec::new();
        let mut more = 0;
        let mut add = |name: String, reference: String, candidate: String| {
            if found.len() < Difference::MOST_ITEMS {
                found.push(Item { name, reference, candidate });
            } else {
                more += 1;
            }
        };
        for ((name, reference), (_, candidate)) in values(a).into_iter().zip(values(b)) {
            if reference != candidate {
                add(name, reference, candidate);
            }
        }
        let (a_cards, b_cards) = (card_bytes(&a.bus), card_bytes(&b.bus));
        let memories: [(&str, &[u8], &[u8]); 5] = [
            ("ram", &a.bus.ram[..], &b.bus.ram[..]),
            ("scratchpad", &a.bus.scratchpad[..], &b.bus.scratchpad[..]),
            ("vram", a.bus.vram.bytes(), b.bus.vram.bytes()),
            ("card 1", a_cards[0], b_cards[0]),
            ("card 2", a_cards[1], b_cards[1]),
        ];
        for (name, a, b) in memories {
            let words = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
            for (i, (a, b)) in words.enumerate().filter(|(_, (a, b))| a != b) {
                add(format!("{name}[{:08X}]", 4 * i), word(*a), word(*b));
            }
        }
        (found, more)
    }

    /// The consoles differ after step `seen`, and were the same at `equal`. Finds
    /// where that began.
    fn first_difference(&mut self, equal: &Equal, seen: u64) -> Difference {
        const LOADED_BEFORE: &str = "a state of the same program loads";
        let (mut step, mut last_equal, mut items) = (seen, equal.step, self.items());
        if seen - equal.step > 1 {
            self.load(&equal.state).expect(LOADED_BEFORE);
            for again in equal.step + 1..=seen {
                self.step();
                if !self.same(true) {
                    (step, last_equal, items) = (again, again - 1, self.items());
                    break;
                }
            }
        }
        self.reference.load_state(&equal.state).expect(LOADED_BEFORE);
        for _ in equal.step + 1..step {
            self::step(&mut self.reference, self.grain);
        }
        let pc = self.reference.machine.cpu.pc;
        let code = self.code_of_step();
        let (items, more) = items;
        Difference { step, last_equal, pc, code, items, more }
    }

    /// Runs the reference for one more step and lists its instructions.
    fn code_of_step(&mut self) -> Vec<(u32, u32)> {
        let from = self.reference.save_state();
        let before = self.reference.machine.cpu.instructions;
        step(&mut self.reference, self.grain);
        let count = self.reference.machine.cpu.instructions - before;

        self.reference.load_state(&from).expect("a state just saved loads");
        let Machine { cpu, bus } = &mut *self.reference.machine;
        (0..count)
            .map(|i| {
                if i != 0 {
                    // Inside a block nobody looks at interrupts, but one
                    // instruction at a time the interpreter would.
                    cpu.sr &= !1;
                }
                let pc = cpu.pc;
                let opcode = cpu.icache.peek(pc, cpu.bcc).or(bus.peek_word(pc));
                Interpreter.run(&Config::PLAYSTATION, cpu, bus, 0, Grain::Instruction);
                // Without an answer it is code in an expansion port, where
                // nothing is plugged in and every bit reads 1.
                (pc, opcode.unwrap_or(u32::MAX))
            })
            .collect()
    }
}

/// One step of `grain`; none for a program that has stopped. What was printed in
/// the step before is dropped, so that the text compared is the step's own.
fn step<B: Backend<Bus>>(console: &mut Ps1<B>, grain: Grain) {
    console.machine.bus.text.clear();
    let until = console.machine.cpu.clock + 1;
    console.machine.step(&mut console.backend, &mut console.renderer, until, grain);
}

/// What to compare of a bus: the devices, which is quick, and the memories. The
/// ROM is left out, because no store reaches it. All fields are named, here and
/// in [`values`], so that a new one cannot be forgotten.
fn parts(bus: &Bus) -> (impl PartialEq + '_, impl PartialEq + '_) {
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
        cards: _,
        due,
        memory_control,
        ram_control,
        interrupts,
        stop,
        text,
        unknown: _,
    } = bus;
    // At most 12 fit into one tuple.
    let devices = (
        (irq, dma, timers, video, gpu, port),
        program_due,
        due,
        memory_control,
        ram_control,
        interrupts,
        stop,
        text,
    );
    (devices, (ram, scratchpad, vram, card_bytes(bus)))
}

/// The content of the cards in both slots, empty for none.
fn card_bytes(bus: &Bus) -> [&[u8]; 2] {
    bus.cards.each_ref().map(|card| card.as_ref().map_or(&[][..], |card| card.bytes()))
}

fn word(bytes: [u8; 4]) -> String {
    format!("{:08X}", u32::from_le_bytes(bytes))
}

/// Everything but the memories, by name, in the same order for every machine.
fn values(machine: &Machine) -> Vec<(String, String)> {
    let Cpu {
        gpr,
        hi,
        lo,
        pc,
        next_pc,
        branch,
        branch_pc,
        load_reg,
        load_value,
        bus_error,
        sr,
        cause,
        epc,
        bad_vaddr,
        tar,
        dcic,
        bpc,
        bpcm,
        bda,
        bdam,
        bcc,
        clock,
        muldiv_ready,
        instructions,
        icache,
        gte,
    } = &machine.cpu;
    let Gte { data, control, pending, pending_count, ready_at, commands: gte_commands } = gte;
    let Bus {
        ram: _,
        scratchpad: _,
        rom: _,
        bios: _,
        program: _,
        program_due,
        irq,
        dma,
        timers,
        video,
        gpu,
        vram: _,
        port,
        cards,
        due,
        memory_control,
        ram_control,
        interrupts,
        stop,
        text,
        unknown: _,
    } = &machine.bus;
    let Dma { channels, enable, interrupt, free_at } = dma;
    let Video {
        clock: video_clock,
        phase,
        cursor,
        line,
        odd_field,
        hblank,
        vblank,
        lines,
        line_at,
        dots,
        dot_phase,
        start,
        columns,
        rows,
        mode,
        off,
        frames,
        frame_done,
    } = video;
    let Gpu {
        done_at,
        queue,
        packet,
        received,
        needs,
        points,
        upload,
        download,
        row,
        settings,
        irq: gpu_irq,
        direction,
        latch,
        commands,
        reads: _,
    } = gpu;

    let mut out = Vec::new();
    let hex = |value: u32| format!("{value:08X}");
    let mut array = |name: &str, end: &str, values: &[u32]| {
        for (i, value) in values.iter().enumerate() {
            out.push((format!("{name}{i}{end}"), hex(*value)));
        }
    };
    array("r", "", gpr);
    array("icache.tag[", "]", &icache.tags);
    array("icache.code[", "]", &icache.code);
    array("memory_control[", "]", memory_control);
    array("gte.data[", "]", data);
    array("gte.control[", "]", control);
    array("dma.address[", "]", &channels.map(|c| c.address));
    array("dma.count[", "]", &channels.map(|c| c.count));
    array("dma.control[", "]", &channels.map(|c| c.control));
    array("video.columns[", "]", columns);
    array("video.rows[", "]", rows);
    array("gpu.packet[", "]", packet);
    array("gpu.settings[", "]", settings);
    for (name, value) in [
        ("hi", hi),
        ("lo", lo),
        ("pc", pc),
        ("next_pc", next_pc),
        ("branch", branch),
        ("branch_pc", branch_pc),
        ("load_reg", load_reg),
        ("load_value", load_value),
        ("bus_error", bus_error),
        ("sr", sr),
        ("cause", cause),
        ("epc", epc),
        ("bad_vaddr", bad_vaddr),
        ("tar", tar),
        ("dcic", dcic),
        ("bpc", bpc),
        ("bpcm", bpcm),
        ("bda", bda),
        ("bdam", bdam),
        ("bcc", bcc),
        ("ram_control", ram_control),
        ("irq.stat", &irq.stat),
        ("irq.mask", &irq.mask),
        ("dma.enable", enable),
        ("dma.interrupt", interrupt),
        ("video.start", start),
        ("video.mode", mode),
        ("video.off", off),
        ("gpu.latch", latch),
    ] {
        out.push((name.into(), hex(*value)));
    }
    for (name, value) in [
        ("clock", clock),
        ("muldiv_ready", muldiv_ready),
        ("instructions", instructions),
        ("gte.pending_count", pending_count),
        ("gte.ready_at", ready_at),
        ("gte.commands", gte_commands),
        ("dma.free_at", free_at),
        ("video.clock", video_clock),
        ("video.phase", phase),
        ("video.lines", lines),
        ("video.frames", frames),
        ("video.line_at", line_at),
        ("video.dots", dots),
        ("video.dot_phase", dot_phase),
        ("due.video", &due.video),
        ("due.timers", &due.timers),
        ("due.dma", &due.dma),
        ("due.port", &due.port),
    ] {
        out.push((name.into(), value.to_string()));
    }
    for (name, value) in [
        ("video.cursor", cursor),
        ("video.line", line),
        ("gpu.received", received),
        ("gpu.needs", needs),
        ("gpu.direction", direction),
    ] {
        out.push((name.into(), value.to_string()));
    }
    for (name, value) in [
        ("video.odd_field", odd_field),
        ("video.hblank", hblank),
        ("video.vblank", vblank),
        ("video.frame_done", frame_done),
        ("gpu.irq", gpu_irq),
        ("program_due", program_due),
    ] {
        out.push((name.into(), value.to_string()));
    }
    for (n, Channel { begun, waits_until, served, .. }) in channels.iter().enumerate() {
        let progress = format!("begun {begun}, waits until {waits_until}, served {served}");
        out.push((format!("dma.progress[{n}]"), progress));
    }
    for (n, counter) in timers.counters.iter().enumerate() {
        out.push((format!("timer[{n}]"), format!("{counter:X?}")));
    }
    for (n, write) in pending.iter().enumerate() {
        out.push((format!("gte.pending[{n}]"), format!("{write:X?}")));
    }
    out.push(("port".into(), format!("{port:X?}")));
    for (n, card) in cards.iter().enumerate() {
        let flag = card.as_ref().map(|card| card.flag);
        out.push((format!("card {}.flag", n + 1), format!("{flag:X?}")));
    }
    out.push(("gpu.done_at".into(), format!("{done_at:?}")));
    out.push(("gpu.queue".into(), format!("{queue:X?}")));
    out.push(("gpu.points".into(), format!("{points:?}")));
    out.push(("gpu.upload".into(), format!("{upload:?}")));
    out.push(("gpu.download".into(), format!("{download:?}")));
    out.push(("gpu.row".into(), format!("{row:X?}")));
    out.push(("gpu.commands".into(), format!("{commands:?}")));
    out.push(("interrupts".into(), format!("{interrupts:X?}")));
    out.push(("stop".into(), format!("{stop:?}")));
    out.push(("text".into(), format!("{:?}", String::from_utf8_lossy(text))));
    out
}
