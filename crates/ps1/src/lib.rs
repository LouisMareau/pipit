//! PlayStation emulation core, still being built: the processor with its geometry
//! coprocessor (`pipit-mips`), memory, interrupts, DMA, counters, the clock of the
//! screen and the graphics chip, running console programs that print text and draw
//! into video memory, of which a part is shown, with a controller and memory cards.
//! There is no sound or disc. A console can start on Pipit's own BIOS
//! ([`Ps1::with_bios`]).
//!
//! The design and its reasons are in `docs/research/ps1-core-design.md`,
//! `ps1-video-design.md` and `ps1-3d-design.md` there, the sources in
//! `docs/sources.md`. Comments name them briefly: "psx-spx", and "nugget" for what
//! its tests measured on consoles or expect.

mod bios;
pub mod card;
pub mod compare;
pub mod dma;
mod events;
pub mod exe;
pub mod gpu;
pub mod irq;
pub mod memory;
mod placeholders;
pub mod report;
pub mod requests;
mod screen;
mod sio;
pub mod speed;
mod standin;
pub mod timers;
pub mod video;

pub use card::Card;
pub use exe::ExeError;
pub use gpu::{Renderer, Software, Vram};
pub use memory::Bus;
pub use pipit_common::snapshot::StateError;
pub use pipit_mips::{Backend, Config, Cpu, Grain, Interpreter};
pub use requests::Requests;
pub use screen::Picture;
pub use standin::Stop;

use exe::Program;
use memory::{Bios, ROM_SIZE};
use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

const STATE_FORMAT: snapshot::Format = snapshot::Format { magic: *b"PIPS", version: 4 };

/// Everything a save state holds. There is deliberately no place in it for a
/// backend or a renderer: what they keep can always be made again.
#[derive(Serialize, Deserialize)]
pub struct Machine {
    pub cpu: Cpu,
    pub bus: Bus,
}

/// A whole PlayStation, running its processor with `B` and drawing with `R`.
///
/// Rule: `machine` and the memory arrays inside it stay at the same address as
/// long as the console exists, so that a translator can keep pointers to them.
pub struct Ps1<B = Interpreter, R = Software> {
    pub machine: Box<Machine>,
    pub backend: B,
    pub renderer: R,
    /// What was on the screen last. It is made anew, not saved.
    picture: Picture,
    /// Which program and BIOS this is, so that a state of another is refused.
    program_id: String,
}

impl Machine {
    /// Runs one step of `grain`, on until `until`, and then what is due beside the
    /// processor. A program that has stopped stays stopped, and time with it.
    #[inline]
    fn step<B: Backend<Bus>, R: Renderer>(
        &mut self,
        backend: &mut B,
        renderer: &mut R,
        until: u64,
        grain: Grain,
    ) {
        let Self { cpu, bus } = self;
        if bus.stop.is_none() {
            let (mut until, mut grain) = (until, grain);
            if bus.program_due {
                if exe::is_program_memory(cpu.pc) {
                    bus.program_due = false;
                    if let Some(program) = bus.program.take() {
                        program.start(cpu, bus);
                        bus.program = Some(program);
                    }
                    backend.reset();
                } else {
                    // Its first instruction there must not run.
                    (until, grain) = (0, Grain::Instruction);
                }
            }
            backend.run(&Config::PLAYSTATION, cpu, bus, until, grain);
            // A transfer can read what the processor has just had drawn, and the
            // processor what a transfer has.
            bus.draw(renderer);
            bus.run_events(&mut cpu.clock, renderer);
            if bus.stop.is_some() {
                // Time ends here, but what was sent is still drawn.
                bus.finish_drawing(renderer);
            }
        }
    }
}

impl Ps1 {
    /// A console with a program file (`PS-X EXE`) loaded, run by the interpreter.
    pub fn new(program: &[u8]) -> Result<Self, ExeError> {
        Self::with_backend(program, Interpreter)
    }

    /// A console that starts in its ROM, on Pipit's own BIOS, which loads the
    /// program, enters it and answers its requests. Those it does not know are in
    /// [`Ps1::unknown_requests`].
    pub fn with_bios(program: &[u8]) -> Result<Self, ExeError> {
        let mut machine = Box::new(Machine { cpu: Cpu::new(), bus: Bus::new() });
        machine.bus.rom = bios::rom();
        machine.bus.bios = Bios::Pipit;
        machine.bus.program = Some(Program::read(program)?);
        let program_id = with_rom(program, &machine.bus.rom[..]);
        Ok(Self::assemble(machine, Interpreter, Software, program_id))
    }

    /// A console that starts on the player's own BIOS file, `image`, in place of
    /// Pipit's. There is no disc drive to start the program from, so it is put in
    /// place when that BIOS first runs code where programs begin (PSF-1017).
    pub fn with_own_bios(program: &[u8], image: &[u8]) -> Result<Self, ExeError> {
        if image.len() != ROM_SIZE {
            return Err(ExeError::NotABios { found: image.len() });
        }
        let mut machine = Box::new(Machine { cpu: Cpu::new(), bus: Bus::new() });
        machine.bus.rom.copy_from_slice(image);
        machine.bus.bios = Bios::Player;
        machine.bus.program = Some(Program::read(program)?);
        machine.bus.program_due = true;
        let program_id = with_rom(program, image);
        Ok(Self::assemble(machine, Interpreter, Software, program_id))
    }
}

/// Names a program and the BIOS under it for save states, by their hashes only.
fn with_rom(program: &[u8], rom: &[u8]) -> String {
    format!("EXE-{:08X} BIOS-{:08X}", fnv1a(program), fnv1a(rom))
}

impl<B: Backend<Bus>> Ps1<B> {
    pub fn with_backend(program: &[u8], backend: B) -> Result<Self, ExeError> {
        Self::with_parts(program, backend, Software)
    }
}

impl<B: Backend<Bus>, R: Renderer> Ps1<B, R> {
    pub fn with_parts(program: &[u8], backend: B, renderer: R) -> Result<Self, ExeError> {
        let mut machine = Box::new(Machine { cpu: Cpu::new(), bus: Bus::new() });
        standin::install(&mut machine.bus);
        let Machine { cpu, bus } = &mut *machine;
        Program::read(program)?.start(cpu, bus);
        cpu.gpr[31] = standin::RETURNED;
        let program_id = format!("EXE-{:08X}", fnv1a(program));
        Ok(Self::assemble(machine, backend, renderer, program_id))
    }

    fn assemble(machine: Box<Machine>, backend: B, renderer: R, program_id: String) -> Self {
        let mut console =
            Self { machine, backend, renderer, picture: Picture::default(), program_id };
        console.take_picture();
        console
    }

    /// The same console, from here on drawing with another renderer.
    pub fn with_renderer<S: Renderer>(mut self, renderer: S) -> Ps1<B, S> {
        self.renderer.sync(&mut self.machine.bus.vram);
        let Self { machine, backend, picture, program_id, .. } = self;
        Ps1 { machine, backend, renderer, picture, program_id }
    }

    /// Runs one step: an instruction, or an exception raised in front of one.
    /// A program that has stopped stays stopped.
    #[inline]
    pub fn step(&mut self) -> Option<Stop> {
        self.machine.step(&mut self.backend, &mut self.renderer, 0, Grain::Instruction);
        self.machine.bus.stop
    }

    /// Runs until the program stops, for at most `max_instructions` steps.
    pub fn run(&mut self, max_instructions: u64) -> Stop {
        for _ in 0..max_instructions {
            if let Some(stop) = self.step() {
                return stop;
            }
        }
        self.machine.bus.stop.unwrap_or(Stop::Limit)
    }

    /// Runs until vertical blanking has begun `frames` times or the program stops,
    /// for at most `max_instructions` steps.
    pub fn run_frames(&mut self, frames: u32, max_instructions: u64) -> Stop {
        let mut left = frames;
        for _ in 0..max_instructions {
            if left == 0 {
                break;
            }
            let before = self.machine.bus.video.vblank;
            if let Some(stop) = self.step() {
                return stop;
            }
            left -= u32::from(!before && self.machine.bus.video.vblank);
        }
        self.machine.bus.stop.unwrap_or(Stop::Limit)
    }

    /// Runs to the end of the picture on its way, where vertical blanking begins,
    /// and takes it. A field without vertical blanking ends one too, so this always
    /// returns. A program that stops, or has, leaves the picture as it was.
    pub fn run_frame(&mut self) -> Option<Stop> {
        let frames = self.machine.bus.video.frames;
        while self.machine.bus.video.frames == frames {
            // To the next thing that happens beside the processor.
            self.machine.step(&mut self.backend, &mut self.renderer, u64::MAX, Grain::Instruction);
            if self.machine.bus.stop.is_some() {
                return self.machine.bus.stop;
            }
        }
        self.take_picture();
        None
    }

    /// Takes the picture that is on the screen now, for [`Ps1::picture`].
    pub fn take_picture(&mut self) {
        self.renderer.sync(&mut self.machine.bus.vram);
        self.picture.update(&self.machine.bus.video, &self.machine.bus.vram);
    }

    /// The picture taken last. Its size can change from one to the next.
    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// Pictures in a second, which follows the mode the program chose.
    pub fn frame_rate(&self) -> f64 {
        self.machine.bus.video.frame_rate()
    }

    /// The bytes the program printed since the last call.
    pub fn take_text(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.machine.bus.text)
    }

    /// Sets the buttons held on the pad in `slot`, 0 or 1: the 16 bits of PSF-3104
    /// in that order, but 1 for pressed. Nothing happens where no pad is.
    pub fn set_keys(&mut self, slot: usize, pressed: u16) {
        if let Some(pad) = &mut self.machine.bus.port.pads[slot] {
            pad.pressed = pressed;
        }
    }

    /// Plugs a digital pad into `slot`, 0 or 1, or takes it out. A console starts
    /// with one in the first.
    pub fn plug_pad(&mut self, slot: usize, plugged: bool) {
        self.machine.bus.port.pads[slot] = plugged.then(Default::default);
        self.machine.bus.port.disturb();
    }

    /// Puts a memory card into `slot`, 0 or 1, in place of the one there. A console
    /// starts with an empty, formatted one in the first.
    pub fn insert_card(&mut self, slot: usize, card: Option<Card>) {
        self.machine.bus.cards[slot] = card;
        self.machine.bus.port.disturb();
    }

    /// The content of the memory card in the first slot, which is what a program's
    /// save is.
    pub fn save_data(&self) -> Option<&[u8]> {
        self.machine.bus.cards[0].as_ref().map(Card::bytes)
    }

    /// Puts a card with this content into the first slot. Returns `false`, and
    /// changes nothing, if it has not the size of a card.
    pub fn load_save_data(&mut self, data: &[u8]) -> bool {
        let card = Card::from_bytes(data);
        let is_card = card.is_some();
        if is_card {
            self.insert_card(0, card);
        }
        is_card
    }

    /// Whether the card in the first slot has changed since the last call, by the
    /// program or because a state with another content was loaded.
    pub fn take_save_dirty(&mut self) -> bool {
        self.machine.bus.cards[0].as_mut().is_some_and(Card::take_changed)
    }

    /// The requests Pipit's BIOS did not know, since the console was made.
    pub fn unknown_requests(&self) -> &Requests {
        &self.machine.bus.unknown
    }

    /// Video memory with everything drawn in it.
    pub fn vram(&mut self) -> &Vram {
        self.renderer.sync(&mut self.machine.bus.vram);
        &self.machine.bus.vram
    }

    pub fn save_state(&mut self) -> Vec<u8> {
        self.renderer.sync(&mut self.machine.bus.vram);
        let mut out = Vec::new();
        snapshot::write_into(&STATE_FORMAT, &self.program_id, &*self.machine, &mut out);
        out
    }

    /// A hash of the whole machine state, to check that two emulations agree.
    pub fn state_hash(&mut self) -> u64 {
        self.save_state().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
    }

    /// Restores a state of the same program. One that cannot be read leaves the
    /// console as it was.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        let restored: Machine = snapshot::read(&STATE_FORMAT, &self.program_id, data)?;
        self.machine.cpu = restored.cpu;
        self.machine.bus.restore(restored.bus);
        self.backend.reset();
        self.renderer.reset();
        self.take_picture();
        Ok(())
    }

    /// The processor registers, for people.
    pub fn registers(&self) -> String {
        const NAMES: [&str; 32] = [
            "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5",
            "t6", "t7", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1",
            "gp", "sp", "fp", "ra",
        ];
        let c = &self.machine.cpu;
        let mut out = String::new();
        for (i, (name, value)) in NAMES.iter().zip(c.gpr).enumerate() {
            out += &format!("{name:>4}={value:08X}{}", if i % 8 == 7 { "\n" } else { " " });
        }
        out + &format!(
            "  pc={:08X}   hi={:08X}   lo={:08X}   sr={:08X} cause={:08X}  epc={:08X}\n\
             {} instructions, {} cycles",
            c.pc, c.hi, c.lo, c.sr, c.cause, c.epc, c.instructions, c.clock
        )
    }

    /// The instruction about to run, as it is in memory (the cache may hold an
    /// older one), and the registers that are not 0.
    pub fn trace_line(&self) -> String {
        let c = &self.machine.cpu;
        let opcode = self.machine.bus.peek_word(c.pc).unwrap_or(0);
        let mut line = format!("{:08X} {opcode:08X}", c.pc);
        for (i, value) in c.gpr.iter().enumerate().filter(|(_, &value)| value != 0) {
            line += &format!(" r{i}={value:X}");
        }
        line
    }
}

/// The 32-bit FNV-1a hash: starting value and multiplier are the algorithm's own.
fn fnv1a(data: &[u8]) -> u32 {
    data.iter().fold(0x811C_9DC5, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}
