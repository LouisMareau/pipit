use super::*;

/// The chip after `words` came to its data port, with all the time it needs.
fn after(words: &[u32]) -> Gpu {
    let mut gpu = Gpu::default();
    words.iter().for_each(|&word| _ = send(&mut gpu, word));
    gpu
}

/// Sends a word once the chip is not busy, and waits for the drawing.
fn send(gpu: &mut Gpu, word: u32) -> bool {
    let asked = gpu.write_data(&mut 0, word);
    gpu.advance(u64::MAX) || asked
}

/// Draws what `words` ask for, with all of video memory as the area.
fn picture(words: &[u32]) -> Vram {
    let mut vram = Vram::default();
    let gpu = after(&[&[0xE400_0000 | 511 << 10 | 1023], words].concat());
    gpu.commands.iter().for_each(|command| Software.draw(&mut vram, command));
    vram
}

fn at(x: u32, y: u32) -> u32 {
    y << 16 | x
}

#[test]
fn the_status_after_a_reset() {
    assert_eq!(Gpu::default().status(&Video::default()), 0x1480_2000);
}

#[test]
fn every_command_takes_its_words() {
    for (command, words) in [
        (0x00, 0),
        (0x01, 0),
        (0x02, 2),
        (0x20, 3),
        (0x24, 6),
        (0x28, 4),
        (0x2C, 8),
        (0x30, 5),
        (0x34, 8),
        (0x38, 7),
        (0x3C, 11),
        (0x40, 2),
        (0x50, 3),
        (0x60, 2),
        (0x64, 3),
        (0x68, 1),
        (0x74, 2),
        (0x7C, 2),
        (0x80, 3),
    ] {
        let mut gpu = Gpu::default();
        send(&mut gpu, command << 24);
        for left in (0..words).rev() {
            assert_eq!(gpu.needs, left + 1, "command {command:02X}h");
            send(&mut gpu, 0);
        }
        // Now a setting is one again.
        send(&mut gpu, 0xE100_0555);
        assert_eq!(gpu.settings[0], 0x555, "command {command:02X}h");
    }
}

#[test]
fn lines_of_many_points_become_single_ones() {
    let ends = |gpu: &Gpu| -> Vec<_> {
        let line = |command: &Command| match command {
            Command::Line { ends, .. } => ends.map(|end| (end.x, end.y, end.color[0])),
            other => panic!("{other:?}"),
        };
        gpu.commands.iter().map(line).collect()
    };
    let mut gpu = after(&[0x4800_0007, at(1, 2), at(3, 4), at(5, 6), 0x5555_5555, 0xE100_0002]);
    assert_eq!(ends(&gpu), [[(1, 2, 7), (3, 4, 7)], [(3, 4, 7), (5, 6, 7)]]);
    assert_eq!(gpu.settings[0], 2);
    gpu = after(&[0x5800_0007, at(1, 2), 8, at(3, 4), 9, at(5, 6), 0x5000_5000, 0xE100_0002]);
    assert_eq!(ends(&gpu), [[(1, 2, 7), (3, 4, 8)], [(3, 4, 8), (5, 6, 9)]]);
    assert_eq!(gpu.settings[0], 2);
}

#[test]
fn a_shape_brings_all_it_needs() {
    let gpu = after(&[
        0xE100_0600, // dithering
        0xE200_0000 | 3 | 1 << 5 | 0x1F << 10 | 1 << 15,
        0xE300_0000 | 20 << 10 | 10,
        0xE400_0000 | 200 << 10 | 100,
        0xE500_0000 | (-3i32 as u32 & 0x7FF) << 11 | 5,
        0xE600_0003,
        // A shaded and textured quadrangle that is semi-transparent.
        0x3E03_0201,
        at(1, 2),
        0x7FC1_0000 | 0x0605, // colour table at 16, 511
        0,
        at(30, 2),
        0x00BB_0000, // page at 704, 256, 8 bits, B + F
        0,
        at(1, 40),
        0,
        0,
        at(30, 40),
        0,
    ]);
    let [Command::Triangle { corners, shaded: true, paint }, Command::Triangle { corners: rest, .. }] =
        &gpu.commands[..]
    else {
        panic!("{:?}", gpu.commands);
    };
    assert_eq!(corners[0], Corner { x: 6, y: -1, color: [1, 2, 3], texel: [5, 6] });
    assert_eq!(corners[1..], rest[..2]);
    assert_eq!((rest[2].x, rest[2].y), (35, 37));
    let texture = Texture {
        page: [704, 256],
        depth: Depth::Eight,
        table: [16, 511],
        clear: [24, 8],
        set: [24, 8],
        raw: false,
    };
    let expected = Paint {
        area: Area { left: 10, top: 20, right: 100, bottom: 200 },
        texture: Some(texture),
        blend: Some(Blend::Add),
        dither: true,
        mask: Mask { set: true, keep: true },
    };
    assert_eq!(*paint, expected);
    // The page stays, for rectangles, without touching the dithering.
    assert_eq!(gpu.settings[0], 0x6BB);
}

#[test]
fn shapes_that_are_too_large_are_left_out() {
    let count = |words: &[u32]| after(words).commands.len();
    assert_eq!(count(&[0x2000_0000, 0, at(1023, 0), at(0, 511)]), 1);
    assert_eq!(count(&[0x2000_0000, 0, at(1024, 0), at(0, 511)]), 0);
    assert_eq!(count(&[0x2000_0000, 0, at(1023, 0), at(0, 512)]), 0);
    assert_eq!(count(&[0x4000_0000, 0, at(1024, 0)]), 0);
    // Only one half of it.
    assert_eq!(count(&[0x2800_0000, 0, at(10, 0), at(0, 10), at(0, 512)]), 1);
    assert_eq!(count(&[0x6000_0000, 0, at(1024, 1)]), 0, "a width of 0");
}

#[test]
fn pictures_go_in_and_out() {
    let video = Video::default();
    // 3 x 3 pixels are 5 words. They go round the edges.
    let words =
        [0xA000_0000, at(1023, 511), at(3, 3), 0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007];
    let mut gpu = after(&words);
    assert_eq!((gpu.upload.done, gpu.status(&video) & IDLE), (8, 0));
    assert_eq!(gpu.commands.len(), 2, "whole rows");
    send(&mut gpu, 0xFFFF_0009);
    assert_eq!(gpu.status(&video) & IDLE, IDLE);
    let mut vram = Vram::default();
    gpu.commands.drain(..).for_each(|command| Software.draw(&mut vram, &command));
    assert_eq!([(1023, 511), (0, 511), (1, 0), (1, 1)].map(|(x, y)| vram.get(x, y)), [1, 2, 6, 9]);

    [0xC000_0000, at(1023, 511), at(3, 3)].iter().for_each(|&word| _ = send(&mut gpu, word));
    assert!(std::mem::take(&mut gpu.reads));
    assert_eq!(gpu.status(&video) & (CAN_BE_READ | TAKES_BLOCK), CAN_BE_READ);
    let read = [(); 5].map(|()| gpu.read_data(&vram));
    assert_eq!(read, [0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007, 0x0000_0009]);
    assert_eq!(gpu.status(&video) & (CAN_BE_READ | TAKES_BLOCK), TAKES_BLOCK);
}

#[test]
fn a_size_of_0_is_the_largest() {
    assert_eq!(after(&[0xC000_0000, 0, 0]).download.pixels, 1024 * 512);
    let mut gpu = after(&[0xA000_0000, 0, 0, 0x0002_0001]);
    assert_eq!(gpu.upload.pixels, 1024 * 512);
    // Given up, what has come is there.
    gpu.control(1, 0);
    let mask = Mask::default();
    assert_eq!(gpu.commands, [Command::Write { x: 0, y: 0, pixels: vec![1, 2], mask }]);
    assert!(!gpu.upload.running());
}

#[test]
fn settings_can_be_read_back() {
    let mut gpu = after(&[0xE3FF_1234]);
    gpu.control(0x10, 3);
    assert_eq!(gpu.read_data(&Vram::default()), 0xF_1234);
    gpu.control(0x10, 7);
    assert_eq!(gpu.read_data(&Vram::default()), 2);
    assert!(send(&mut gpu, 0x1F00_0000));
    assert!(!send(&mut gpu, 0x1F00_0000), "it has asked already");
}

#[test]
fn a_fill_goes_in_steps_and_minds_no_setting() {
    let settings = [0xE300_0000 | 500, 0xE400_0000, 0xE600_0003];
    let fill = [0x0208_10F8, at(0x3F7, 511), at(17, 2)];
    let vram = picture(&[&settings[..], &fill].concat());
    let color = 0x1F | 2 << 5 | 1 << 10;
    for (x, y, expected) in [
        (0x3EF, 511, 0),
        (0x3F0, 511, color),
        (15, 511, color),
        (16, 511, 0),
        (0, 0, color),
        (0, 1, 0),
    ] {
        assert_eq!(vram.get(x, y), expected, "{x}, {y}");
    }
}

#[test]
fn copies_and_uploads_keep_masked_pixels() {
    let vram = picture(&[
        0xA000_0000,
        0,
        at(2, 1),
        0x0002_8001, // a masked pixel and another
        0xE600_0001,
        0x8000_0000,
        at(1, 0),
        at(10, 0),
        at(1, 1), // copied with the mask set
        0xE600_0002,
        0xA000_0000,
        0,
        at(2, 1),
        0x0004_0003,
    ]);
    assert_eq!([0, 1, 10].map(|x| vram.get(x, 0)), [0x8001, 4, 0x8002]);
}

#[test]
fn a_triangle_has_its_left_and_top_edges_only() {
    // The right edge is at 4, 3, 2 and 1.
    let vram = picture(&[0x2000_00F8, at(1, 1), at(5, 1), at(1, 5)]);
    let row = |y| (0..7).filter(|&x| vram.get(x, y) == 0x1F).collect::<Vec<_>>();
    assert_eq!(
        [0, 1, 2, 4, 5].map(row),
        [vec![], vec![1, 2, 3, 4], vec![1, 2, 3], vec![1], vec![]]
    );
    // The other half of the square has the rest, whatever the order.
    let vram = picture(&[0x2000_00F8, at(5, 1), at(1, 5), at(5, 5)]);
    let row = |y| (0..7).filter(|&x| vram.get(x, y) == 0x1F).collect::<Vec<_>>();
    assert_eq!([1, 2, 4].map(row), [vec![], vec![4], vec![2, 3, 4]]);
}

#[test]
fn rectangles_repeat_and_turn_their_texture() {
    // Texels 1 to 256 of 15 bits, in the page at 512, 0.
    let mut words = vec![0xA000_0000, at(512, 0), at(256, 1)];
    words.extend((0..128).map(|i| (2 * i + 2) << 16 | (2 * i + 1)));
    let page = 0xE100_0000 | 8 | 2 << 7;
    words.extend([page, 0x6500_0000, at(0, 10), 254, at(4, 1)]);
    // Turned round, a pair of texels starts at its right one.
    words.extend([page | 1 << 12, 0x6500_0000, at(0, 20), 1, at(4, 1)]);
    words.extend([page | 1 << 12, 0x6500_0000, at(0, 30), 0, at(4, 1)]);
    let vram = picture(&words);
    assert_eq!([0, 1, 2, 3].map(|x| vram.get(x, 10)), [255, 256, 1, 2]);
    assert_eq!([0, 1, 2, 3].map(|x| vram.get(x, 20)), [2, 1, 256, 255]);
    assert_eq!([0, 1, 2, 3].map(|x| vram.get(x, 30)), [2, 1, 256, 255]);
}

#[test]
fn a_copy_onto_itself_reads_a_row_before_it_writes_it() {
    let copy = |from, to, size| {
        let pixels = [0xA000_0000, 0, at(4, 2), 0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007];
        let vram = picture(&[&pixels[..], &[0x8000_0000, from, to, size]].concat());
        [0, 1, 2].map(|y| [0, 1, 2, 3, 4].map(|x| vram.get(x, y)))
    };
    let right = copy(at(0, 0), at(1, 0), at(4, 1));
    assert_eq!(right[0], [1, 1, 2, 3, 4]);
    // The second row is read after the first was written over it.
    let down = copy(at(0, 0), at(0, 1), at(4, 2));
    assert_eq!(down, [[1, 2, 3, 4, 0]; 3]);
}

#[test]
fn the_colour_along_a_line_is_the_nearest() {
    // From 0 to 255 in 10 steps: 25.5, 51, 76.5, ...
    let vram = picture(&[0x5000_0000, 0, 0x0000_00FF, at(10, 0)]);
    let nearest = [0, 26, 51, 77, 102, 128, 153, 179, 204, 230, 255].map(|c| c >> 3);
    let mut x = 0;
    assert_eq!(nearest.map(|_| (vram.get(x, 0), x += 1).0), nearest);
}

/// A rectangle of 512 x 256 pixels, which takes far longer than sending it.
const LARGE: [u32; 3] = [0x6000_00FF, 0, 256 << 16 | 512];
const WHOLE_AREA: u32 = 0xE400_0000 | 511 << 10 | 1023;
const FLAGS: u32 = WANTS_TRANSFER | IDLE | CAN_BE_READ | TAKES_BLOCK;

/// Sends words one after the other from cycle 0, a cycle each. Returns the chip
/// and when the last was taken.
fn sent(words: &[u32]) -> (Gpu, u64) {
    let (mut gpu, mut clock) = (Gpu::default(), 0);
    for &word in words {
        clock += 1;
        gpu.write_data(&mut clock, word);
    }
    (gpu, clock)
}

#[test]
fn the_flags_before_during_and_after_a_drawing() {
    let video = Video::default();
    let flags = |gpu: &Gpu| gpu.status(&video) & FLAGS;
    let (mut gpu, _) = sent(&[WHOLE_AREA]);
    gpu.control(4, 2);
    assert_eq!(flags(&gpu), WANTS_TRANSFER | IDLE | TAKES_BLOCK);
    // A rectangle on its way is no reason to stop a transfer.
    gpu.write_data(&mut 10, LARGE[0]);
    gpu.write_data(&mut 11, LARGE[1]);
    assert_eq!(flags(&gpu), WANTS_TRANSFER | TAKES_BLOCK);
    gpu.write_data(&mut 12, LARGE[2]);
    assert_eq!(flags(&gpu), 0, "it draws");
    let done = gpu.done_at.unwrap();
    assert!(done > 12 + 512 * 256 / 8, "{done}");
    gpu.advance(done - 1);
    assert_eq!(flags(&gpu), 0);
    gpu.advance(done);
    assert_eq!(flags(&gpu), WANTS_TRANSFER | IDLE | TAKES_BLOCK);

    // A polygon or line is, from its first word on.
    for command in [0x2000_0000, 0x4000_0000] {
        let (gpu, _) = sent(&[command]);
        assert_eq!(flags(&gpu), 0, "{command:08X}");
    }
    // A picture is taken in blocks, and read once what came before is drawn.
    let (gpu, _) = sent(&[0xA000_0000, 0, at(16, 16)]);
    assert_eq!(flags(&gpu), TAKES_BLOCK);
    let (mut gpu, _) = sent(&[&[WHOLE_AREA], &LARGE[..], &[0xC000_0000, 0, at(2, 1)]].concat());
    gpu.control(4, 3);
    assert_eq!(flags(&gpu), 0);
    gpu.advance(u64::MAX);
    assert_eq!(flags(&gpu), WANTS_TRANSFER | CAN_BE_READ);
}

#[test]
fn a_full_queue_makes_the_sender_wait_and_loses_nothing() {
    let video = Video::default();
    let dots: Vec<u32> = (0..12).flat_map(|x| [0x6800_00FF, at(x, 300)]).collect();
    let start = [&[WHOLE_AREA], &LARGE[..]].concat();
    let (mut gpu, clock) = sent(&[&start[..], &dots[..16]].concat());
    gpu.control(4, 1);
    assert_eq!((clock, gpu.queue.len()), (20, QUEUE), "nobody had to wait");
    assert_eq!(gpu.status(&video) & WANTS_TRANSFER, 0, "full");

    let done = gpu.done_at.unwrap();
    let mut now = clock;
    gpu.write_data(&mut now, dots[16]);
    assert_eq!(now, done, "there is room when the large one is drawn");
    assert_ne!(gpu.status(&video) & WANTS_TRANSFER, 0);
    for &word in &dots[17..] {
        now += 1;
        gpu.write_data(&mut now, word);
    }
    gpu.advance(u64::MAX);
    assert_eq!((gpu.commands.len(), gpu.queue.len(), gpu.done_at), (13, 0, None));
}

#[test]
fn a_reset_drops_what_waits() {
    for command in [0, 1] {
        let (mut gpu, _) = sent(&[&[WHOLE_AREA], &LARGE[..], &[0x6800_00FF, 0]].concat());
        gpu.control(command, 0);
        assert_eq!((gpu.queue.len(), gpu.done_at, gpu.commands.len()), (0, None, 1));
    }
}
