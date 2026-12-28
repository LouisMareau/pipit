//! Video memory. It belongs to the console, whatever draws into it.

use serde::{Deserialize, Serialize};

/// In pixels of 16 bits: 5 each for red, green and blue from the lowest up, and
/// the mask bit.
pub const WIDTH: usize = 1024;
pub const HEIGHT: usize = 512;
const BYTES: usize = 2 * WIDTH * HEIGHT;

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub struct Vram {
    /// Two for each pixel, the lower first, in rows.
    #[serde(with = "pipit_common::snapshot::bytes_box")]
    bytes: Box<[u8; BYTES]>,
}

impl Default for Vram {
    fn default() -> Self {
        Self { bytes: crate::memory::zeroed() }
    }
}

impl Vram {
    /// Outside of it one comes in again at the other side.
    #[inline]
    fn index(x: u32, y: u32) -> usize {
        2 * ((y as usize % HEIGHT) * WIDTH + x as usize % WIDTH)
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> u16 {
        let at = Self::index(x, y);
        u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, pixel: u16) {
        let at = Self::index(x, y);
        self.bytes[at..at + 2].copy_from_slice(&pixel.to_le_bytes());
    }

    /// All of it, two bytes for each pixel, in rows.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..]
    }

    /// Takes over what `from` holds, staying where it is.
    pub(crate) fn restore(&mut self, from: &Self) {
        self.bytes.copy_from_slice(&from.bytes[..]);
    }
}
