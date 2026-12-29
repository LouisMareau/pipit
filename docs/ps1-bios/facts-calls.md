# PlayStation BIOS facts: start-up and ordinary calls

What a program expects at start, how it asks the BIOS for a service, and what the ordinary services take and give back. The format and the numbers are set by [rules.md](rules.md). This file uses `PSF-1000` to `PSF-1999`.

- **Source:** psx-spx, `stable` branch. The branch was at commit `6d7d1bc106a7e0b616b0330fe58401ab1ba57f0f` (dated 2026-10-08) when read.
- **Date read:** 2026-12-27.
- **How it was read:** through a page-fetching tool that handed back restatements, not the page's own text. The pages were fetched by branch name, not by commit. Check a fact against the page before relying on it.
- **Confirmed on a console:** none yet.
- Numbers in hexadecimal end in `h`. "The original" means the console's own BIOS, as the source describes its behaviour. Function names are labels taken from the source. A service is identified by its table letter and number.

## Index of areas

| Area | Facts in | Numbers |
|------|----------|---------|
| Start-up, the start-up file and the program file | this file | 1000s |
| How a service is asked for, and which numbers exist | this file | 1100s |
| Memory fill, copy, compare and search | this file | 1200s |
| Strings | this file | 1300s |
| Characters and numbers | this file | 1400s |
| Sorting, searching, random numbers, saved jumps | this file | 1500s |
| Heap and memory settings | this file | 1600s |
| Text output and input, device names | this file | 1700s |
| General file services, on any device | this file | 1800s |
| Loading and running programs, instruction cache | this file | 1850s |
| Graphics helpers, built-in font, system information, stopping | this file | 1900s |
| Interrupts, exceptions, critical sections, `BRK`, events, threads, timers | `facts-events.md` | `PSF-2000` on |
| Controller port and controllers, including the services for them | `facts-pad-card.md` | `PSF-3000` on |
| Memory cards, their layout and the services for them | `facts-pad-card.md` | `PSF-4000` on |
| Disc services, disc events, asynchronous disc reading | left for the disc card | `PSF-5000` on |

Not covered anywhere: the development kit's PC file server, and programs that change the BIOS in memory (see the open points at the end).

## Start-up

> **PSF-1001** The start-up file on the disc is `SYSTEM.CNF`, plain text with one setting per line in the form `KEY = value`; a semicolon starts a comment. Lines end with CR LF. Whether LF alone is enough, and whether the spaces around `=` are required, is unknown.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "SYSTEM.CNF". Confirmed on a console: no.

> **PSF-1002** The `BOOT` setting gives the program to start, as a path on the disc such as `cdrom:\NAME.EXT;1`. An argument of up to 128 bytes may follow after a space. It is found at address `00000180h` when the program runs.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "SYSTEM.CNF". Confirmed on a console: no.

> **PSF-1003** With no `SYSTEM.CNF`, the program started is `PSX.EXE`.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "PSX.EXE (Boot-Executable)". Confirmed on a console: no.

> **PSF-1004** The `TCB` setting, in hexadecimal, is the number of threads there can be. The default is 4: the started program uses one and three are free.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(0Eh) - OpenTh(reg_PC,reg_SP_FP,reg_GP)". Confirmed on a console: no.

> **PSF-1005** The `EVENT` setting, in hexadecimal, is the number of events there can be. The default is `10h` (16). The BIOS holds five of them for the disc drive, so a game can open 11 with the default.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(08h) - OpenEvent(class, spec, mode, func)". Confirmed on a console: no.

> **PSF-1006** The `STACK` setting, in hexadecimal, is the top of the started program's stack, for example `801FFF00h`.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "SYSTEM.CNF". Confirmed on a console: no.

> **PSF-1018** The default stack top is `001FFF00h`, usually in the `80000000h` mirror.
> Source: psx-spx `stable`, page `kernelbios.md`, section "User Memory (not used by Kernel)". Confirmed on a console: no.

> **PSF-1019** Whether the start-up file's stack value or the program file's own stack fields (`PSF-1008`) win for the first program is unknown. The source says the file's fields seem to be ignored, without being sure.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "FILENAME.EXE (General-Purpose Executable)". Confirmed on a console: no.

> **PSF-1007** A program file begins with a header of `800h` bytes, and what follows is loaded to the address the header gives. There is no relocation. The first 8 bytes are the text `PS-X EXE`; a file with another mark is not accepted. Offsets `08h` to `0Fh` are zero.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "PSX.EXE (Boot-Executable)". Confirmed on a console: no.

> **PSF-1008** Header fields, each 4 bytes: `10h` first instruction's address; `14h` value for the global pointer (R28); `18h` load address; `1Ch` size without the header, a multiple of `800h`; `20h` and `24h` data start and size, usually 0; `28h` and `2Ch` start and size of an area to clear, 0 for none; `30h` stack base, 0 for none; `34h` amount added to the stack base; `38h` to `4Bh` zero in the file and used while the program runs; from `4Ch` an optional text naming the region, which is not checked.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "PSX.EXE (Boot-Executable)". Confirmed on a console: no.

> **PSF-1009** When a program is entered, execution is at the header's first address, the global pointer holds the header's value, and the stack and frame pointers hold base plus added amount (left as they were when the base is 0). R4 and R5 hold the two parameters of the start, normally 1 and 0. Other registers are unknown.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "FILENAME.EXE (General-Purpose Executable)". Confirmed on a console: no.

> **PSF-1010** The area the header names for clearing is zero before the program is entered. It is cleared in 4-byte words, so its address and size must be multiples of 4.
> Source: psx-spx `stable`, page `cdromfileformats.md`, section "FILENAME.EXE (General-Purpose Executable)". Confirmed on a console: no.

> **PSF-1011** Disc file services are ready when the first program starts: it does not have to set up the drive itself. Memory card services need their own set-up calls.
> Source: psx-spx `stable`, page `kernelbios.md`, section "General File Functions" (under "BIOS CDROM Functions"). Confirmed on a console: no.

> **PSF-1012** Text output goes nowhere when the first program starts, until the program redirects it (`PSF-1710`).
> Source: psx-spx `stable`, page `kernelbios.md`, section "Activating std_io". Confirmed on a console: no.

> **PSF-1013** The first program is not meant to return. If it does, the machine stops. The source describes the stop in two different ways, so which call reports it is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(51h) - LoadExec(filename, stackbase, stackoffset)". Confirmed on a console: no.

> **PSF-1014** Unknown at the first program's start: whether interrupts are on, the state of the graphics chip and the display, and the state of the instruction cache.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS File Execute and Flush Cache". Confirmed on a console: no.

> **PSF-1015** Some games read address `00000000h` through pointers they never set. One, R-Types, needs the 16-bit value there to be other than zero.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Garbage Area at Address 00000000h". Confirmed on a console: no.

> **PSF-1016** The size of main memory in megabytes (2 or 8) can be read as a 4-byte word at address `00000060h`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS RAM Map (1st 64Kbytes of RAM)". Confirmed on a console: no.

> **PSF-1017** A program's own memory starts at `00010000h`. The 1 KB at `1F800000h` (the scratchpad) is left to programs: the BIOS does not use it and has no service to hand it out.
> Source: psx-spx `stable`, page `kernelbios.md`, section "User Memory (not used by Kernel)". Confirmed on a console: no.

## Asking for a service

> **PSF-1101** A program reaches three tables of services, A, B and C, by calling address `000000A0h`, `000000B0h` or `000000C0h` with the service number in R9.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS Function Summary". Confirmed on a console: no.

> **PSF-1102** The first four arguments are in R4 to R7, further ones on the stack from the stack pointer plus `10h`. The caller always leaves stack room for all arguments, the first four included, and the service may overwrite that room. The result is in R2.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Parameters, Registers, Stack". Confirmed on a console: no.

> **PSF-1103** A service may change R1 to R15, R24, R25, R31, HI and LO. R16 to R23, the stack pointer (R29) and the frame pointer (R30) come back unchanged. R26 belongs to exception handling; R27 and R28 are largely left alone.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Parameters, Registers, Stack". Confirmed on a console: no.

> **PSF-1104** A second group of services is asked for with the system call instruction, the number in R4: 0 does nothing, 1 and 2 enter and leave a critical section, 3 changes thread, and 4 or above delivers an event and returns. What they do is in `facts-events.md`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "SYS-Functions (Syscall opcode with function number in R4 aka A0 Register)". Confirmed on a console: no.

> **PSF-1105** A program can ask for the address of the B table (B 57h) or of the C table (B 56h), and can change entries in them. A changed entry may not affect what the BIOS itself does.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(57h) - GetB0Table()". Confirmed on a console: no.

> **PSF-1110** Table A, numbers `00h` to `3Fh`: 00 open, 01 lseek, 02 read, 03 write, 04 close, 05 ioctl, 06 exit, 07 isatty, 08 getc, 09 putc, 0A todigit, 0B atof, 0C strtoul, 0D strtol, 0E abs, 0F labs, 10 atoi, 11 atol, 12 atob, 13 setjmp, 14 longjmp, 15 strcat, 16 strncat, 17 strcmp, 18 strncmp, 19 strcpy, 1A strncpy, 1B strlen, 1C index, 1D rindex, 1E strchr, 1F strrchr, 20 strpbrk, 21 strspn, 22 strcspn, 23 strtok, 24 strstr, 25 toupper, 26 tolower, 27 bcopy, 28 bzero, 29 bcmp, 2A memcpy, 2B memset, 2C memmove, 2D memcmp, 2E memchr, 2F rand, 30 srand, 31 qsort, 32 strtod, 33 malloc, 34 free, 35 lsearch, 36 bsearch, 37 calloc, 38 realloc, 39 InitHeap, 3A _exit, 3B getchar, 3C putchar, 3D gets, 3E puts, 3F printf.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A-Functions (Call 00A0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1111** Table A, numbers `40h` to `6Fh`: 40 SystemErrorUnresolvedException, 41 LoadTest, 42 Load, 43 Exec, 44 FlushCache, 45 init_a0_b0_c0_vectors, 46 GPU_dw, 47 gpu_send_dma, 48 SendGP1Command, 49 GPU_cw, 4A GPU_cwp, 4B send_gpu_linked_list, 4C gpu_abort_dma, 4D GetGPUStatus, 4E gpu_sync, 4F and 50 SystemError, 51 LoadExec, 52 GetSysSp, 53 SystemError, 54 _96_init, 55 _bu_init, 56 _96_remove, 57 to 5A nothing, 5B to 5E the text terminal's device routines, 5F to 64 the disc's, 65 to 6E the memory card's, 6F unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A-Functions (Call 00A0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1112** Table A, numbers `70h` to `BFh`: 70 _bu_init, 71 _96_init, 72 _96_remove, 78 CdAsyncSeekL, 7C CdAsyncGetStatus, 7E CdAsyncReadSector, 81 CdAsyncSetMode, 90 to 95 disc interrupt routines and set-up, 96 to 99 add the disc, card, terminal and dummy devices, 9A and 9B SystemError, 9C SetConf, 9D GetConf, 9E SetCdromIrqAutoAbort, 9F SetMem, A0 _boot, A1 SystemError, A2 EnqueueCdIntr, A3 DequeueCdIntr, A4 CdGetLbn, A5 CdReadSector, A6 CdGetStatus, A7 to AA and AE card callbacks, AB _card_info, AC _card_load, AD _card_auto, AF card_write_test, B2 _ioabort_raw, B4 GetSystemInfo. The numbers of this range not named here up to B3 do nothing (`PSF-1960`), and B5 to BF are not services (`PSF-1961`). From C0 on is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A-Functions (Call 00A0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1113** Table B, numbers `00h` to `31h`: 00 alloc_kernel_memory, 01 free_kernel_memory, 02 init_timer, 03 get_timer, 04 enable_timer_irq, 05 disable_timer_irq, 06 restart_timer, 07 DeliverEvent, 08 OpenEvent, 09 CloseEvent, 0A WaitEvent, 0B TestEvent, 0C EnableEvent, 0D DisableEvent, 0E OpenTh, 0F CloseTh, 10 ChangeTh, 12 InitPAD2, 13 StartPAD2, 14 StopPAD2, 15 PAD_init2, 16 PAD_dr, 17 ReturnFromException, 18 ResetEntryInt, 19 HookEntryInt, 1A to 1F SystemError, 20 UnDeliverEvent, 21 to 23 SystemError, 2A and 2B SystemError; 11, 24 to 29 and 2C to 31 are not services.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B-Functions (Call 00B0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1114** Table B, numbers `32h` to `FFh`: 32 to 3B are the same services as A 00 to 09 in the same order, 3C to 3F the same as A 3B to 3E, 40 cd, 41 format, 42 firstfile2, 43 nextfile, 44 rename, 45 erase, 46 undelete, 47 AddDrv, 48 DelDrv, 49 PrintInstalledDevices, 4A InitCARD2, 4B StartCARD2, 4C StopCARD2, 4D _card_info_subfunc, 4E _card_write, 4F _card_read, 50 _new_card, 51 Krom2RawAdd, 52 SystemError, 53 Krom2Offset, 54 _get_errno, 55 _get_error, 56 GetC0Table, 57 GetB0Table, 58 _card_chan, 59 testdevice, 5A SystemError, 5B ChangeClearPAD, 5C _card_status, 5D _card_wait; 5E and above are not services.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B-Functions (Call 00B0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1115** Table C: 00 EnqueueTimerAndVblankIrqs, 01 EnqueueSyscallHandler, 02 SysEnqIntRP, 03 SysDeqIntRP, 04 get_free_EvCB_slot, 05 get_free_TCB_slot, 06 ExceptionHandler, 07 InstallExceptionHandlers, 08 SysInitMemory, 09 SysInitKernelVariables, 0A ChangeClearRCnt, 0B SystemError, 0C InitDefInt, 0D SetIrqAutoAck, 0E to 11 and 14 nothing, 12 InstallDevices, 13 FlushStdInOutPut, 15 _cdevinput, 16 _cdevscan, 17 _circgetc, 18 _circputc, 19 _ioabort, 1A set_card_find_mode, 1B KernelRedirect, 1C AdjustA0Table, 1D get_card_find_mode; 1E to 7F are not services. 80 and above act as table B from 00 on.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C-Functions (Call 00C0h with function number in R9 Register)". Confirmed on a console: no.

## Memory fill, copy, compare and search

All work one byte at a time and are slow. The source gives about 160 processor cycles per byte for memcpy and 105 for bzero.

> **PSF-1201** memcpy (A 2Ah; destination, source, length) copies and returns the destination. It copies nothing when the destination is 0 or the length is above `7FFFFFFFh`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Ah) - memcpy(dst, src, len)". Confirmed on a console: no.

> **PSF-1202** memset (A 2Bh; destination, byte, length) fills and returns the destination. It returns 0 when the length is 0, and does nothing and returns 0 when the destination is 0 or the length is above `7FFFFFFFh`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Bh) - memset(dst, fillbyte, len)". Confirmed on a console: no.

> **PSF-1203** memmove (A 2Ch; destination, source, length) has a fault: it copies from the end backwards when the source is below the destination and the destination is at or beyond source plus length, and then moves one byte more than asked. For any other placement it behaves as memcpy (`PSF-1201`).
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Ch) - memmove(dst, src, len) - bugged". Confirmed on a console: no.

> **PSF-1204** memcmp (A 2Dh; first, second, length) has a fault: after the first position that differs, it returns the difference of the bytes that follow that position. A result of 0 can therefore mean equal areas, or one differing byte followed by a matching one. It returns 0 when either address is 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Dh) - memcmp(src1, src2, len) - bugged". Confirmed on a console: no.

> **PSF-1205** memchr (A 2Eh; address, byte, length) returns the address of the first matching byte, or 0. It returns without searching when the address is 0 or the length is above `7FFFFFFFh`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Eh) - memchr(src, scanbyte, len)". Confirmed on a console: no.

> **PSF-1206** bcopy (A 27h; source, destination, length) copies like memcpy with the two addresses swapped, does nothing when the source is 0, and returns the source.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(27h) - bcopy(src, dst, len)". Confirmed on a console: no.

> **PSF-1207** bzero (A 28h; destination, length) behaves as memset with the byte 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(28h) - bzero(dst, len)". Confirmed on a console: no.

> **PSF-1208** bcmp (A 29h) behaves as memcmp, fault included.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(29h) - bcmp(ptr1, ptr2, len) - bugged". Confirmed on a console: no.

## Strings

Strings end with a zero byte.

> **PSF-1301** strcat (A 15h; destination, source) appends the source and its ending zero and returns the destination. With either address 0 it does nothing and returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(15h) - strcat(dst, src)". Confirmed on a console: no.

> **PSF-1302** strncat (A 16h; destination, source, limit): when the source fits, all of it is appended with its ending zero and nothing is padded; when it does not, the last byte copied is replaced by zero. The largest number of characters copied is unknown: the source's formula for it does not work as written.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(16h) - strncat(dst, src, maxlen)". Confirmed on a console: no.

> **PSF-1303** strcmp (A 17h) returns 0 for equal strings, otherwise the signed difference of the first bytes that differ. With the first address 0 it returns -1, with the second 0 it returns 1, with both 0 it returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(17h) - strcmp(str1, str2)". Confirmed on a console: no.

> **PSF-1304** strncmp (A 18h; first, second, limit) behaves as strcmp over at most the limit's number of characters.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(18h) - strncmp(str1, str2, maxlen)". Confirmed on a console: no.

> **PSF-1305** strcpy (A 19h; destination, source) copies the string with its zero and returns the destination. With either address 0 it does nothing and returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(19h) - strcpy(dst, src)". Confirmed on a console: no.

> **PSF-1306** strncpy (A 1Ah; destination, source, limit): a source at least as long as the limit gives exactly that many characters and no ending zero; a shorter one is padded with zeros up to the limit.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(1Ah) - strncpy(dst, src, maxlen)". Confirmed on a console: no.

> **PSF-1307** strlen (A 1Bh) returns the number of characters before the zero, and 0 for address 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(1Bh) - strlen(src)". Confirmed on a console: no.

> **PSF-1308** index and strchr (A 1Ch and 1Eh; string, character) are the same: they return the address of the first such character, or 0. Asking for the zero byte gives the address of the string's end.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(1Ch) - index(src, char)". Confirmed on a console: no.

> **PSF-1309** rindex and strrchr (A 1Dh and 1Fh) are the same as `PSF-1308` for the last such character.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(1Dh) - rindex(src, char)". Confirmed on a console: no.

> **PSF-1310** strpbrk (A 20h; string, list) returns the address of the first character of the string that is in the list. It has a fault: with no match it returns the string's own address, and returns 0 only when the string is empty.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(20h) - strpbrk(src, list)". Confirmed on a console: no.

> **PSF-1311** strspn and strcspn (A 21h and 22h; string, list) return a position counted from the start of the string: the source says strspn stops at the first character that is in the list, and strcspn at the first that is not. That is the opposite of what these names usually mean, and the source itself wonders whether they are swapped: which way round is right is unknown. When nothing stops the scan they return the string's length.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(21h) - strspn(src, list)". Confirmed on a console: no.

> **PSF-1312** strtok (A 23h; string, separator list): the first call passes the string, later calls pass 0. The string is copied to a 256-byte area belonging to the BIOS, and the returned addresses point into that copy, where a separator has been replaced by zero. It returns 0 when nothing is left. What happens with longer strings is unknown beyond that they damage BIOS data.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(23h) - strtok(src, list)". Confirmed on a console: no.

> **PSF-1313** After each piece, strtok skips the separators that follow it, so with a one-character list only the first call can give an empty piece (leading separators are not necessarily skipped). With two or more different characters in the list the skipping fails and extra separators give empty pieces. For the string `,,TEXT,,,END` the list `,` gives: empty, `TEXT`, `END`, then 0. The list `,.` gives: empty, empty, `TEXT`, empty, empty, `END`, then 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(23h) - strtok(src, list)". Confirmed on a console: no.

> **PSF-1314** strstr (A 24h; string, part) returns an address or 0. It has a fault: after a partial match fails it does not go back, so `aab` is not found in `aaab`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(24h) - strstr(str,substr)". Confirmed on a console: no.

## Characters and numbers

> **PSF-1401** todigit (A 0Ah) looks at the low 8 bits: digits give 0 to 9, letters of either case 10 to 35, any other 7-bit value `0098967Fh`. Results for `80h` to `FFh` are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Ah) - todigit(char)". Confirmed on a console: no.

> **PSF-1402** toupper and tolower (A 25h and 26h) look at the low 8 bits and change the case of letters from `00h` to `7Fh`. For `80h` to `FFh` some values come back unchanged and others moved by `20h` and sign-extended; which is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(25h) - toupper(char)". Confirmed on a console: no.

> **PSF-1403** strtol (A 0Dh; string, place for the end address, base) skips leading blanks (`09h` to `0Dh`, `20h`, and some values above `7Fh`), accepts `-` but not `+`, and stops at the first character that is not a digit of the base. Letters of either case count. There is no overflow check. It returns the value and stores where it stopped. With string address 0 it returns 0 and stores nothing.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Dh) - strtol(src,src_end,base)". Confirmed on a console: no.

> **PSF-1404** In strtol, a prefix `0b` (binary), `0x` (hexadecimal) or `o` (octal, not `0o`) replaces the base asked for. Bases 2 to 11 work; 12 to 36 are accepted but faulty (with base 16, `0b11` is read as binary); any other base means 10.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Dh) - strtol(src,src_end,base)". Confirmed on a console: no.

> **PSF-1405** strtoul (A 0Ch) is as strtol but does not accept `-`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Ch) - strtoul(src,src_end,base)". Confirmed on a console: no.

> **PSF-1406** atoi and atol (A 10h and 11h) read as strtol in base 10, prefixes included, except that the octal prefix is a leading `0` instead of `o`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(10h) - atoi(src)". Confirmed on a console: no.

> **PSF-1407** atob (A 12h; string, place for the value) converts in base 10, stores the value and returns the address where it stopped.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(12h) - atob(src,num_dst)". Confirmed on a console: no.

> **PSF-1408** atof and strtod (A 0Bh and 32h) do not work: they use a unit the console does not have, and calling them stops the machine.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Bh) - atof(src)". Confirmed on a console: no.

> **PSF-1409** abs and labs (A 0Eh and 0Fh) return the absolute value. The result for the most negative 32-bit number is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(0Eh) - abs(val)". Confirmed on a console: no.

## Sorting, searching, random numbers, saved jumps

> **PSF-1501** srand (A 30h) sets a 32-bit number to the seed. Each rand (A 2Fh) first makes that number itself times `41C64E6Dh` plus `3039h`, keeping 32 bits, then returns its bits 16 to 30 (0 to `7FFFh`). The number before any srand is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(2Fh) - rand()". Confirmed on a console: no.

> **PSF-1502** qsort (A 31h; array, count, element size, comparison routine) sorts in place and returns nothing. The routine is given the addresses of two elements and returns 0 for equal, otherwise a positive or negative number. It is very slow. It needs a heap set up with at least one element's size free.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(31h) - qsort(base, nel, width, callback)". Confirmed on a console: no.

> **PSF-1503** lsearch (A 35h; key, array, count, element size, comparison routine) searches element by element and returns the matching element's address, or 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(35h) - lsearch(key, base, nel, width, callback)". Confirmed on a console: no.

> **PSF-1504** bsearch (A 36h; same arguments) searches a sorted array by halving and returns the element's address, or 0. Which of the two addresses handed to the comparison routine is the key is unknown, here and for lsearch.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(36h) - bsearch(key, base, nel, width, callback)". Confirmed on a console: no.

> **PSF-1505** setjmp (A 13h; buffer) stores `30h` bytes and returns 0: at `00h` the return address, `04h` the stack pointer, `08h` the frame pointer, `0Ch` R16 to R23, `2Ch` the global pointer, 4 bytes each. It saves nothing of the coprocessors.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(13h) - setjmp(buf)". Confirmed on a console: no.

> **PSF-1506** longjmp (A 14h; buffer, value) restores those registers and returns from the earlier setjmp with the value. A value of 0 is passed on as 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(14h) - longjmp(buf,param)". Confirmed on a console: no.

> **PSF-1507** _ioabort_raw (A B2h; value) jumps back to a saved point the BIOS keeps for failed input and output, with that value. _ioabort (C 19h; two strings) prints both, then does the same with 1; the second string may print as garbage. A B2h is missing on the oldest version.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(19h) - _ioabort(txt1,txt2)". Confirmed on a console: no.

## Heap and memory settings

> **PSF-1601** InitHeap (A 39h; address, size) sets where the heap is. Nothing is allocated before it is called. Calling it again can be used to free everything.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(39h) - InitHeap(addr,size)". Confirmed on a console: no.

> **PSF-1602** malloc (A 33h; size) returns a block aligned to 4 bytes, the size rounded up to a multiple of 4, in the same memory mirror as the heap address given. It fails before InitHeap. On failure it returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(38h) - realloc(old_buf,new_siz)". Confirmed on a console: no.

> **PSF-1603** free (A 34h; block) returns nothing and checks nothing. Passing anything but a block from the heap, 0 included, can corrupt memory or cause a memory exception.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(34h) - free(buf)". Confirmed on a console: no.

> **PSF-1604** calloc (A 37h; count, size) allocates their product, clears it and returns it, or 0 on failure.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(37h) - calloc(sizx,sizy)". Confirmed on a console: no.

> **PSF-1605** realloc (A 38h; block, new size): with block 0 it acts as malloc; with size 0 it frees the block and the result is meaningless; otherwise it allocates a new block, copies, frees the old one and returns the new one, or 0 on failure.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(38h) - realloc(old_buf,new_siz)". Confirmed on a console: no.

> **PSF-1606** realloc copies the new size even when the old block was smaller, so it reads past the old block. With main memory set to 2 MB this can reach past the end of memory and crash.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(38h) - realloc(old_buf,new_siz)". Confirmed on a console: no.

> **PSF-1607** alloc_kernel_memory and free_kernel_memory (B 00h and 01h) work like malloc and free on a separate pool that is ready without set-up. Its size and failure result are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(00h) - alloc_kernel_memory(size)". Confirmed on a console: no.

> **PSF-1608** SetConf (A 9Ch; number of events, number of threads, stack top) discards all interrupt handlers added to the BIOS, all events, all threads but the current one and all blocks of the separate pool, sets up the new numbers with the BIOS's own handlers, keeps the current stack pointer and returns. Its starting values usually come from `SYSTEM.CNF`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(9Ch) - SetConf(num_EvCB, num_TCB, stacktop)". Confirmed on a console: no.

> **PSF-1609** GetConf (A 9Dh; three addresses) writes the number of events, the number of threads and the stack top to them. It gives no result.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(9Dh) - GetConf(num_EvCB_dst, num_TCB_dst, stacktop_dst)". Confirmed on a console: no.

> **PSF-1610** SetMem (A 9Fh; megabytes) sets the usable memory size, 2 or 8 on home and development consoles, and the word of `PSF-1016` follows.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(9Fh) - SetMem(megabytes)". Confirmed on a console: no.

## Text output and input

> **PSF-1701** putchar (A 3Ch or B 3Dh) writes one character to file handle 1. A tab becomes spaces up to the next multiple of 8 columns, a line feed becomes CR LF, backspace and bell pass through.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Ch) or B(3Dh) - putchar(char)". Confirmed on a console: no.

> **PSF-1702** puts (A 3Eh or B 3Fh) writes a string with no `%` handling. An empty string writes nothing; address 0 writes the six characters `<NULL>` with no line end. Whether a line end is added after a string is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Eh) or B(3Fh) - puts(src)". Confirmed on a console: no.

> **PSF-1703** getchar (A 3Bh or B 3Ch) reads one character from file handle 0 and keeps its low 7 bits.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Bh) or B(3Ch) - getchar()". Confirmed on a console: no.

> **PSF-1704** gets (A 3Dh or B 3Eh; 128-byte buffer) reads a line, echoing it, and returns the buffer's address. Carriage return or line feed ends it: a zero is stored and a line feed written. Tab is taken as one space. Backspace or `7Fh` removes the last character, if any, and writes backspace, space, backspace. The byte `16h` makes the next byte be taken as it is. A full buffer (about 125 characters) or another control character writes a bell.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Dh) or B(3Eh) - gets(dst)". Confirmed on a console: no.

> **PSF-1705** printf (A 3Fh; format, values) takes values from R5 to R7 and then the stack from the stack pointer plus `10h`, each 32 bits, and writes each character as putchar does.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1706** printf's conversions: `c` character; `s` string; `i`, `d`, `D` signed decimal; `u`, `U` unsigned decimal; `o`, `O` unsigned octal; `x`, `p` hexadecimal in small letters; `X` in capitals; `n` stores the length written so far at the address given. There is no binary and no floating point conversion listed. What `s` does with address 0 is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1707** printf's modifiers: `+` or space puts a sign before positive signed numbers; `-` pads on the right; `#` adds `0x`, `0X` or a leading 0; `0` pads with zeros; a width is a number not starting with 0, or `*` to take it from a value (negative means pad on the right); `.number` or `.*` gives a clipping width; `h` means 16 bits, `l` 32 bits; `L` appears to do nothing.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1708** A printf fault: an unsigned 16-bit value given with `h` is sign-extended and printed as a large number. The largest width or output length is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1709** FlushStdInOutPut (C 13h) closes and reopens file handles 0 and 1. Some BIOS services print messages through printf, and closing these handles without reopening them can make those services unstable.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(13h) - FlushStdInOutPut()". Confirmed on a console: no.

> **PSF-1710** KernelRedirect (C 1Bh; choice) sets where text goes: 1 the serial terminal, 0 a dummy that discards it, any other value leaves no terminal device. Choosing 1 on a console without the serial hardware hangs it.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(1Bh) - KernelRedirect(ttyflag)". Confirmed on a console: no.

> **PSF-1711** PrintInstalledDevices (B 49h) prints the long and short names of the installed devices and gives no result.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(49h) - PrintInstalledDevices()". Confirmed on a console: no.

> **PSF-1712** Device names are case-sensitive, usually small letters, and a file name starts with one, followed by a port number in hexadecimal (either case) and a colon: `cdrom:`, `bu00:` and `bu10:` (memory card slots 1 and 2), `tty00:`. A device name cannot end in a hexadecimal digit. One game (Castlevania) tries to open `sim:`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Device Names". Confirmed on a console: no.

> **PSF-1713** DelDrv (B 48h; short device name in small letters) removes a device. Its result is unknown, and so is the layout of what AddDrv (B 47h) is given.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B-Functions (Call 00B0h with function number in R9 Register)". Confirmed on a console: no.

## General file services

What differs on a memory card is in `facts-pad-card.md`. The disc's own services are left for the disc card.

> **PSF-1801** At most 16 files are open at once, two of them held for text input and output. cd, testdevice, erase, undelete, format, firstfile2 and rename need a free handle for a moment.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(00h) or B(32h) - open(filename, accessmode)". Confirmed on a console: no.

> **PSF-1802** open (A 00h or B 32h; name, mode) returns a handle from 0 to 15, or -1. Mode bits: 0 read, 1 write, 2 do not wait when the terminal has no input, 9 create (memory card), 15 do not wait for the transfer (memory card), 16 to 31 size in blocks of a new card file. Bits 0 and 1 are not acted on, but a mode of 0 does not work.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(00h) or B(32h) - open(filename, accessmode)". Confirmed on a console: no.

> **PSF-1803** lseek (A 01h or B 33h; handle, offset, kind): kind 0 counts from the start, 1 from the current position in either direction, 2 is meant to count from the end and works wrongly. A move past the end is not checked. The result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(01h) or B(33h) - lseek(fd, offset, seektype)". Confirmed on a console: no.

> **PSF-1804** read (A 02h or B 34h; handle, destination, length) returns the number of bytes read, or -1. Transfers are in units of `800h` bytes on the disc and `80h` bytes on a memory card.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(02h) or B(34h) - read(fd, dst, length)". Confirmed on a console: no.

> **PSF-1805** write (A 03h or B 35h; handle, source, length) returns the number of bytes written, in units of `80h` on a memory card. On the disc it returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(03h) or B(35h) - write(fd, src, length)". Confirmed on a console: no.

> **PSF-1806** close (A 04h or B 36h; handle) returns the handle, or -1 on failure.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(04h) or B(36h) - close(fd)". Confirmed on a console: no.

> **PSF-1807** getc (A 08h or B 3Ah; handle) reads one byte and returns it sign-extended, or -1 on error, so a byte `FFh` and an error look alike.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(08h) or B(3Ah) - getc(fd)". Confirmed on a console: no.

> **PSF-1808** putc (A 09h or B 3Bh; character, handle, in that order) writes one byte and returns the number written, or -1.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(09h) or B(3Bh) - putc(char, fd)". Confirmed on a console: no.

> **PSF-1809** cd (B 40h; path with device name) sets the one current directory and returns 1, or 0 on failure, without checking that the directory exists. Later names may leave out the directory but not the device. On the disc it reads the directory list from the disc again.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(40h) - cd(name)". Confirmed on a console: no.

> **PSF-1810** firstfile2 (B 42h; name pattern, entry buffer) returns the buffer's address for the first match, or 0; nextfile (B 43h; entry buffer) does the same for the next. `?` stands for one character and `*` for everything after it, so nothing may follow `*`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(42h) - firstfile2(filename,direntry)". Confirmed on a console: no.

> **PSF-1811** `?` also works in other file services, which act on the first matching name only. When `?` lines up with the end of a name, the rest of the pattern is ignored: `FILE?.DAT` also matches `FILE`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(42h) - firstfile2(filename,direntry)". Confirmed on a console: no.

> **PSF-1812** A search in progress uses a file handle without reserving it, so file calls made during the search can disturb it. On the disc, a changed disc is not noticed during a search.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(42h) - firstfile2(filename,direntry)". Confirmed on a console: no.

> **PSF-1813** The entry buffer: `00h` name, 20 bytes, ending in zero; `14h` attribute (0 on disc; on a card `50h` normal, `A0h` deleted); `18h` size; `1Ch` address of a next entry, apparently unused; `20h` first sector; `24h` unused. Each field after the name is 4 bytes.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(42h) - firstfile2(filename,direntry)". Confirmed on a console: no.

> **PSF-1814** rename (B 44h; old, new), erase (B 45h; name), undelete (B 46h; name) and format (B 41h; device) return 1 on success and 0 on failure. format removes every file on the device.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(44h) - rename(old_filename, new_filename)". Confirmed on a console: no.

> **PSF-1815** ioctl (A 05h or B 37h; handle, command, argument) is used for the terminal only; its commands are unknown here. isatty (A 07h or B 39h; handle) is set only for the serial terminal. testdevice (B 59h; device name) checks the name and does nothing further for `cdrom`, `bu` and `tty`; its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS File Functions". Confirmed on a console: no.

> **PSF-1816** _get_errno (B 54h) returns the error number of the last file call that failed. Successful calls do not clear it, and firstfile2 and nextfile do not set it. _get_error (B 55h; handle) returns the same for one handle, or -1 for a handle that is invalid or unused.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(54h) - _get_errno()". Confirmed on a console: no.

> **PSF-1817** File error numbers: `00h` none; `02h` not found; `06h` bad port number; `09h` bad or unused handle; `10h` general error (transfer fault, unformatted card, disc changed); `11h` already exists; `12h` rename across devices; `13h` unknown device; `16h` not on a sector boundary, at or past the end of the file, or unknown seek kind or ioctl command; `18h` no free handle; `1Ch` not enough free card blocks.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Error Numbers for B(54h) and B(55h)". Confirmed on a console: no.

## Loading and running programs

> **PSF-1851** LoadTest (A 41h; name, buffer) reads a program's header only and copies header bytes `10h` to `4Bh` to the buffer, so the first address is at buffer offset `00h` and the other fields of `PSF-1008` follow in order.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(41h) - LoadTest(filename, headerbuf)". Confirmed on a console: no.

> **PSF-1852** Load (A 42h; name, buffer) does the same, also loads the program to its address and flushes the instruction cache. Loading does not check whether the memory is in use by the heap. Results of LoadTest and Load are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(42h) - Load(filename, headerbuf)". Confirmed on a console: no.

> **PSF-1853** Exec (A 43h; header buffer, first parameter, second parameter) clears the named area, sets the stack as in `PSF-1009`, and enters the program with the two parameters in R4 and R5. If the program returns, the caller's registers are restored and Exec returns 1. While the program runs, the bytes reserved in the header buffer (file offsets `38h` to `4Bh`) hold the caller's state and must not be overwritten.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(43h) - Exec(headerbuf, param1, param2)". Confirmed on a console: no.

> **PSF-1854** LoadExec (A 51h; name, stack base, stack offset) turns interrupts on, loads the named program with the given stack values and runs it with parameters 1 and 0. The part of the name after the device is made capitals and `;1` is added when there is no version; about 31 characters fit.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(51h) - LoadExec(filename, stackbase, stackoffset)". Confirmed on a console: no.

> **PSF-1855** If LoadExec's program returns or cannot be loaded, the BIOS loads the boot program again with its earlier stack values and runs it; if that returns too, the machine stops. LoadExec is not meant to be nested.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(51h) - LoadExec(filename, stackbase, stackoffset)". Confirmed on a console: no.

> **PSF-1856** The source reports a fault in that reload: the start of the program's name is used as a memory address and causes an exception. When exactly it happens is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(51h) - LoadExec(filename, stackbase, stackoffset)". Confirmed on a console: no.

> **PSF-1857** FlushCache (A 44h) makes the processor read instructions from memory again. A program needs it after loading code by DMA, by read or by the disc's sector read, and may need it after changing code. In the original, an interrupt arriving during this call can make it never return.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(44h) - FlushCache()". Confirmed on a console: no.

## Graphics helpers, font, system information, stopping

> **PSF-1901** GPU_dw (A 46h; x, y, width, height, source) waits until the graphics chip can receive, then writes the rectangle to video memory word by word without DMA. The word count is width times height divided by 2, so with an odd product the last pixel is never sent and the chip stays waiting. Its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(46h) - GPU_dw(Xdst,Ydst,Xsiz,Ysiz,src)". Confirmed on a console: no.

> **PSF-1902** gpu_send_dma (A 47h; same arguments) does gpu_sync, then sends the rectangle by DMA. With width times height not a multiple of 32 the end is not sent and the chip stays waiting. It returns the address of the graphics data port.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(47h) - gpu_send_dma(Xdst,Ydst,Xsiz,Ysiz,src)". Confirmed on a console: no.

> **PSF-1903** SendGP1Command (A 48h; word) writes the word to the graphics control port and leaves R2 unchanged.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(48h) - SendGP1Command(gp1cmd)". Confirmed on a console: no.

> **PSF-1904** GPU_cw (A 49h; word) does gpu_sync, writes one word to the graphics command port and returns gpu_sync's result. GPU_cwp (A 4Ah; address, count) does gpu_sync, writes that many words, command first, and returns 0.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(4Ah) - GPU_cwp(src,num)". Confirmed on a console: no.

> **PSF-1905** send_gpu_linked_list (A 4Bh; address) does gpu_sync, starts sending a linked drawing list by DMA and returns without waiting, with no result. It prints status messages as text.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(4Bh) - send_gpu_linked_list(src)". Confirmed on a console: no.

> **PSF-1906** gpu_abort_dma (A 4Ch) stops graphics DMA, then sends control commands `04h` (graphics DMA off), `02h` (graphics interrupt acknowledged) and `01h` (command buffer reset), and returns the control port's address, `1F801814h`. GetGPUStatus (A 4Dh) returns the status register.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(4Ch) - gpu_abort_dma()". Confirmed on a console: no.

> **PSF-1907** gpu_sync (A 4Eh): with graphics DMA off, waits for the chip to be ready, with a long time limit; with DMA on, waits for the transfer to end, also with a time limit, then for the chip with none, then turns DMA off with control command `04h`. It returns 0, or -1 when the time limit passed.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(4Eh) - gpu_sync()". Confirmed on a console: no.

> **PSF-1920** Krom2RawAdd (B 51h; Shift-JIS code) returns the address in the console's ROM of that character's picture, for codes `8140h` to `84BEh` (letters and symbols) and `889Fh` to `9872h` (Japanese characters), and -1 otherwise.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(51h) - Krom2RawAdd(shiftjis_code)". Confirmed on a console: no.

> **PSF-1921** Those characters are 16 by 15 pixels. How their bytes are laid out is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Character Sets in ROM (112Kbytes)". Confirmed on a console: no.

> **PSF-1922** Krom2Offset (B 53h; Shift-JIS code) returns the character's offset within its set. Its unit and error result are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(53h) - Krom2Offset(shiftjis_code)". Confirmed on a console: no.

> **PSF-1923** The ROM also holds characters 8 by 15 pixels for single-byte codes `21h` to `7Eh` (as ASCII, but with a yen sign at `5Ch` and an overline at `7Eh`) and further small sets. Whether any service gives their addresses is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Character Sets in ROM (112Kbytes)". Confirmed on a console: no.

> **PSF-1940** GetSystemInfo (A B4h; index): 0 the BIOS date as packed decimal year, month, day; 1 flags, usually 3; 2 a version text; 5 memory size in kilobytes, following SetMem; 0Fh and 10h and above, 0. The oldest version lacks this service.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(B4h) - GetSystemInfo(index)". Confirmed on a console: no.

> **PSF-1941** GetSystemInfo indexes 3, 4 and 6 to 0Eh give 16-bit values: 3 and 4 are usually 0; 6 to 0Eh are usually 0, `400h`, 0, `200h`, 0, 0, 1, 1, 1. Their meaning is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(B4h) - GetSystemInfo(index)". Confirmed on a console: no.

> **PSF-1942** In many console versions a version text in ROM ends in a letter for the region. Whether any game reads it, and through which address or service, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(B4h) - GetSystemInfo(index)". Confirmed on a console: no.

> **PSF-1950** exit (A 06h or B 38h; code) and _exit (A 3Ah; code) do not return: the machine stops.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Ah) - _exit(exitcode)". Confirmed on a console: no.

> **PSF-1951** _boot (A A0h) restarts the BIOS and boots the disc again, without the opening screens, the logo check or the menu, and without reading `SYSTEM.CNF` again, so it works only with the same start-up settings.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(A0h) - _boot()". Confirmed on a console: no.

> **PSF-1952** SystemError (A A1h; type `B` or `D`, error code), SystemErrorUnresolvedException (A 40h) and the numbers listed as SystemError in the tables stop the machine. The meaning of the codes is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(A1h) - SystemError(type,errorcode)". Confirmed on a console: no.

> **PSF-1960** These numbers do nothing and return 0: A 57h to 5Ah, 73h to 77h, 79h to 7Bh, 7Dh, 7Fh, 80h, 82h to 8Fh, B0h, B1h, B3h; C 0Eh to 11h and 14h.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(57h..5Ah,73h..77h,79h..7Bh,7Dh,7Fh..80h,82h..8Fh,B0h..B1h,B3h)". Confirmed on a console: no.

> **PSF-1961** Numbers that are not services (A B5h to BFh; B 11h, 24h to 29h, 2Ch to 31h, 5Eh to FFh; C 1Eh to 7Fh) do not come back in any useful way: the program is expected to crash.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(B5h..BFh) B(11h,24h..29h,2Ch..31h,5Eh..FFh) C(1Eh..7Fh) - N/A - Jump 0". Confirmed on a console: no.

## Further points

Added on 2026-12-29, read from the commit named at the top of this file. `PSF-1963`, `PSF-1964` and `PSF-1966` rest partly on a restatement of a part of the page that was not seen as page text.

> **PSF-1508** The result of srand is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(30h) - srand(seed)". Confirmed on a console: no.

> **PSF-1509** What _ioabort and A B2h (`PSF-1507`) do when no file service is under way, and what a file service returns after being cut short by one, are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(19h) - _ioabort(txt1,txt2)". Confirmed on a console: no.

> **PSF-1611** What SetConf does with numbers there is no room for is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(9Ch) - SetConf(num_EvCB, num_TCB, stacktop)". Confirmed on a console: no.

> **PSF-1612** The result of InitHeap is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(39h) - InitHeap(addr,size)". Confirmed on a console: no.

> **PSF-1716** The results of printf, puts and putchar are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1717** In printf it is unknown whether `+` and space affect conversions other than signed decimal, what `%%` and an unknown conversion character write, and what a precision does with a number.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Fh) - Printf(txt,param1,param2,etc.)". Confirmed on a console: no.

> **PSF-1718** With no terminal connected (the dummy device), whether getchar and gets return, and what they give, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(3Dh) or B(3Eh) - gets(dst)". Confirmed on a console: no.

> **PSF-1962** What GetSysSp (A 52h) returns is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A-Functions (Call 00A0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1963** A 96h, 97h, 98h and 99h take no arguments and add the disc, memory card, terminal and dummy terminal device. Their results, and what adding a device twice does, are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS More Internal Functions". Confirmed on a console: no.

> **PSF-1964** SysInitMemory (C 08h; address, size) sets up the separate pool of `PSF-1607` and discards what was allocated in it. Its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS More Internal Functions". Confirmed on a console: no.

> **PSF-1965** What a program can observe of C 09h (SysInitKernelVariables, no arguments) is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS More Internal Functions". Confirmed on a console: no.

> **PSF-1966** InstallDevices (C 12h; a terminal flag) installs the terminal, disc and memory card devices. What the flag's values mean and what it returns are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS More Internal Functions". Confirmed on a console: no.

> **PSF-1967** For C 15h (_cdevinput), 16h (_cdevscan), 17h (_circgetc), 18h (_circputc) and 1Ch (AdjustA0Table), what they do for a program that calls them and what they return are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C-Functions (Call 00C0h with function number in R9 Register)". Confirmed on a console: no.

> **PSF-1968** There is room for 10 devices at once. What AddDrv (B 47h), InstallDevices (C 12h) or A 96h to 99h do and return when there is no room left is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS Control Blocks". Confirmed on a console: no.

> **PSF-1818** What open, format, erase, undelete, rename and firstfile2 do on a device that has no files, such as `tty`, what they return and which error number follows, are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS File Functions". Confirmed on a console: no.

> **PSF-1613** SetMem (A 9Fh) on home and development consoles supports only 2 and 8. What it does with any other value is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(9Fh) - SetMem(megabytes)". Confirmed on a console: no.

## Open points

These are needs that are not stated as facts above. They are not for a writer to fill from memory.

- **Programs that change the BIOS in memory.** The source says most games do, and names Wipeout 2097 as the only one seen that does not. What they expect to find cannot be stated as something a game observes under the rules.
- **Values at address 0.** Beyond `PSF-1015`, the source names a game (Fade to Black) that depends on particular byte values there. They cannot be stated under the rules.
- For both, [the user has decided](../provenance/decisions.md): support only what can be written as a fact, log what a game tried, and let players use their own BIOS file for games that fail.
- Points marked "unknown" above are to be measured on a console or settled by the user before code relies on them.

> **PSF-1970** Most games change parts of the BIOS in memory after starting. Wipeout 2097 is the only game the source has seen that does not.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS Patches". Confirmed on a console: no.
