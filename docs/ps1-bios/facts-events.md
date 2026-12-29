# PlayStation BIOS facts: interrupts, events, threads and timers

What a game can observe about interrupts, exceptions, events, threads and timers, through the BIOS services and the hardware registers they touch. The format and the numbers are set by [rules.md](rules.md). This file uses `PSF-2000` to `PSF-2999`. How a service is asked for, and which numbers exist, is in [facts-calls.md](facts-calls.md).

- **Source:** psx-spx, `stable` branch. The branch was at commit `6d7d1bc106a7e0b616b0330fe58401ab1ba57f0f` (dated 2026-10-08) when read.
- **Date read:** 2026-12-27.
- **How it was read:** through a page-fetching tool that handed back restatements, not the page's own text. The pages were fetched by branch name, not by commit. Check a fact against the page before relying on it.
- **Confirmed on a console:** none yet.
- Numbers in hexadecimal end in `h`. "The original" means the console's own BIOS, as the source describes its behaviour. "SR" is the processor's status register. Function names are labels taken from the source.

## Hardware a game sees

### Interrupt registers

> **PSF-2001** `1F801070h` is the interrupt status register. A bit reads 1 when that interrupt has been requested. Writing 0 to a bit clears it; writing 1 leaves it as it is.
> Source: psx-spx `stable`, page `interrupts.md`, section "1F801070h I_STAT - Interrupt status register". Confirmed on a console: no.

> **PSF-2002** `1F801074h` is the interrupt mask register, readable and writable: 1 lets the interrupt of the same bit number through.
> Source: psx-spx `stable`, page `interrupts.md`, section "1F801074h I_MASK - Interrupt mask register". Confirmed on a console: no.

> **PSF-2003** Bits of both registers: 0 vertical blank, 1 graphics chip, 2 disc drive, 3 DMA, 4 timer 0, 5 timer 1, 6 timer 2, 7 controller and memory card byte received, 8 serial port, 9 sound, 10 light pen and expansion. Bits 11 to 15 read 0; bits 16 to 31 are meaningless.
> Source: psx-spx `stable`, page `interrupts.md`, section "1F801070h I_STAT - Interrupt status register". Confirmed on a console: no.

> **PSF-2004** A status bit is set only when its source goes from inactive to active. A source that stays active does not set it again.
> Source: psx-spx `stable`, page `interrupts.md`, section "Interrupt Request / Execution". Confirmed on a console: no.

> **PSF-2005** While any bit is set in both registers, bit 10 of the processor's cause register is set; it clears by itself when none is. The interrupt is taken when bits 10 and 0 of SR are both set. Cause bits 8 and 9 are software interrupts, set and cleared by programs.
> Source: psx-spx `stable`, page `interrupts.md`, section "PSX specific COP0 Notes". Confirmed on a console: no.

> **PSF-2006** Except for vertical blank and the three timers, most interrupts also have to be acknowledged at the device that raised them. The status register is acknowledged first and the device second; the other order can lose later interrupts of that source.
> Source: psx-spx `stable`, page `interrupts.md`, section "Interrupt Acknowledge". Confirmed on a console: no.

### Timer registers

> **PSF-2010** There are three 16-bit timers. Timer `N` has its count at `1F801100h`, its mode at `1F801104h` and its target at `1F801108h`, each plus `N` times `10h`. The upper 16 bits read as meaningless.
> Source: psx-spx `stable`, page `timers.md`, section "Timers". Confirmed on a console: no.

> **PSF-2011** The count goes up and can be written. It returns to 0 when the mode register is written, and on passing `FFFFh` or, if chosen, the target. A count written above the target runs on to `FFFFh` before the target can be met.
> Source: psx-spx `stable`, page `timers.md`, section "0x1f801100 + 0x10*N: COUNT". Confirmed on a console: no.

> **PSF-2012** Mode bits: 0 synchronise on; 1 and 2 synchronisation kind; 3 return to 0 at the target instead of after `FFFFh`; 4 interrupt at the target; 5 interrupt at `FFFFh`; 6 interrupt repeatedly instead of once; 7 toggle the request instead of pulsing it; 8 and 9 clock choice; 10 request flag, 0 meaning requested; 11 target reached; 12 `FFFFh` reached. Bits 11 and 12 clear when read. Bits 13 to 15 are 0.
> Source: psx-spx `stable`, page `timers.md`, section "0x1f801104 + 0x10*N: MODE". Confirmed on a console: no.

> **PSF-2013** Clock: bit 8 makes timer 0 count pixel clocks and timer 1 horizontal blanks instead of system clocks; bit 9 makes timer 2 count every eighth system clock.
> Source: psx-spx `stable`, page `timers.md`, section "0x1f801104 + 0x10*N: MODE". Confirmed on a console: no.

> **PSF-2014** Synchronisation kinds 0 to 3 for timer 0 (horizontal blank) and timer 1 (vertical blank): 0 pause during the blank; 1 return to 0 at the blank; 2 return to 0 at the blank and pause outside it; 3 pause until one blank, then run freely. Timer 2: kinds 0 and 3 stop it, 1 and 2 let it run.
> Source: psx-spx `stable`, page `timers.md`, section "0x1f801104 + 0x10*N: MODE". Confirmed on a console: no.

> **PSF-2015** In once-only mode the timer keeps counting; further interrupts are withheld until the mode is written again. In toggle mode with repeat, an interrupt is raised only every second time.
> Source: psx-spx `stable`, page `timers.md`, section "0x1f801104 + 0x10*N: MODE". Confirmed on a console: no.

> **PSF-2016** After the mode is written the count stays 0 for 2 cycles; a written count is held for 2 cycles; 0 lasts 1 cycle after passing `FFFFh` and 2 cycles after meeting the target.
> Source: psx-spx `stable`, page `timers.md`, section "Reset and Wrap". Confirmed on a console: no.

> **PSF-2017** With the pixel clock or horizontal blank as the clock, a single read of the count can be wrong; games read until two readings agree or the second is slightly larger.
> Source: psx-spx `stable`, page `timers.md`, section "Dotclock/Hblank". Confirmed on a console: no.

## Exceptions and interrupts through the BIOS

> **PSF-2101** On an exception the processor's registers are kept for the current thread, and the handlers in four priority chains, 0 to 3, are run in order. Each handler decides whether the interrupt is its own. A handler that has dealt with it may end the exception at once (`PSF-2106`), which skips the rest.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Priority Chains". Confirmed on a console: no.

> **PSF-2102** The BIOS's own handlers sit as follows: chain 0 the disc drive and system calls; chain 1 memory card, vertical blank and the timers; chain 2 controllers and memory card; chain 3 a last default handler that cannot be removed.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Priority Chains". Confirmed on a console: no.

> **PSF-2103** SysEnqIntRP (C 02h; chain, structure) puts the structure at the front of that chain. The structure the game provides: `00h` link to the next, filled in by the BIOS; `04h` address of a second routine, or 0; `08h` address of a first routine, or 0; `0Ch` unused. The first routine is run for each exception that reaches the element; the second runs only when the first returns other than 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(02h) - SysEnqIntRP(priority,struc)". Confirmed on a console: no.

> **PSF-2104** What arguments the two routines of a chain element receive, and what SysEnqIntRP returns, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(02h) - SysEnqIntRP(priority,struc)". Confirmed on a console: no.

> **PSF-2105** SysDeqIntRP (C 03h; chain, structure) removes an element. It has a fault: only the first element of a chain is removed reliably. The BIOS itself adds and removes elements in chains 1 and 2, so a game's element there may stop being first; chains 0 and 3 do not change under it. The result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(03h) - SysDeqIntRP(priority,struc)". Confirmed on a console: no.

> **PSF-2106** ReturnFromException (B 17h) ends the exception: R1 to R31 except R26, HI, LO, SR and the program position are restored from the current thread's kept state.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(17h) - ReturnFromException()". Confirmed on a console: no.

> **PSF-2107** HookEntryInt (B 19h; structure) sets what runs when the chains have all finished without ending the exception. The structure is laid out as a setjmp buffer: `00h` address to continue at, `04h` stack pointer, `08h` frame pointer, `0Ch` R16 to R23, `2Ch` global pointer, 4 bytes each. On entry R2 is 1. The code there ends by calling ReturnFromException.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(19h) - HookEntryInt(addr)". Confirmed on a console: no.

> **PSF-2108** ResetEntryInt (B 18h) puts back the BIOS's own exit, which only ends the exception, and returns the address of a structure in the layout of `PSF-2107` that does so. A game can hand that address to HookEntryInt.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(18h) - ResetEntryInt()". Confirmed on a console: no.

> **PSF-2109** Handlers run on a separate stack of `1000h` bytes. Exceptions cannot be nested: a handler must not turn interrupts on or cause another exception (system call, break, overflow, bad address).
> Source: psx-spx `stable`, page `kernelbios.md`, section "No Nested Exceptions". Confirmed on a console: no.

> **PSF-2110** A handler and any routine the BIOS calls back may change R1 to R15, R24, R25, R31, HI and LO, and must keep R16 to R23, the stack pointer and the frame pointer.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Parameters, Registers, Stack". Confirmed on a console: no.

> **PSF-2111** SetIrqAutoAck (C 0Dh; interrupt 0 to 10, flag) makes the BIOS's last default handler acknowledge that interrupt itself when the flag is not 0. It is off for all of them at start. Turning it on can make other handlers miss interrupts. The result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(0Dh) - SetIrqAutoAck(irq,flag)". Confirmed on a console: no.

> **PSF-2112** The C table's entry 06h is the address of the BIOS's exception handler. A game with its own code at the exception address can read the entry and jump there to hand the exception on. Changing the entry does not redirect exceptions.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(06h) - ExceptionHandler()". Confirmed on a console: no.

> **PSF-2113** C 00h, 01h and 0Ch add the BIOS's own handlers to a chain (timers and vertical blank, system calls, the default). Games are not expected to use them.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(00h) - EnqueueTimerAndVblankIrqs(priority)". Confirmed on a console: no.

## System calls and break instructions

> **PSF-2201** System call 0 changes nothing. As with any exception, R26 is not kept.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS(00h) - NoFunction()". Confirmed on a console: no.

> **PSF-2202** System call 1, EnterCriticalSection, turns interrupts off by clearing bits 2 and 10 of SR; on return bit 2 is carried to bit 0. It returns 1 if both bits were set before, otherwise 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS(01h) - EnterCriticalSection()". Confirmed on a console: no.

> **PSF-2203** System call 2, ExitCriticalSection, sets bits 2 and 10 of SR, with bit 2 carried to bit 0 on return. It returns nothing and changes no other register but SR and R26.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS(02h) - ExitCriticalSection()". Confirmed on a console: no.

> **PSF-2204** System calls 4 and above deliver the event of class `F0000010h`, spec `4000h`, and return normally.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS(04h..FFFFFFFFh) - calls DeliverEvent(F0000010h,4000h)". Confirmed on a console: no.

> **PSF-2205** A break instruction, or any other exception that is neither an interrupt nor a system call, delivers the event of class `F0000010h`, spec `1000h`, and then stops the machine, unless the game has put its own handling in front.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BREAK-Functions". Confirmed on a console: no.

> **PSF-2206** Programs report a division by zero with break code `1C00h`, and the overflow of `-80000000h` divided by -1 with break code `1800h`. The processor raises nothing by itself for either. The BIOS treats both as `PSF-2205`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BRK(1C00h) - Division by zero". Confirmed on a console: no.

## Events

An event has a class, a spec and a mode. It is off, waiting, or ready.

> **PSF-2301** OpenEvent (B 08h; class, spec, mode, routine) returns a handle, numbered from `F1000000h` upwards, or -1 when none is free. The new event is off. Games are expected to call it with interrupts off. How many there can be is set as in `PSF-1005` and `PSF-1608`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(08h) - OpenEvent(class, spec, mode, func)". Confirmed on a console: no.

> **PSF-2302** Mode `1000h`: delivering the event runs the routine, and the event never becomes ready. Mode `2000h`: no routine is run, and the event becomes ready. What mode `1000h` does with routine 0, and what the routine receives, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Event modes". Confirmed on a console: no.

> **PSF-2303** EnableEvent (B 0Ch), DisableEvent (B 0Dh) and CloseEvent (B 09h), each given a handle, switch an event on, switch it off and release it. All three return 1, even for a handle that is invalid or unused.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Ch) - EnableEvent(event)". Confirmed on a console: no.

> **PSF-2304** DeliverEvent (B 07h; class, spec) acts on every event that is on and has that class and spec, as `PSF-2302` says.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(07h) - DeliverEvent(class, spec)". Confirmed on a console: no.

> **PSF-2305** UnDeliverEvent (B 20h; class, spec) puts every ready event of mode `2000h` with that class and spec back to waiting. Its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(20h) - UnDeliverEvent(class, spec)". Confirmed on a console: no.

> **PSF-2306** TestEvent (B 0Bh; handle) returns 1 for a ready event and sets it back to waiting; it returns 0 for one that is waiting or off.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Bh) - TestEvent(event)". Confirmed on a console: no.

> **PSF-2307** WaitEvent (B 0Ah; handle) returns 0 for an event that is off. Otherwise it does not return until the event is ready, then sets it back to waiting and returns 1. It does not switch threads while waiting, and with a mode `1000h` event it never returns.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Ah) - WaitEvent(event)". Confirmed on a console: no.

> **PSF-2308** A WaitEvent fault: when the event becomes ready just after the call, it can return 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Ah) - WaitEvent(event)". Confirmed on a console: no.

> **PSF-2309** C 04h returns the place of a free event. It serves OpenEvent; what it returns in detail is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(04h) - get_free_EvCB_slot()". Confirmed on a console: no.

> **PSF-2320** Hardware classes: `F0000001h` vertical blank, `F0000002h` graphics chip, `F0000003h` disc drive, `F0000004h` DMA, `F0000005h` timer 0, `F0000006h` timers 1 and 2, `F0000008h` controller and memory card port, `F0000009h` sound, `F000000Ah` interrupt 10, `F000000Bh` serial port, `F0000010h` processor exception. `F0000007h` is not used.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Event Classes". Confirmed on a console: no.

> **PSF-2321** Other classes: a file handle's number (0 to 15) for memory card file events; `F0000011h` to `F0000013h` lower-level memory card (the last two not used by the BIOS); `F2000000h` to `F2000003h` timers 0 to 2 and vertical blank; `F4000001h` higher-level memory card. Classes beginning `F1h`, `F3h` or `FFh`, and `F4000002h`, are not used by the BIOS.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Event Classes". Confirmed on a console: no.

> **PSF-2322** Specs: `0001h` counter reached zero, `0002h` interrupted, `0004h` transfer ended, `0008h` file closed, `0010h` command acknowledged, `0020h` command done, `0040h` data ready, `0080h` data ended, `0100h` time out, `0200h` unknown command, `0400h` read buffer end, `0800h` write buffer end, `1000h` general interrupt, `2000h` new device, `4000h` system call, `8000h` error, `8001h` earlier write failed, `0301h` and `0302h` arithmetic library errors.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Event Specs". Confirmed on a console: no.

> **PSF-2323** Timer and vertical blank events have spec `0002h`: class `F2000000h` timer 0, `F2000001h` timer 1, `F2000002h` timer 2, `F2000003h` vertical blank. The vertical blank one is unreliable, because the BIOS also uses that interrupt for controllers.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Timer/Vblank Events". Confirmed on a console: no.

> **PSF-2324** The default handler delivers spec `1000h` in the hardware class of each interrupt, with timers 1 and 2 sharing `F0000006h`. These events are unreliable.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Default IRQ Handler Events (very unstable, don't use)". Confirmed on a console: no.

> **PSF-2325** The BIOS opens five events of its own for the disc drive (class `F0000003h`, specs `0010h`, `0020h`, `0040h`, `0080h`, `8000h`). When they are delivered is left for the disc card; memory card events are in `facts-pad-card.md`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "CDROM Events". Confirmed on a console: no.

## Threads

> **PSF-2401** OpenTh (B 0Eh; start address, stack value, global pointer) returns a handle from `FF000000h` upwards (to `FF000003h` with the default four), or -1 when none is free. The new thread has that start address, the stack value in both stack and frame pointer, and that global pointer. It does not start until switched to.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Eh) - OpenTh(reg_PC,reg_SP_FP,reg_GP)". Confirmed on a console: no.

> **PSF-2402** A new thread's other registers, SR included, are not set: they keep what an earlier thread in the same place left. So interrupts may be on or off in it. Whether a never-used place has SR 0 at power-up is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BUG - Unitialized SR Register". Confirmed on a console: no.

> **PSF-2403** CloseTh (B 0Fh; handle) frees the thread's place and always returns 1. Closing the current thread does not stop it.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Fh) - CloseTh(handle)". Confirmed on a console: no.

> **PSF-2404** ChangeTh (B 10h; handle) stops the current thread and runs the named one. The stopped thread sees the result 1 when it is run again. An invalid or unused handle crashes the machine. Threads are switched only when a program asks.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(10h) - ChangeTh(handle)". Confirmed on a console: no.

> **PSF-2405** Each thread has its own R1 to R31, HI, LO, SR and position. Device registers and the geometry coprocessor's registers are shared, not saved.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(10h) - ChangeTh(handle)". Confirmed on a console: no.

> **PSF-2406** System call 3, with an address in R5 that stands for the thread to run, switches to it when the exception ends. What that address must point to, and how a game gets it, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS(03h) ChangeThreadSubFunction(addr)". Confirmed on a console: no.

> **PSF-2407** C 05h returns the number of the first free thread place, or -1. It serves OpenTh.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(05h) - get_free_TCB_slot()". Confirmed on a console: no.

## Timer and vertical blank services

In these services `t` 0 to 2 is a timer and 3 is the vertical blank. The BIOS does not use the three timers for itself.

> **PSF-2501** init_timer (B 02h; t, target, flags) for `t` 0 to 2 clears the timer's mode, writes the target, writes a new mode and returns 1. For `t` above 2 it does nothing and returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(02h) - init_timer(t,reload,flags)". Confirmed on a console: no.

> **PSF-2502** The mode init_timer writes is `0048h`, or `0049h` when flags bit 4 is set; `100h` is added when flags bit 0 is clear, and `10h` when flags bit 12 is set.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(02h) - init_timer(t,reload,flags)". Confirmed on a console: no.

> **PSF-2503** get_timer (B 03h; t) returns the 16-bit count for `t` 0 to 2, and 0 above.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(03h) - get_timer(t)". Confirmed on a console: no.

> **PSF-2504** enable_timer_irq (B 04h; t) sets the interrupt mask bit: 4, 5 or 6 for `t` 0 to 2, returning 1; bit 0 for `t` 3, returning 0. disable_timer_irq (B 05h; t) clears the same bit and returns 1. Above 3 both change the mask unpredictably.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(04h) - enable_timer_irq(t)". Confirmed on a console: no.

> **PSF-2505** restart_timer (B 06h; t) sets the count to 0 and returns 1 for `t` 0 to 2; above, it does nothing and returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(06h) - restart_timer(t)". Confirmed on a console: no.

> **PSF-2506** ChangeClearRCnt (C 0Ah; t, flag) chooses what happens after the BIOS has handled the interrupt of `t` 0 to 3: with 1 it acknowledges it and ends the exception at once, with 0 it does nothing more. It returns the earlier flag. The value at start is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(0Ah) - ChangeClearRCnt(t,flag)". Confirmed on a console: no.

> **PSF-2507** ChangeClearPAD (B 5Bh; value) stops the controller and card handler acknowledging the vertical blank interrupt itself, so that a game's own handler can see it. Which value does that, and what it returns, is unknown. Two handlers on one interrupt are not supported: a game's handler that acknowledges it can make controller input uneven.
> Source: psx-spx `stable`, page `kernelbios.md`, section "patch_no_pad_card_auto_ack". Confirmed on a console: no.

> **PSF-2508** A way games wait for the vertical blank with the controller service running (InitPAD2 with buffers of `22h` bytes): set the first byte of the first buffer to `55h` and wait until it reads `00h` or `FFh`. The buffers are described in `facts-pad-card.md`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Vblank". Confirmed on a console: no.

## Further points

Added on 2026-12-29, read from the commit named at the top of this file.

> **PSF-2114** An interrupt can arrive at a command of the geometry coprocessor. The command is still carried out, although the kept position is that of the command, so going back there would run it twice. The original, except very old versions, continues after the command, so it runs once. This does not work for a command in a branch delay slot, which games are best to avoid. Games that rely on the command running once include Crash Bandicoot, Jinx and Spyro.
> Source: psx-spx `stable`, page `cpuspecifications.md`, section "Interrupts vs GTE Commands". Confirmed on a console: no.

> **PSF-2115** The value of the interrupt mask register when the first program starts is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS File Execute and Flush Cache". Confirmed on a console: no.

> **PSF-2310** The result of DeliverEvent is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(07h) - DeliverEvent(class, spec)". Confirmed on a console: no.

## Open points

These are needs that are not stated as facts above. They are not for a writer to fill from memory.

- Points marked "unknown" above are to be measured on a console or settled by the user before code relies on them. The arguments handed to event routines and chain routines are the largest of these.
- The order of handlers inside one chain, beyond that a game's element goes in front (`PSF-2103`), is not stated here.
- Programs that change the BIOS in memory, or depend on where it keeps its own data, cannot be served by a fact under the rules. [The user has decided](../provenance/decisions.md): support only what can be written as a fact, log what a game tried, and let players use their own BIOS file for games that fail.
