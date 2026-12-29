//! How a program's request finds its routine: three tables, asked through three
//! addresses, and what happens to numbers without a routine.

use super::super::asm::{reg::*, Assembler};
use super::super::host;
use super::ram::{self, *};

/// Tables A and B end where the numbers do that are services or do nothing, and
/// the numbers that are not services in between (PSF-1111 to PSF-1115).
pub(super) const A_COUNT: u32 = 0xC0;
pub(super) const B_COUNT: u32 = 0x5E;
pub(super) const C_COUNT: u32 = 0x1E;
/// From here on table C is table B again (PSF-1115).
const C_IS_B: u32 = 0x80;

/// Numbers that do nothing and give back 0 (PSF-1960).
const NOTHING: &str = "nothing";

/// What a number of table A does (PSF-1110 to PSF-1112).
fn a_routine(number: u32) -> &'static str {
    match number {
        0x00 => "open",
        0x01 => "lseek",
        0x02 => "read",
        0x03 => "write",
        0x04 => "close",
        0x05 => "ioctl",
        0x06 | 0x3A => "exit",
        0x07 => "isatty",
        0x08 => "getc",
        0x09 => "putc",
        0x0A => "todigit",
        0x0C => "strtoul",
        0x0D => "strtol",
        0x0E | 0x0F => "abs",
        0x10 | 0x11 => "atoi",
        0x12 => "atob",
        0x13 => "setjmp",
        0x14 => "longjmp",
        0x15 => "strcat",
        0x16 => "strncat",
        0x17 => "strcmp",
        0x18 => "strncmp",
        0x19 => "strcpy",
        0x1A => "strncpy",
        0x1B => "strlen",
        0x1C | 0x1E => "strchr",
        0x1D | 0x1F => "strrchr",
        0x20 => "strpbrk",
        0x21 => "strspn",
        0x22 => "strcspn",
        0x23 => "strtok",
        0x24 => "strstr",
        0x25 => "toupper",
        0x26 => "tolower",
        0x27 => "bcopy",
        0x28 => "bzero",
        0x29 | 0x2D => "memcmp",
        0x2A => "memcpy",
        0x2B => "memset",
        0x2C => "memmove",
        0x2E => "memchr",
        0x2F => "rand",
        0x30 => "srand",
        0x31 => "qsort",
        0x33 => "malloc",
        0x34 => "free",
        0x35 => "lsearch",
        0x36 => "bsearch",
        0x37 => "calloc",
        0x38 => "realloc",
        0x39 => "InitHeap",
        0x3B => "getchar",
        0x3C => "putchar",
        0x3D => "gets",
        0x3E => "puts",
        0x3F => "printf",
        0x40 => "unresolved exception",
        0x43 => "Exec",
        0x44 => "FlushCache",
        0x45 => "install the ways in",
        0x46 => "GPU_dw",
        0x47 => "gpu_send_dma",
        0x48 => "SendGP1Command",
        0x49 => "GPU_cw",
        0x4A => "GPU_cwp",
        0x4B => "send_gpu_linked_list",
        0x4C => "gpu_abort_dma",
        0x4D => "GetGPUStatus",
        0x4E => "gpu_sync",
        0x51 => "LoadExec",
        0x55 | 0x70 => "_bu_init",
        0x97 => "add the memory card",
        0x99 => "add the terminal without a line",
        0x9C => "SetConf",
        0x9D => "GetConf",
        0x9F => "SetMem",
        0xA0 => "start",
        0xA1 => "SystemError",
        0xAB => "_card_info",
        0xAC => "_card_load",
        0xAD => "_card_auto",
        0xAF => "card_write_test",
        0xB2 => "_ioabort_raw",
        0xB4 => "GetSystemInfo",
        0x57..=0x5A | 0x73..=0x77 | 0x79..=0x7B | 0x7D | 0x7F | 0x80 | 0x82..=0x8F => NOTHING,
        0xB0 | 0xB1 | 0xB3 => NOTHING,
        // atof and strtod (PSF-1408), and SystemError (PSF-1952).
        0x0B | 0x32 | 0x4F | 0x50 | 0x53 | 0x9A | 0x9B => "stop, A",
        0xB5..=0xBF => "no service, A",
        // Loading by name, the disc, the serial terminal, and names without a
        // described behaviour. Own choice: PSF-1962 leaves unknown what GetSysSp
        // (52h) gives; 0. The card's own routines (65h to 6Eh, A7h to AAh, AEh) have
        // no stated use for programs (PSF-4218).
        _ => "not built, A",
    }
}

/// What a number of table B does (PSF-1113, PSF-1114).
fn b_routine(number: u32) -> &'static str {
    match number {
        0x00 => "alloc_kernel_memory",
        0x01 => "free_kernel_memory",
        0x02 => "init_timer",
        0x03 => "get_timer",
        0x04 => "enable_timer_irq",
        0x05 => "disable_timer_irq",
        0x06 => "restart_timer",
        0x07 => "DeliverEvent",
        0x08 => "OpenEvent",
        0x09 => "CloseEvent",
        0x0A => "WaitEvent",
        0x0B => "TestEvent",
        0x0C => "EnableEvent",
        0x0D => "DisableEvent",
        0x0E => "OpenTh",
        0x0F => "CloseTh",
        0x10 => "ChangeTh",
        0x12 => "InitPAD2",
        0x13 => "StartPAD2",
        0x14 => "StopPAD2",
        0x15 => "PAD_init2",
        0x16 => "PAD_dr",
        0x17 => "ReturnFromException",
        0x18 => "ResetEntryInt",
        0x19 => "HookEntryInt",
        0x20 => "UnDeliverEvent",
        0x32..=0x3B => a_routine(number - 0x32),
        0x3C..=0x3F => a_routine(number - 0x3C + 0x3B),
        0x40 => "cd",
        0x41 => "format",
        0x42 => "firstfile2",
        0x43 => "nextfile",
        0x44 => "rename",
        0x45 => "erase",
        0x46 => "undelete",
        0x48 => "DelDrv",
        0x49 => "PrintInstalledDevices",
        0x4A => "InitCARD2",
        0x4B => "StartCARD2",
        0x4C => "StopCARD2",
        0x4D => "_card_info_subfunc",
        0x4E => "_card_write",
        0x4F => "_card_read",
        0x50 => "_new_card",
        0x51 => "Krom2RawAdd",
        0x53 => "Krom2Offset",
        0x54 => "_get_errno",
        0x55 => "_get_error",
        0x56 => "GetC0Table",
        0x57 => "GetB0Table",
        0x59 => "testdevice",
        0x58 => "_card_chan",
        0x5B => "ChangeClearPAD",
        0x5C => "_card_status",
        0x5D => "_card_wait",
        0x1A..=0x1F | 0x21..=0x23 | 0x2A | 0x2B | 0x52 | 0x5A => "stop, B",
        0x11 | 0x24..=0x29 | 0x2C..=0x31 => "no service, B",
        // AddDrv, of which PSF-1713 leaves unknown what it is given.
        _ => "not built, B",
    }
}

/// What a number of table C does (PSF-1115).
fn c_routine(number: u32) -> &'static str {
    match number {
        0x00 => "EnqueueTimerAndVblankIrqs",
        0x01 => "EnqueueSyscallHandler",
        0x02 => "SysEnqIntRP",
        0x03 => "SysDeqIntRP",
        0x04 => "get_free_EvCB_slot",
        0x05 => "get_free_TCB_slot",
        0x06 => "exception",
        0x07 => "install the exception jump",
        0x08 => "SysInitMemory",
        0x0A => "ChangeClearRCnt",
        0x0B => "stop, C",
        0x0C => "InitDefInt",
        0x0D => "SetIrqAutoAck",
        0x0E..=0x11 | 0x14 => NOTHING,
        0x12 => "InstallDevices",
        0x13 => "FlushStdInOutPut",
        0x19 => "_ioabort",
        0x1A => "set_card_find_mode",
        0x1B => "KernelRedirect",
        0x1D => "get_card_find_mode",
        // Own choice: PSF-1965 and PSF-1967 leave unknown what 09h, 15h to 18h and
        // 1Ch do for a program; nothing, and 0.
        _ => "not built, C",
    }
}

pub(super) fn write(a: &mut Assembler) {
    ways_to_a_routine(a);
    without_a_routine(a);
    install(a);

    // The contents of the three tables, in the order they have in RAM.
    a.label("the tables");
    (0..A_COUNT).for_each(|number| a.address_of(a_routine(number)));
    (0..B_COUNT).for_each(|number| a.address_of(b_routine(number)));
    (0..C_COUNT).for_each(|number| a.address_of(c_routine(number)));

    // PSF-1105.
    a.label("GetB0Table");
    a.ret_with(ram::address(TABLE_B));
    a.label("GetC0Table");
    a.ret_with(ram::address(TABLE_C));
}

/// Goes to the routine in a table, with the number in `T1` and everything else a
/// routine may look at as the program left it, the result register included
/// (PSF-1101 to PSF-1103, PSF-1903).
fn ways_to_a_routine(a: &mut Assembler) {
    for (name, table, count, beyond) in [
        // Own choice: PSF-1112 leaves unknown what table A has from C0h on; they
        // go to the log and give back 0.
        ("ask A", TABLE_A, A_COUNT, "not built, A"),
        ("ask B", TABLE_B, B_COUNT, "no service, B"),
        ("ask C", TABLE_C, C_COUNT, "beyond C"),
    ] {
        a.label(name);
        a.sltiu(T0, T1, count as i16);
        a.beq(T0, ZERO, beyond);
        a.sll(T0, T1, 2);
        a.lui(T2, ram::UPPER);
        a.addu(T0, T0, T2);
        a.get(T0, ram::lower(table), T0);
        a.jr(T0);
        a.nop();
    }
    a.label("beyond C");
    a.sltiu(T0, T1, C_IS_B as i16);
    a.unless_zero(T0, "no service, C");
    a.j("ask B");
    a.addiu(T1, T1, -(C_IS_B as i16));
}

/// Numbers without a routine. All but those that do nothing go to the log.
fn without_a_routine(a: &mut Assembler) {
    // PSF-1960.
    a.label(NOTHING);
    a.ret_with(0);
    for (table, address) in [("A", ASK_A), ("B", ASK_B), ("C", ASK_C)] {
        // A service this BIOS has not got: the program goes on, with 0.
        a.label(&format!("not built, {table}"));
        a.li(T0, address);
        a.seam(host::UNKNOWN);
        a.ret_with(0);
        // Not a service at all, and the program is not expected to survive it
        // (PSF-1961). The run ends and says why.
        a.label(&format!("no service, {table}"));
        a.li(T0, address);
        a.seam(host::UNKNOWN);
        // One that stops the machine (PSF-1408, PSF-1952).
        a.label(&format!("stop, {table}"));
        a.li(A1, address);
        a.mov(A2, T1);
        a.go("cannot go on");
    }
    a.label("cannot go on");
    a.li(A0, 3);
    a.seam(host::STOP);
    a.go("cannot go on");
}

/// Writes the ways from RAM into the ROM: four jumps, each of which uses only a
/// register that need not be kept there (R26 and R8: PSF-1103).
fn install(a: &mut Assembler) {
    // A 45h. Its name is all PSF-1111 says of it.
    a.label("install the ways in");
    a.la(T3, "the ways in");
    a.li(T4, ram::address(ASK_A));
    a.li(T5, 3 * 4);
    a.go("copy words");

    // C 07h, likewise (PSF-1115).
    a.label("install the exception jump");
    a.la(T3, "the exception jump");
    a.li(T4, ram::address(EXCEPTION));
    a.li(T5, 4);

    // Copies `T5` words from `T3` to `T4`, and empties the cache behind it.
    a.label("copy words");
    a.lw(T6, 0, T3);
    a.addiu(T5, T5, -1);
    a.sw(T6, 0, T4);
    a.addiu(T3, T3, 4);
    a.bne(T5, ZERO, "copy words");
    a.addiu(T4, T4, 4);
    a.go("FlushCache");

    a.label("the exception jump");
    a.la(K0, "exception");
    a.jr(K0);
    a.nop();
    a.label("the ways in");
    for name in ["ask A", "ask B", "ask C"] {
        a.la(T0, name);
        a.jr(T0);
        a.nop();
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Stop;

    /// PSF-1101, PSF-1115: the three addresses, and table B through table C.
    #[test]
    fn each_address_has_its_table() {
        let text = put(b"four\0");
        let (results, _) = results(&[
            ask(0xA0, 0x1B, &[text]),
            ask(0xB0, 0x0B, &[7]),
            ask(0xC0, 0x05, &[]),
            ask(0xB0, 0x57, &[]),
            ask(0xC0, 0x80 + 0x57, &[]),
        ]);
        assert_eq!(results[..3], [4, 0, 1]);
        assert_eq!(results[3], results[4]);
        assert_eq!(results[3], ram::address(TABLE_B));
    }

    /// PSF-1103, PSF-1102: the registers that come back unchanged, with a service
    /// that calls others and one done in Rust.
    #[test]
    fn a_service_keeps_the_registers_it_has_to() {
        let kept = [S0, S1, S2, S3, S4, S5, S6, S7, GP, FP, K1];
        let mut console = run(|a| {
            for (i, &register) in kept.iter().enumerate() {
                a.li(register, 0x1111 * (i as u32 + 1));
            }
            let numbers = put_words(&[3, 1, 2]);
            call(a, &ask(0xA0, 0x3F, &[put(b"%d %s\n\0"), 5, put(b"x\0")]));
            call(a, &ask(0xA0, 0x2A, &[put(&[0; 40]), numbers, 12]));
            call(a, &ask(0xA0, 0x31, &[numbers, 3, 4, COMPARE]));
            a.li(T0, KEPT);
            for (i, &register) in kept.iter().enumerate() {
                a.sw(register, 4 * i as i16, T0);
            }
        });
        for i in 0..kept.len() as u32 {
            assert_eq!(word(&console, KEPT + 4 * i), 0x1111 * (i + 1), "{i}");
        }
        assert_eq!(console.take_text(), b"5 x\r\n");
    }

    /// PSF-1105: a changed entry is what a program gets, but not the BIOS itself.
    #[test]
    fn a_program_can_change_a_table() {
        let mut console = run(|a| {
            call(a, &ask(0xB0, 0x57, &[]));
            // putchar becomes "nothing" for whoever asks through B.
            a.get(T0, 4 * 0x3D, V0);
            a.lui(T0, 0x8000);
            a.get(T0, (TABLE_A + 4 * 0x57) as i16, T0);
            a.sw(T0, 4 * 0x3D, V0);
            call(a, &ask(0xB0, 0x3D, &[u32::from(b'n')]));
            call(a, &ask(0xA0, 0x3E, &[put(b"yes\0")]));
        });
        assert_eq!(console.take_text(), b"yes");
    }

    /// PSF-1960: these give back 0 and are no news for the log.
    #[test]
    fn numbers_that_do_nothing() {
        let numbers = [0x57..=0x5A, 0x73..=0x77, 0x79..=0x7B, 0x7D..=0x7D, 0x7F..=0x80]
            .into_iter()
            .chain([0x82..=0x8F, 0xB0..=0xB1, 0xB3..=0xB3])
            .flatten()
            .map(|number| (0xA0, number));
        let calls: Vec<_> = numbers
            .chain([0x0E, 0x0F, 0x10, 0x11, 0x14].map(|number| (0xC0, number)))
            .map(|(table, number)| ask(table, number, &[1, 2, 3]))
            .collect();
        let (results, console) = results(&calls);
        assert!(results.iter().all(|&result| result == 0), "{results:X?}");
        assert!(console.unknown_requests().list().is_empty());
    }

    /// The card asks for a log of what the BIOS does not know. The disc's services
    /// (PSF-1111) are not built.
    #[test]
    fn a_service_that_is_not_built_goes_to_the_log() {
        let (results, console) =
            results(&[ask(0xA0, 0x5F, &[1, 2, 3, 4]), ask(0xB0, 0x47, &[5]), ask(0xA0, 0xC5, &[])]);
        assert_eq!(results, [0, 0, 0]);
        let list = console.unknown_requests().list();
        let asked: Vec<_> = list.iter().map(|request| (request.table, request.number)).collect();
        assert_eq!(asked, [(0xA0, 0x5F), (0xB0, 0x47), (0xA0, 0xC5)]);
        assert_eq!(list[0].arguments, [1, 2, 3, 4]);
    }

    /// PSF-1961, PSF-1952, PSF-1408.
    #[test]
    fn what_stops_the_machine() {
        for (vector, function, logged) in [
            (0xA0, 0xB5, true),
            (0xB0, 0x11, true),
            (0xB0, 0x5E, true),
            (0xC0, 0x1E, true),
            (0xB0, 0x1A, false),
            (0xA0, 0x4F, false),
            (0xA0, 0x0B, false),
            (0xC0, 0x0B, false),
        ] {
            let (stop, console) = stopped(|a| call(a, &ask(vector, function, &[])));
            assert_eq!(stop, Stop::UnknownCall { vector, function });
            assert_eq!(!console.unknown_requests().list().is_empty(), logged, "{function:X}h");
        }
    }

    /// PSF-1111, PSF-1115: only their names are known, so this checks that they
    /// bring back what a program overwrote.
    #[test]
    fn the_ways_in_can_be_installed_again() {
        let console = run(|a| {
            a.lui(T0, 0x8000);
            a.sw(ZERO, 0xB0, T0);
            a.sw(ZERO, 0x80, T0);
            call(a, &ask(0xA0, 0x45, &[]));
            call(a, &ask(0xC0, 0x07, &[]));
            call(a, &ask(0xB0, 0x0B, &[0]));
            a.li(A0, 0);
            a.syscall();
        });
        assert_ne!(word(&console, 0x8000_0080), 0);
    }
}
