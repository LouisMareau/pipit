//! The I/O registers (04000000h–04FFFFFFh) as each CPU sees them. Both CPUs
//! share most addresses but not most registers: the engines and VRAM control
//! are the ARM9's, the sound, SPI and extra keys the ARM7's.

use super::{Bus, ARM7, ARM9};
use crate::irq::Interrupt;
use crate::unanswered::kind;

impl Bus {
    /// A 2D engine's registers: `e` is 0 for A (000h), 1 for B (1000h).
    /// A 2D engine's registers: `e` is 0 for A (000h), 1 for B (1000h). Engine
    /// A also has the 3D display control, the capture control and the FIFO.
    fn engine_read(&self, e: usize, reg: u32) -> u16 {
        match reg {
            0x060 if e == 0 => self.gpu3d.read_io16(reg),
            0x064 if e == 0 => self.video.dispcapcnt as u16,
            0x066 if e == 0 => (self.video.dispcapcnt >> 16) as u16,
            _ => self.video.engines[e].read_reg(reg),
        }
    }

    fn engine_write(&mut self, e: usize, reg: u32, value: u16, mask: u16) {
        let v = u32::from(value & mask);
        let m = u32::from(mask);
        match reg {
            0x060 if e == 0 => self.gpu3d.write_disp3dcnt(value, mask),
            0x064 if e == 0 => {
                self.video.dispcapcnt = ((self.video.dispcapcnt & !m) | v) & 0xEF3F_1F1F
            }
            0x066 if e == 0 => {
                self.video.dispcapcnt =
                    ((self.video.dispcapcnt & !(m << 16)) | (v << 16)) & 0xEF3F_1F1F;
            }
            // The FIFO takes whole words (io_write32).
            0x068 | 0x06A if e == 0 => {}
            _ => self.video.engines[e].write_reg(reg, value, mask),
        }
    }

    pub fn io_read16(&mut self, cpu: usize, reg: u32) -> u16 {
        match reg {
            0x004 => self.video.read_dispstat(cpu),
            0x006 => self.video.vcount,
            0x000..=0x06F if cpu == ARM9 => self.engine_read(0, reg),
            0x1000..=0x106F if cpu == ARM9 => self.engine_read(1, reg - 0x1000),
            0x0B0..=0x0DF => self.dma[cpu].read_io(reg),
            0x0E0..=0x0EF if cpu == ARM9 => {
                (self.dma[ARM9].fill[((reg - 0xE0) / 4) as usize] >> ((reg & 2) * 8)) as u16
            }
            0x100..=0x10F => self.timers[cpu].read_io(reg, self.time[cpu]),
            0x130 => self.keys,
            0x132 => self.keycnt[cpu],
            0x136 if cpu == ARM7 => u16::from(self.ext_keys),
            0x138 if cpu == ARM7 => u16::from(self.rtc.read()),
            0x180 => self.ipc.read_sync(cpu),
            0x184 => self.ipc.read_cnt(cpu),
            0x1A0 => self.cart.auxspicnt,
            0x1A2 => u16::from(self.cart.auxspi_data),
            0x1A4 => self.cart.read_romctrl() as u16,
            0x1A6 => (self.cart.read_romctrl() >> 16) as u16,
            0x1A8..=0x1AE => {
                let i = (reg - 0x1A8) as usize;
                u16::from_le_bytes([self.cart.command[i], self.cart.command[i + 1]])
            }
            0x1C0 if cpu == ARM7 => self.spi.cnt,
            0x1C2 if cpu == ARM7 => u16::from(self.spi.read_data()),
            0x204 => {
                if cpu == ARM9 {
                    self.exmemcnt
                } else {
                    (self.exmemcnt & 0xFF80) | (self.exmemstat7 & 0x7F)
                }
            }
            0x206 if cpu == ARM7 => self.wifiwaitcnt,
            0x208 | 0x210 | 0x212 | 0x214 | 0x216 => self.irq[cpu].read_io(reg),
            0x240 => {
                if cpu == ARM9 {
                    u16::from_le_bytes([self.video.vram.cnt[0], self.video.vram.cnt[1]])
                } else {
                    u16::from(self.video.vram.arm7_banks()) | u16::from(self.wramcnt) << 8
                }
            }
            0x242 if cpu == ARM9 => {
                u16::from_le_bytes([self.video.vram.cnt[2], self.video.vram.cnt[3]])
            }
            0x244 if cpu == ARM9 => {
                u16::from_le_bytes([self.video.vram.cnt[4], self.video.vram.cnt[5]])
            }
            0x246 if cpu == ARM9 => u16::from_le_bytes([self.video.vram.cnt[6], self.wramcnt]),
            0x248 if cpu == ARM9 => {
                u16::from_le_bytes([self.video.vram.cnt[7], self.video.vram.cnt[8]])
            }
            0x280..=0x2BF if cpu == ARM9 => self.math.read_io(reg),
            0x320..=0x3BF | 0x600..=0x6A3 if cpu == ARM9 => self.gpu3d.read_io16(reg),
            0x300 => u16::from(self.postflg[cpu]),
            0x304 => {
                if cpu == ARM9 {
                    self.video.powcnt1
                } else {
                    self.powcnt2
                }
            }
            0x400..=0x51F if cpu == ARM7 => self.sound.read_io(reg),
            _ => 0,
        }
    }

    pub fn io_read32(&mut self, cpu: usize, reg: u32) -> u32 {
        match reg {
            0x10_0000 => {
                let (word, signals) = self.ipc.receive(cpu);
                self.apply_ipc(cpu, signals);
                word
            }
            0x10_0010 => {
                let word = self.cart.read_data(&mut self.scheduler);
                self.card_check();
                word
            }
            0x0E0..=0x0EC if cpu == ARM9 => self.dma[ARM9].fill[((reg - 0xE0) / 4) as usize],
            0x1A4 => self.cart.read_romctrl(),
            _ => {
                u32::from(self.io_read16(cpu, reg)) | u32::from(self.io_read16(cpu, reg + 2)) << 16
            }
        }
    }

    pub fn io_write16(&mut self, cpu: usize, reg: u32, value: u16, mask: u16) {
        let v = value & mask;
        match reg {
            0x004 => self.video.write_dispstat(cpu, value, mask),
            0x000..=0x06F if cpu == ARM9 => self.engine_write(0, reg, value, mask),
            0x1000..=0x106F if cpu == ARM9 => self.engine_write(1, reg - 0x1000, value, mask),
            0x0B0..=0x0DF => self.dma[cpu].write_io(reg, value, mask),
            0x0E0..=0x0EF if cpu == ARM9 => {
                let fill = &mut self.dma[ARM9].fill[((reg - 0xE0) / 4) as usize];
                let shift = (reg & 2) * 8;
                *fill = (*fill & !(u32::from(mask) << shift)) | (u32::from(v) << shift);
            }
            0x100..=0x10F => {
                let now = self.time[cpu];
                self.timers[cpu].write_io(reg, value, mask, now, &mut self.scheduler);
            }
            0x132 => self.keycnt[cpu] = (self.keycnt[cpu] & !mask) | v,
            0x138 if cpu == ARM7 => {
                if mask & 0x00FF != 0 {
                    let now = self.time[ARM7];
                    self.rtc.write(value as u8, now);
                }
            }
            0x180 => {
                let signals = self.ipc.write_sync(cpu, value, mask);
                self.apply_ipc(cpu, signals);
            }
            0x184 => {
                let signals = self.ipc.write_cnt(cpu, value, mask);
                self.apply_ipc(cpu, signals);
            }
            0x1A0 => self.cart.write_auxspicnt(value, mask),
            0x1A2 => {
                if mask & 0x00FF != 0 {
                    self.cart.write_auxspi_data(value as u8);
                    let command = self.cart.backup.take_unknown_command();
                    self.note_request(cpu, command.map(|c| (kind::SAVE_COMMAND, c)));
                }
            }
            0x1A4 => self.write_romctrl(cpu, u32::from(value), u32::from(mask)),
            0x1A6 => self.write_romctrl(cpu, u32::from(value) << 16, u32::from(mask) << 16),
            0x1A8..=0x1AE => {
                let i = (reg - 0x1A8) as usize;
                if mask & 0x00FF != 0 {
                    self.cart.command[i] = value as u8;
                }
                if mask & 0xFF00 != 0 {
                    self.cart.command[i + 1] = (value >> 8) as u8;
                }
            }
            0x1C0 if cpu == ARM7 => self.spi.write_cnt(value, mask),
            0x1C2 if cpu == ARM7 => {
                if mask & 0x00FF != 0 {
                    if self.spi.write_data(value as u8) {
                        self.raise(ARM7, Interrupt::Spi);
                    }
                    let request = self.spi.take_unanswered();
                    self.note_request(ARM7, request);
                }
            }
            0x204 => {
                if cpu == ARM9 {
                    self.exmemcnt = (self.exmemcnt & !mask) | v;
                } else {
                    self.exmemstat7 = (self.exmemstat7 & !mask) | (v & 0x7F);
                }
            }
            0x206 if cpu == ARM7 => self.wifiwaitcnt = (self.wifiwaitcnt & !mask) | v,
            0x208 | 0x210 | 0x212 | 0x214 | 0x216 => self.irq[cpu].write_io(reg, value, mask),
            0x240 | 0x242 | 0x244 | 0x246 | 0x248 if cpu == ARM9 => {
                let first = ((reg - 0x240) / 2 * 2) as usize;
                for (k, byte) in [(first, value as u8), (first + 1, (value >> 8) as u8)] {
                    if mask & (0xFF << ((k & 1) * 8)) == 0 {
                        continue;
                    }
                    match k {
                        7 => self.wramcnt = byte & 3,
                        n => self.video.vram.write_cnt(if n > 7 { n - 1 } else { n }, byte),
                    }
                }
            }
            0x280..=0x2BF if cpu == ARM9 => self.math.write_io(reg, value, mask),
            0x320..=0x3BF | 0x600..=0x6A3 if cpu == ARM9 => {
                if self.gpu3d.write_io16(reg, value, mask) {
                    self.raise(ARM9, Interrupt::GxFifo);
                }
            }
            0x300 => {
                if mask & 0x00FF != 0 {
                    self.postflg[cpu] |= value as u8 & if cpu == ARM9 { 3 } else { 1 };
                }
                if cpu == ARM7 && mask & 0xFF00 != 0 && (value >> 8) & 0xC0 != 0 {
                    self.irq[ARM7].halted = true;
                }
            }
            0x304 => {
                if cpu == ARM9 {
                    self.video.powcnt1 = (self.video.powcnt1 & !mask) | (v & 0x820F);
                } else {
                    self.powcnt2 = (self.powcnt2 & !mask) | (v & 3);
                }
            }
            0x400..=0x51F if cpu == ARM7 => {
                let (sound, mem) = self.sound_parts();
                sound.write_io(reg, value, mask, &mem);
            }
            _ => {}
        }
    }

    pub fn io_write32(&mut self, cpu: usize, reg: u32, value: u32) {
        match reg {
            0x068 if cpu == ARM9 => self.video.push_fifo(value),
            0x400..=0x5FF if cpu == ARM9 => self.write_3d_command(reg, value),
            0x600 if cpu == ARM9 => {
                if self.gpu3d.write_gxstat(value, 0xFFFF_FFFF) {
                    self.raise(ARM9, Interrupt::GxFifo);
                }
            }
            0x188 => {
                let signals = self.ipc.send(cpu, value);
                self.apply_ipc(cpu, signals);
            }
            0x0E0..=0x0EC if cpu == ARM9 => {
                self.dma[ARM9].fill[((reg - 0xE0) / 4) as usize] = value
            }
            0x1A4 => self.write_romctrl(cpu, value, 0xFFFF_FFFF),
            _ => {
                self.io_write16(cpu, reg, value as u16, 0xFFFF);
                self.io_write16(cpu, reg + 2, (value >> 16) as u16, 0xFFFF);
            }
        }
    }
}
