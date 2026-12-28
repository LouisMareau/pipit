//! The list between the graphics chip's ports and whatever draws: plain data
//! that says everything a drawing needs, so that a renderer knows neither the
//! console nor the settings that came before.

/// One thing to draw. Coordinates are those of video memory with the drawing
/// offset added. They can lie outside it: see [`Area`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Sets a block to one colour. It goes round the edges of video memory, and
    /// no setting has a say in it.
    Fill { x: u32, y: u32, width: u32, height: u32, color: u16 },
    /// A triangle that is not too large. A shape with four corners is two.
    Triangle { corners: [Corner; 3], shaded: bool, paint: Paint },
    /// A line with both its ends. One of many points is several.
    Line { ends: [Corner; 2], paint: Paint },
    /// `at` is the upper left corner, with the texture's coordinates there.
    Rectangle { at: Corner, width: u32, height: u32, flip: [bool; 2], paint: Paint },
    /// Copies a block inside video memory. It goes round the edges.
    Copy { from: [u32; 2], to: [u32; 2], width: u32, height: u32, mask: Mask },
    /// Pixels sent by the program, at most a row, from `x` to the right. They go
    /// round the edge.
    Write { x: u32, y: u32, pixels: Vec<u16>, mask: Mask },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Corner {
    pub x: i32,
    pub y: i32,
    /// Red, green and blue.
    pub color: [u8; 3],
    /// Column and row in the texture page.
    pub texel: [u8; 2],
}

/// How the pixels of a shape come about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub area: Area,
    pub texture: Option<Texture>,
    /// Set if the shape is semi-transparent. With a texture that is only so where
    /// bit 15 of the texel is set.
    pub blend: Option<Blend>,
    pub dither: bool,
    pub mask: Mask,
}

/// The part of video memory that can be drawn to, all four edges included. A
/// pixel's place is taken modulo 2048 both ways and then compared with this
/// (nugget `cull-disambiguation`). An edge before its opposite leaves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    /// The upper left corner of the page in video memory.
    pub page: [u32; 2],
    pub depth: Depth,
    /// Where the colour table starts.
    pub table: [u32; 2],
    /// The window: the bits of a coordinate to clear, and those to set then.
    pub clear: [u8; 2],
    pub set: [u8; 2],
    /// Texels are taken as they are, not multiplied with the colour.
    pub raw: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// 16 colours from a table.
    Four,
    /// 256 colours from a table.
    Eight,
    /// The colours themselves.
    Fifteen,
}

/// How a semi-transparent pixel is made of the old one and the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Average,
    Add,
    Subtract,
    AddQuarter,
}

/// What bit 15 of the pixels is used for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mask {
    /// Every pixel written gets it.
    pub set: bool,
    /// Pixels that have it are not written to.
    pub keep: bool,
}

/// The coordinates of a pixel repeat after this many.
pub(super) const REPEAT: i32 = 2048;

/// The parts of `first..end` that are inside `low..=high` once they are taken
/// modulo [`REPEAT`], and what to take away from each to get there.
pub(super) fn parts(
    first: i32,
    end: i32,
    low: i32,
    high: i32,
) -> impl Iterator<Item = (i32, i32, i32)> {
    [-REPEAT, 0, REPEAT].into_iter().filter_map(move |turn| {
        let (first, end) = (first.max(low + turn), end.min(high + 1 + turn));
        (first < end).then_some((first, end, turn))
    })
}
