# PlayStation processor stage: design and acceptance criteria

Dated 2026-12-27. Written by Solder for card F-350, after [ps1-test-programs.md](ps1-test-programs.md). This is a design: no PlayStation code exists yet. Every name and signature below is proposed; the builder may adjust a signature, but not a rule marked **Rule** without saying so on the card.

## Answer

- **Two crates.** `crates/mips` is the processor alone, usable again for the PlayStation 2's second processor. `crates/ps1` is the console around it: memory map, interrupts, program loader, text output, save states.
- **All guest state is plain numbers at fixed places.** Registers, cache and memory are flat arrays that never move while a console exists, so a WebAssembly translator can address them directly later.
- **The way of running code is a separate, replaceable part**, the *backend*. It holds no console state, so it cannot get into a save state. The interpreter is the first backend and the reference.
- **The delay and exception rules below were tried** in a throwaway model against all 55,000 SingleStepTests r3000 cases: every one matched. That shows agreement with one emulator, not with a console.
- **Expected first results:** r3000 1,000 of 1,000 in all 55 files, `cpu` 23 of 23, `load-delay` 8 of 8, `icache` 19 of 24. The five missing ones need devices of later cards. The nugget numbers are predictions from reading the tests; nothing has run yet.
- **`icache` cannot hang** with the placeholders listed here: a working DMA channel 6, a graphics status that always reads ready, and quiet registers for the missing devices.
- **The processor manual is chosen:** the IDT MIPS software developer's guide, confirmed on the site of Renesas, with IDT's instruction reference beside it.

## Sources and which one wins

| Order | Source | Used for |
|-------|--------|----------|
| 1 | nugget's tests and the `RESULTS.md` files beside them, at commit `8c5f24f27c648ca947f102cf0ec603de82d72a15` | behaviour measured on named consoles |
| 2 | psx-spx `stable` (read at commit `6d7d1bc106a7e0b616b0330fe58401ab1ba57f0f`, 2026-10-08): CPU specifications, memory map, memory control, interrupts, DMA channels, unpredictable things, the program file header | everything PlayStation-specific |
| 3 | IDT software developer's guide and IDT instruction reference | the R30xx in general, instruction encodings |
| 4 | SingleStepTests r3000 | a cross-check only |

**Rule:** facts are restated in our own words and no text is copied. A constant gets a comment saying what it is and which source it comes from. No emulator source is opened.

### The manual

| | |
|---|---|
| Title | IDT MIPS Microprocessor Family Software Developer's Guide, September 2000 |
| Link | <https://www.renesas.com/en/document/mas/idt-mips-software-developers-guide-vol-1> |
| Confirmed | 2026-12-27: the link is on Renesas's own site and serves the PDF directly; title and date read from its cover; SHA-256 `9fb655b40b4c340a341a406217c7a4afd0a84039b0ed743e5e4ddfcdc7ee5bee` |
| Useful parts | chapter 3 (status, cause and the other system registers), chapter 4 (exceptions), chapter 5 (cache isolation), chapter 13 (hazards) |
| Companion | [instruction reference](https://www.renesas.com/en/document/mas/idt-assembler-software-reference-guide-vol-2), version 3.0, December 1998, SHA-256 `124b082bf981ba77a176db9fb1c88182b869e9ddedd7863028494520b7482892`: every instruction, and the MIPS I encoding table 3.2 |
| Licence | copyright IDT, no licence granted: facts only |

It describes IDT's processors, not Sony's. On the points where they differ (the cache control register, cache isolation, address translation), sources 1 and 2 win.

### Where the sources disagree

| Point | Sources | Decision |
|-------|---------|----------|
| A cache miss on a line whose address matches | psx-spx says in one place that the whole line is refilled; nugget `late_entry_keeps_earlier_words` expects the words before the entry point to stay | fill from the entered word to the end of the line |
| How much a miss in ROM fills | psx-spx describes only the RAM burst; nugget `rom_is_cached` expects only the words that ran | the bus says how many words it delivered |
| Upper bits of a cache tag read | psx-spx: leftover code bits; nugget `bcc-store`, measured: 0 | 0 |
| Address saved for a data bus error | psx-spx: the instruction itself; nugget `bus-boundary`, four models: the instruction after it | the instruction after it |
| CAUSE bits 28–29 on ordinary exceptions | r3000 data copies them from the opcode; psx-spx and IDT give them a meaning only for "coprocessor unusable" | 0 except for that exception; the r3000 runner ignores them |
| Isolated byte and halfword stores | IDT: they invalidate the line; nugget `bcc-store`, measured with tag mode on: they write the tag like a word store | as measured. Without tag mode, nugget `isc-bus` measured on five consoles that they replace the whole code word, like a word store |
| Isolated stores with control register bit 11 clear (cache off) | nugget `isc-bus`, measured on five consoles with `0001E188h`, so tag mode off: the cache stays untouched. With tag mode on and bit 11 clear it measured nothing | **known difference:** Pipit still writes the code word |

## Who owns what

| `crates/mips` (package `pipit-mips`) | `crates/ps1` (package `pipit-ps1`) |
|---|---|
| registers, delays, all R3000A instructions | RAM, scratchpad, ROM area, memory map |
| system coprocessor (COP0), exceptions, interrupt entry | interrupt controller (`I_STAT`, `I_MASK`) |
| instruction cache and its control register `FFFE0130h` | what each memory access costs |
| multiply and divide timing | DMA channel 6 and the device placeholders |
| the `Bus` and `Backend` traits, the interpreter | program loader, text output, stand-in calls, test report parser |
| the coprocessor 2 hooks | coprocessor 2 registers (later the GTE) |
| | save states, the comparison of two runs |

`pipit-mips` depends on `serde` and `pipit-common` (for its serde helpers on large arrays) and nothing else. Files: `lib.rs` (state, configuration, traits), `cop0.rs`, `icache.rs`, `interpreter.rs`.

`pipit-ps1` files: `lib.rs` (the `Ps1` type), `memory.rs`, `irq.rs`, `dma.rs`, `placeholders.rs`, `exe.rs`, `standin.rs`, `report.rs`, `compare.rs`.

### Options for the PlayStation 2

```rust
pub struct Config {
    /// Cycles per second. 33_868_800 on a PlayStation (44,100 Hz × 300h).
    pub clock_hz: u32,
    /// What the processor revision register reads (2 on a PlayStation).
    pub prid: u32,
    /// Whether something answers as coprocessor 2.
    pub cop2: bool,
}
```

The interpreter counts cycles and never uses `clock_hz`; it is there for whoever turns cycles into seconds. With `cop2` false, every coprocessor 2 instruction raises "coprocessor unusable". No PlayStation 2 value is written down in this stage.

## Flat state

```rust
#[repr(C)]
pub struct Cpu {
    pub gpr: [u32; 32],
    pub hi: u32, pub lo: u32,
    pub pc: u32,          // the instruction about to run
    pub next_pc: u32,     // the one after it: the branch target inside a taken delay slot
    pub branch: u32,      // is `pc` a delay slot? 0 no, 1 branch not taken, 2 taken
    pub branch_pc: u32,   // address of that branch
    pub load_reg: u32,    // register a load is on its way to, 0 = none
    pub load_value: u32,
    pub bus_error: u32,   // 1 = a data bus error is waiting to be raised
    pub sr: u32, pub cause: u32, pub epc: u32, pub bad_vaddr: u32, pub tar: u32,
    pub dcic: u32, pub bpc: u32, pub bpcm: u32, pub bda: u32, pub bdam: u32,
    pub bcc: u32,         // FFFE0130h
    pub clock: u64,       // cycles since power-on
    pub muldiv_ready: u64,// clock at which HI and LO can be read
    pub instructions: u64,
    pub icache: ICache,   // tags: [u32; 256], code: [u32; 1024]
}
```

`Config` sits beside this struct, not inside it, because it never changes.

- RAM is `Box<[u8; 2 MB]>`, the scratchpad `Box<[u8; 1 KB]>`, the ROM area `Box<[u8; 512 KB]>`. They are public fields of a concrete `Bus` struct, little-endian, with no trait object in between.
- The console is `Ps1<B = Interpreter> { machine: Box<Machine>, backend: B, … }` with `Machine { cpu: Cpu, bus: Bus }`. The machine is boxed so that moving a `Ps1` does not move its state.
- **Rule: an address never changes while a console exists.** `load_state` therefore copies into the existing arrays. It must not do what `Nds::load_state` does (`*self = restored`), which replaces the boxes.
- **Rule: every write to RAM goes through one function in `memory.rs`**, for the processor, DMA and the loader alike. A translator will need to count writes per 4 KB page there. Do not add the counter now.
- A unit test pins the layout with `core::mem::offset_of!` for the first and last fields and the cache arrays, so that a reordering is noticed.

## The bus

```rust
pub trait Bus {
    /// `addr` is the program's full address and the lowest byte touched; width is 1 to 4 bytes.
    fn read(&mut self, clock: &mut u64, addr: u32, width: u32) -> Result<u32, BusError>;
    /// `value` is the whole register, shifted so that its low byte belongs at `addr`.
    fn write(&mut self, clock: &mut u64, addr: u32, width: u32, value: u32) -> Result<(), BusError>;
    /// Reads up to `want` words from `addr` for the instruction fetch; returns how many came.
    fn fetch(&mut self, clock: &mut u64, addr: u32, want: u32, out: &mut [u32; 4]) -> Result<u32, BusError>;
    /// The interrupt controller's output.
    fn irq_line(&self) -> bool;
    /// A `break` instruction: true when the machine handled it, false to raise the exception.
    fn breakpoint(&mut self, cpu: &mut Cpu, opcode: u32) -> bool { false }
    // Coprocessor 2: data and control registers, commands. The defaults read 0 and do nothing.
    fn cop2_read(&mut self, clock: &mut u64, reg: u32, control: bool) -> u32 { 0 }
    fn cop2_write(&mut self, clock: &mut u64, reg: u32, control: bool, value: u32) {}
    fn cop2_command(&mut self, clock: &mut u64, command: u32) {}
}
```

This follows `pipit_arm::Bus`: a generic parameter, so calls are resolved at compile time, with the coprocessor as methods.

- The bus receives the **full** address, not a physical one. The console decides which regions exist: the scratchpad is not reachable through `A0000000h`, for example, and the r3000 test runner needs all 32 bits as plain memory.
- `write` gets the whole register because narrow stores to some PlayStation registers write all 32 bits. RAM takes only `width` bytes.
- Width 3 comes only from `LWL`, `LWR`, `SWL` and `SWR`.
- The cache control register at `FFFE0130h` is handled inside `pipit-mips`, before the bus is asked, since the cache cannot work without it. Its value after start-up is `0001E988h`. Only word stores and word, low-half and low-byte loads need to work.

## Processor behaviour

### One step

1. If a data bus error is waiting, raise it now, before the next instruction. Else, if an interrupt is due, raise that. Either way a load on its way reaches its register first.
2. If `pc` is not a multiple of 4, or is outside the user area in user mode, raise an address error. Else fetch; a failed fetch is an instruction bus error at `pc`.
3. Advance: the current instruction is `pc`; `pc` becomes `next_pc`; `next_pc` becomes the new `pc + 4`. Remember `branch` and `branch_pc` as the current instruction's own, then clear `branch`.
4. Execute, reading registers as they are, so a load still on its way is not seen.
5. Put the load that was on its way into its register, **unless** this instruction wrote that register or starts another load to it. This happens even when the instruction raises an exception.
6. Register 0 is 0 again.

### Branches

- A branch sets `next_pc` and marks the next instruction as its delay slot, taken or not.
- Its offset counts from the address of **the instruction that will run in its delay slot**, which is `pc` after step 3. Normally that is the branch's own address plus 4. For a branch that sits in the delay slot of a taken one, it is the first branch's target. A jump takes its top four bits from the same place.
- A linking branch stores the address after its delay slot, which is `next_pc` after step 3. `BLTZAL` and `BGEZAL` link even when not taken, and test their register's value from before the link.
- In the REGIMM group, bit 0 of the `rt` field picks "less than zero" or "at least zero", and the branch links only when the upper four bits are `1000`. All 32 values occur in the r3000 data.
- A jump to an address that is not a multiple of 4 succeeds; the fetch there raises the address error.

### Loads

- `LWL` and `LWR` merge into the value on its way when it goes to the same register, else into the register. That is what makes a pair work without a gap.
- A move from a coprocessor (`MFC0`, `MFC2`, `CFC2`) behaves like a load.
- A load to register 0 still reads the bus and is then dropped.

### Exceptions

| Point | Rule |
|-------|------|
| Vector | `80000080h`, or `BFC00180h` when SR bit 22 is set |
| SR | the two-bit pairs in bits 0–5 move up by one, and bits 0–1 become 0 |
| EPC | the instruction, or `branch_pc` when it sits in a delay slot |
| CAUSE | code in bits 2–6; bit 31 in a delay slot, bit 30 when that branch is taken; bits 28–29 only for "coprocessor unusable"; bits 8–9 are kept |
| TAR | set to the branch target when the delay slot belongs to a taken branch |
| BadVaddr | set by address errors only |
| Afterwards | the instruction's own result and load are dropped, `branch` is cleared, a block ends |

- `branch_pc` is needed because "address minus 4" is wrong for a delay slot reached through a jump (nugget `cpu_SYSCALL_in_nested_delay_slot`).
- Overflow (`ADD`, `ADDI`, `SUB`) leaves the target register alone. Misaligned loads raise code 4, stores code 5, without touching the bus.
- A **data bus error** is only noted when the access fails. It is raised in step 1 of the next instruction, so EPC is the address after the access, as measured on four console models. What happens when the access itself sits in a delay slot was not measured; the rule above then applies unchanged.
- An **interrupt** is due when SR bit 0 is set and SR bits 8–15 and CAUSE bits 8–15 have a bit in common. CAUSE bit 10 is not stored: it *is* the bus's interrupt line. Bits 11–15 are always 0. A write to CAUSE bits 8–9 takes effect before the next instruction.
- For the GTE card: an interrupt that arrives in front of a coprocessor 2 command must let the command run first while EPC still points at it. There are no commands in this stage, so leave a comment at step 1.

### System coprocessor registers

- SR keeps the bits of mask `F04FFF3Fh`; the others read 0 (nugget `cop0-sr`, five models).
- Registers 0, 1, 2, 4 and 10, `CFC0`, `CTC0` and the TLB commands raise "reserved instruction". `LWC0` and `SWC0` raise "coprocessor unusable" unless SR bit 28 is set, in kernel mode too. So do the branches `BCzF` and `BCzT` of any coprocessor that is off; when it is on its condition reads false, so the first always branches and the second never does (nugget `cop-branch`). Registers 16–31 read 0; consoles return leftovers there.
- Coprocessors 1 and 3 raise "coprocessor unusable" unless their SR bit is set; then they read 0 and do nothing. Coprocessor 2 needs SR bit 30 and `Config::cop2`.
- User mode (SR bit 1): any access at or above `80000000h` is an address error, and COP0 instructions need SR bit 28.
- The breakpoint registers (3, 5, 7, 9, 11) store values and never trigger. Say so in the code.

### Instruction cache

- 256 lines of four words. The line is address bits 4–11. A tag is the physical page (address bits 12–28) and address bit 29, plus one valid bit per word in bits 0–3. Bit 29 is there because a tag written through `A0000000h` does not match a read through `80000000h` (nugget `bcc-store`, five models).
- The physical address is the program's address with the top three bits cleared, **before** RAM mirroring: the mirror 2 MB further on is a different page (nugget `aliases`).
- Code in `00000000h`–`1FFFFFFFh` and `80000000h`–`9FFFFFFFh` is cached when bit 11 of the control register is set. All other code goes to the bus, one word at a time; without this limit, an address such as `20000000h` could hit a line that belongs to RAM.
- Hit: page matches and the word's valid bit is set; the word comes from the cache even when memory has changed since.
- Miss: ask the bus for the words from this one to the end of the line. When the control register's bits 8–9 are 0 and the miss is at word 0, ask for two. Store the words that came. If the page matched, add their valid bits; if not, replace the tag. RAM delivers all words asked for; ROM and expansion deliver one.
- Stores and DMA never touch the cache.
- **Isolation** (SR bit 16): loads and stores go to the cache and never to the bus, whatever the address. With control bit 2 set they reach the tag: a store writes its low four bits as valid bits and the page from the *address*; a load returns the valid bits, plus bit 4 when the page matches, and 0 above. With bit 2 clear they reach the code word picked by address bits 2–11, and the tag stays as it was.

## Time

This stage only needs time that moves, repeats exactly and is charged in one place. Nothing in it reads the clock except multiply and divide.

| Cost | Cycles | Source |
|------|--------|--------|
| every instruction | 1 | psx-spx |
| read from RAM | 6 more | psx-spx |
| `MULT`, `MULTU` until HI and LO are ready | 6, 9 or 13, by the size of `rs` | psx-spx |
| `DIV`, `DIVU` until HI and LO are ready | 36 | psx-spx |
| cache hit, scratchpad, stores | 0 more | simplification: the write queue is not modelled |
| uncached fetch, ROM, device registers | 6 more | **placeholder** |
| cache fill | 6, plus 1 for each further word | **placeholder** |
| DMA channel 6 | 1 per word | psx-spx |

Memory costs live in one table in `crates/ps1/src/memory.rs`, with the placeholders marked. The timing card replaces the table, not the core.

**How time can be charged per block later.** `clock` is in the processor state and each bus call receives it, so the cost of an instruction has two parts: a fixed part known from the opcode, and a part known only while running (bus waits, cache fills, waiting for HI and LO).

- **Rule: `clock` must be exact whenever a bus method is called and whenever a backend returns.** In between, a translator may add the fixed parts of many instructions in one go.
- **Rule: devices are driven from `clock`, never from a count of instructions or calls.**

## Backends and grain

```rust
pub trait Backend<B: Bus> {
    /// Runs at least one step, and on until `cpu.clock >= until`, checked at each grain boundary.
    fn run(&mut self, config: &Config, cpu: &mut Cpu, bus: &mut B, until: u64, grain: Grain);
    /// Memory was replaced from outside (a state or program was loaded): forget everything derived from it.
    fn reset(&mut self) {}
}
pub enum Grain { Instruction, Block }
pub struct Interpreter;   // implements Backend<B> for every B
```

A translator will implement `Backend<pipit_ps1::Bus>` only. It then sees the concrete memory arrays and can inline RAM access, while the interpreter stays generic. The choice of backend is a type parameter of `Ps1`; there is no `dyn`.

**Grain** says where interrupts, a waiting stop and `until` are looked at:

- `Instruction`: before every instruction. This is what Pipit runs in this stage.
- `Block`: only between blocks. The interpreter supports it so that it can be compared with a translator, which can only stop there.

A block ends after the first of these:

1. an instruction in a delay slot that is not itself a branch;
2. an exception, or a `break` handled by the machine;
3. a write to a COP0 register, `RFE`, or a store to `FFFE0130h`;
4. 64 instructions, unless the next one is a delay slot; then after that one.

`pipit-mips` has one public function that decides this from the opcode and the state, so that both sides share it. A data bus error is raised at the next instruction at either grain; for a block backend that means leaving the block early.

What a translator does about stale code in the cache is its own business. The contract is only that registers, cache, memory and clock are the same as the interpreter's at every boundary.

## Comparing two runs

`crates/ps1/src/compare.rs`, public, so that tests and later tools can use it:

```rust
pub fn compare<A, B>(program: &[u8], state: &[u8], reference: A, candidate: B, options: &Options) -> Result<Summary, Failure>
where A: Backend<Bus>, B: Backend<Bus>;
```

1. Build two consoles and load the same state into both.
2. Step both by one grain (`until` = clock + 1) and compare all of `Cpu`, the cache included, and all device state. This is cheap.
3. Every `options.full_every` steps (1,024 by default) and at the end, compare RAM and scratchpad as well, and keep a snapshot of the last point where everything was equal.
4. On **any** difference, go back to that snapshot and run again with a full comparison at every step. A register difference can come from a memory difference made earlier, so the first sighting is not trusted.
5. Report that step: its number, the address and opcode (for a block, all of its opcodes), and each differing item by name with both values: `r4`, `next_pc`, `clock`, `icache.tag[12]`, `ram[00012340]`.

`Failure` is a `Difference`, or a program or state that does not load. Memory differences are named by word.

Going back resets the backends, so a fault that lives in what a backend keeps (a stale translation) may not come back. The first sighting is then reported, with the last step known to be equal, instead of "no difference".

At `Grain::Block` the report can only name the block. A backend that supports `Instruction` gets the exact instruction.

The run ends after `options.max_steps`, or when the program stops; both must stop in the same step for the same reason.

## Save states

- `Format { magic: *b"PIPS", version: 1 }` through `crates/common/src/snapshot.rs`, unchanged. The magics `PIPT`, `PIPC` and `PIPD` are taken.
- Saved: `Machine`, which is the processor with its cache, RAM, scratchpad, interrupt controller, DMA and memory-control registers, coprocessor 2 registers and why the program stopped, if it did.
- Not saved: the ROM area, text already printed, and the backend. `Backend` does not require `Serialize`, and `Machine` has no field for one, so **translator state cannot be saved by accident**: it would not compile.
- `load_state` reads into a temporary machine, copies it into the existing arrays, then calls `backend.reset()`. A state that fails to load leaves the running console untouched.
- The `game_code` in the header is `EXE-` and eight hex digits of an FNV-1a hash of the program file, so that a state of another program is refused. Disc games will use their own number later.
- `state_hash()` as in the other cores.

## The console around it

### Memory map

RAM is 2 MB, repeated to 8 MB. Everything not listed is a bus error, for reads and writes. The regions in the first 512 MB are also seen at `80000000h` and `A0000000h`, except as noted.

| Address | What it is in this stage |
|---------|--------------------------|
| `00000000h`–`007FFFFFh` | RAM and its mirrors |
| `1F000000h`–`1F07FFFFh` | no cartridge: reads all ones, writes ignored |
| `1F800000h`–`1F8003FFh` | scratchpad; not at `BF800000h`, not executable |
| `1F801000h`–`1F801023h`, `1F801060h`–`1F801063h` | memory control: stores values, starts with those measured on consoles (nugget `bus-boundary`), has no effect |
| `1F801040h`–`1F80105Fh` | controller and serial ports: placeholder |
| `1F801070h`–`1F801077h` | `I_STAT`, `I_MASK` |
| `1F801080h`–`1F8010FFh` | DMA; the control registers are repeated 4 bytes further on |
| `1F801100h`–`1F80113Fh` | timers: placeholder |
| `1F801800h`–`1F801803h` | CD-ROM: placeholder |
| `1F801810h`–`1F801817h` | graphics: placeholder |
| `1F801820h`–`1F801827h` | video decoder: placeholder |
| `1F801C00h`–`1F801FFFh` | sound: placeholder |
| `1F802000h`–`1F8020FFh` | expansion ports: reads all ones, writes ignored |
| `1FA00000h`–`1FA00003h` | reads all ones, writes ignored |
| `1FC00000h`–`1FC7FFFFh` | ROM area: zeros, except as below; writes ignored |

`I_STAT`: a request sets a bit, writing 0 to a bit clears it, 11 bits exist. The interrupt line is `I_STAT & I_MASK != 0`, recomputed whenever either changes. No device requests an interrupt in this stage, so a function on the controller plus a unit test covers it.

### Placeholders, decided

All of them live in `placeholders.rs` and `dma.rs`, each with a comment naming the card that replaces it. Nothing else may pretend to be a device.

| Device | What it does now | Why |
|--------|------------------|-----|
| DMA channel 6 | **works**: writes the list downwards, each word holding the address of the word below it, the last one `00FFFFFFh`; a count of 0 means 65,536; then clears bits 24 and 28 | `icache` waits for ever otherwise, and `dma_keeps_stale_cache` needs the data |
| other DMA channels | when started and enabled in `DPCR`, clear bits 24 and 28 at once and move nothing | the test waits for bit 24 |
| DMA interrupt register | stores its value; no interrupt is raised | nothing here uses it |
| graphics status, `1F801814h` | reads `1C000000h`: ready for commands, for reading and for DMA | `icache` waits for bits 26 and 27 without a limit |
| graphics data, `1F801810h` | reads 0, writes ignored | |
| sound, CD-ROM, video decoder, timers, serial ports | read 0, writes ignored; **no bus error** | the test touches them and has its own time limits; an exception would end it |
| ROM area | zeros, plus "return" and "no operation" (`03E00008h`, `00000000h`) at `BFC10000h` | `rom_is_cached` looks for those two instructions. They are not taken from any BIOS |

With these, the `icache` cases expected to fail, all for "device not built yet", are `gpu_dma_keeps_stale_cache`, `mdec_dma_keeps_stale_cache`, `spu_dma_keeps_stale_cache`, `cdrom_dma_keeps_stale_cache` and `expansion_rom_is_cached`. **No placeholder may be tuned to make one of them pass.**

### Loading a program

`exe.rs`, for files starting with `PS-X EXE`:

- Reads from the 2,048-byte header: entry point (`10h`), `$gp` (`14h`), load address (`18h`), size (`1Ch`), area to clear (`28h`, `2Ch`), stack base and offset (`30h`, `34h`).
- Refuses, with a message that says which: a wrong marker, a file shorter than header plus size, an entry point that is not a multiple of 4, a load or clear area outside the 2 MB of RAM. It never panics on any input.
- Sets `$sp` and `$fp` to base plus offset, or `801FFFF0h` when both are 0; `$a0` = 1, `$a1` = 0; `$ra` = the stand-in's "returned" address; SR = `40000401h` (the value nugget measured at program start); an empty cache.

### Text output and the calls the tests need

`standin.rs` is **test scaffolding, not the start of Pipit's BIOS**. It holds only what the test-program note lists. The BIOS comes from its own card, written by someone who works from fact lists; they should read neither this file nor nugget's `common/`.

How it is reached: the loader puts one `break` instruction with a number of Pipit's own at `40h`, `80h`, `A0h`, `B0h`, `C0h` and at the "returned" address. The `Bus::breakpoint` hook recognises that number **at one of those physical addresses** and does the work in Rust; it is called after a load on its way has reached its register, and sets `pc` and `next_pc` itself. This replaces the test-program note's idea of catching `syscall` directly:

- the ordinary path stays free of address checks, for the interpreter and for a translator;
- a `syscall` raises a real exception and arrives at `80h` like on a console;
- a program that installs its own handler there, as `cpu` does, simply gets it, and puts our word back when it restores the old ones.

| Reached at | Call | Action |
|------------|------|--------|
| `80h`, code 8 | `syscall`, `$a0` = 1 or 2 | turn interrupts off or on in the saved SR bits; 1 returns in `$v0` whether they were on; return after the `syscall` |
| `80h`, code 9 | `break` with the 20-bit field `01000h` (opcode `0004000Dh`) | the program's end, with its exit code in `$a0` |
| `B0h`, `$t1` = `08h` | open event | returns -1 |
| `B0h`, `$t1` = `3Dh` | put character | adds `$a0` to the text |
| `A0h`, `$t1` = `3Fh` | formatted print | `%s`, `%d`, `%ld`, `%lx` with an optional `0` and width, and `%%`; prints anything else as it stands |
| `A0h`, `$t1` = `44h` | flush instruction cache | clears every valid bit |
| `A0h`, `$t1` = `3Ah` | exit | the program's end |
| "returned" | the program returned | the program's end |
| anything else | | stop, naming the call, or the exception with its code, EPC and BadVaddr |

`Ps1::run(max_instructions) -> Stop` returns why it ended:

```rust
pub enum Stop { Exited(u32), Returned, UnknownCall { vector: u32, function: u32 }, Exception { code: u32, epc: u32, bad_vaddr: u32 }, Limit }
```

`Ps1::take_text()` returns the bytes printed since the last call.

### The command

```text
pipit exe tests/roms/ps1/nugget/cpu.ps-exe
```

A command of its own, because `pipit run` counts frames and takes screenshots, and this stage has neither. `pipit run` on a `.ps-exe` file says to use `pipit exe`.

- Prints the program's text as it comes, without the terminal colour codes (`--raw` keeps them).
- Then one line: `Result: PASS, 23 of 23`, or `Result: FAIL, 19 of 24` followed by the names of the failed cases, or `Result: no test result` with the reason it stopped.
- Exit code 0 for a pass, 1 for a failed case, 2 for no result (limit, unknown call, exception, a file that is not a program, a program without a summary).
- Options: `--max-instructions N` (default 300,000,000; the builder checks that `icache` stays well below it), `--regs`, `--trace N` and `--trace-skip N` as in `pipit run`.

`report.rs` turns text into a result, for the command and the tests alike. After removing the colour codes:

- a case line is two spaces, then `✓` or `+` (passed), `X` or `-` (failed) or `o` (skipped), a space and the name. Names may appear with spaces instead of `_`; turn them back;
- the summary line is the one in the test-program note. Its numbers must agree with the case lines;
- a skipped case is not a pass. No summary means no result, whatever else was printed.

## Recorded results

One committed text file, `tests/expectations/ps1.txt`, read by the tests in `crates/ps1/tests/` and `crates/mips/tests/`:

```text
# suite    test                         result
r3000      ADD                          1000
r3000      SH                           1000
cpu        cpu_quiet                    pass
icache     gpu_dma_keeps_stale_cache    fail    graphics: not built yet
```

| What the run gives | Test outcome |
|--------------------|--------------|
| the same as recorded | passes |
| worse: a recorded pass fails, or a count is lower | **fails** |
| better | **fails**, asking to record it. Otherwise the gain could be lost again unnoticed |
| a case missing from the output, or one not in the file | **fails** |
| a line with `fail`, or a count below 1,000, without a reason | **fails** |

- `PIPIT_RECORD=1 cargo test -p pipit-mips -p pipit-ps1` writes improvements and new cases into the file. It **refuses to write a worse result**. Each suite is written by one test, so that parallel tests do not overwrite each other's lines. Lowering one is possible only by hand, where the reviewer sees it in the diff.
- A missing test file skips with a message that names the script to run. With `PIPIT_REQUIRE_PS1_TESTS=1`, which CI sets, it fails.
- The comparison is a small function without files, with its own unit tests for each row of the table. It is needed by two crates' tests: put it in `crates/common/src/expectations.rs`.
- Nothing stops someone from editing the file by hand and pushing. That is left to review.

### The r3000 runner

The data does contain exceptions: 5,468 of the 55,000 tests. The repository's README, the card and entry P4 of the sources inventory say otherwise. **They are run and must pass; none is filtered out.**

| Data | In Pipit |
|------|----------|
| PC | `pc` |
| branch slot, taken, target | `branch` = 0, 1 or 2; `next_pc` = the target when taken, else `pc + 4`; `branch_pc` = `pc - 4` |
| load target, value | `load_reg`, `load_value`; -1 is none |
| bus entries | the runner's own bus over a flat 32-bit space: reads are answered from the entries, writes recorded |
| not in the data | SR = 0, cache control = 0 (cache off), `cop2` off |

- Run one step, then compare the registers, HI, LO, EPC, TAR, `pc`, branch state, load state, and CAUSE.
- **Bus entries:** compare the bytes read and written, not the number or size of entries.
- **CAUSE:** ignore bits 8–15 (the data starts with random bits there, which hardware does not allow) and 28–29 (see "Where the sources disagree"). Bits 2–6, 30 and 31 are compared. Nothing else is masked.
- Compare the branch target only when the branch is taken: Pipit does not keep the target of a branch it will not follow.
- `SHL.json.bin` holds the **store halfword** instruction. Record it as `SH`; do not confuse it with the shifts, which are `SLL` and `SLLV`.

What this data does not cover, so the nugget programs or unit tests must: a delay slot of a branch that was not taken, a jump to an odd address, overflow in `ADDI`, coprocessor instructions, interrupts, bus errors and the cache.

## Acceptance criteria

All items: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace --release` pass; the Game Boy, GBA and DS tests give the same results as before; each new source is in `docs/sources.md` in the same change.

### `crates/mips` (`st_43a663e7`)

1. `cargo build --release -p pipit-mips --target wasm32-unknown-unknown` passes. No `dyn`, no `unsafe`, no mention of PlayStation 2 beyond the reason for `Config`.
2. r3000: 1,000 of 1,000 in all 55 files, with only the masks named above. Skips with a message when the files are absent.
3. Unit tests, each a few opcodes written in the test:
   - load delay; cancelled by a write and by a second load; `LWL` and `LWR` back to back; `MFC0` as a load;
   - a branch in a taken and in an untaken delay slot; link in a taken slot; `BLTZAL` on `$ra`, not taken;
   - every exception code the core can raise (0, 4 to 12), with EPC, CAUSE, SR and BadVaddr checked; each also in a delay slot where it can occur;
   - EPC of a nested delay slot; a jump to an odd address; `RFE`;
   - an interrupt by line and by software, masked and not, with a load on its way, and in front of a delay slot;
   - a data bus error reported at the next instruction;
   - cache: fill from each word at both sizes, one-word delivery, stale code, `80000000h` and `00000000h` sharing a line, the 2 MB mirror not sharing it, isolation with and without tag mode, uncached code;
   - coprocessor 2 switched off by SR and by `Config`;
   - `MFLO` waits for `MULT` and `DIV`;
   - block ends: each of the four rules.
4. The layout test for `Cpu`, and a serde round trip that gives an equal state.
5. `docs/sources.md`: the manual and its companion, the psx-spx pages used, the r3000 commit, nugget's measured results.

### `crates/ps1` and the command (`st_f8c37f61`)

1. Builds for `wasm32-unknown-unknown`. `crates/wasm` and the web app are not touched.
2. Memory map tests: mirrors, scratchpad not at `BF800000h`, a bus error in a gap, a narrow store to `I_MASK` writing the whole register.
3. Loader tests: a program made in the test loads; each refusal has a test; every truncation of a valid file is refused or loaded without a panic.
4. Save states: a small program written in the test (a loop with loads, branches, stores, a call and text output) is saved at an instruction with a load on its way and at one in a delay slot. Restored into a new console, it ends with the same `state_hash()` and text as the run that never stopped. A state of another program is refused, and a damaged one leaves the console as it was. Addresses of RAM and `Cpu` are the same before and after `load_state`.
5. `pipit exe` on the three nugget programs prints their text and a `Result:` line; the exit codes 0, 1 and 2 are each seen once. If `icache` prints no summary, the placeholders are wrong: that is a failure of this item, not a known failure to record.
6. `report.rs` tests: pass, fail, skipped, no summary, numbers that disagree, colour codes.
7. `.gitignore` gains `*.ps-exe` and `*.json.bin`.

### Comparison (`st_c35c67a8`)

1. Interpreter against interpreter: no difference, at both grains, on the test's own program to its end; on the nugget programs, when present, to their end (`cpu` 0.9 million instructions, `load-delay` 0.1, `icache` 3.2).
2. A faulty backend, defined in the test and wrapping the interpreter, is caught at the exact step with the right item named, for three faults: a wrong register result; a wrong byte stored that the program reads only thousands of steps later; one cycle too many.
3. The faulty backend needs no change in `crates/mips` or in `Machine`, which shows that a second backend can plug in.
4. A state saved by a console with the faulty backend type, before its fault, is byte for byte the state of the interpreter's console.

### Tests in CI (`st_9112b893`)

1. Fetching and building as in the test-program note, with its "no BIOS source" checks. CI sets `PIPIT_REQUIRE_PS1_TESTS=1`; removing a test file makes the run fail.
2. `tests/expectations/ps1.txt` holds a line for each of the 55 r3000 files and 55 nugget cases (23, 8 and 24).
3. Expected: everything passes except the five `icache` cases named above. Any other failure is a bug to fix or needs a reason the reviewer accepts.
4. Shown once by hand and described in the result: a changed instruction makes the run fail as "worse", and a `fail` line that now passes makes it fail as "better".
5. CI also builds `pipit-ps1` for `wasm32-unknown-unknown`.

## Left out on purpose

- Pictures, sound, discs, controllers, timers, DMA other than channel 6, the GTE, hardware breakpoints, the write queue, exact memory timing.
- A translator, page write counters and an intermediate form for decoded instructions. The research suggests the last one as a base for all backends; the interpreter does not need it, and the `Backend` boundary lets a translator bring its own.
- A speed target. The builder of `crates/ps1` notes how many instructions per second `cpu_quiet` and the rest of `cpu` run at, as a starting point.

## Not verified

- Nothing here has run on Pipit code, and none of the nugget programs has run at all. The expected nugget results come from reading their source.
- The r3000 agreement was measured with a Python model of the "One step", "Branches", "Loads" and "Exceptions" rules, with CAUSE bits 8–15 kept and 28–29 copied as the data has them. It did not cover the cache, interrupts, bus errors or coprocessors. The model is not part of the repository.
- That the placeholders are enough for `icache` to finish, and that the instruction limit is high enough. The first run will show both.
- The placeholder costs in the time table, and what consoles do in the cases marked "not measured".
