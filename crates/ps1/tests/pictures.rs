//! Runs the drawing programs of ps1-tests and compares all of video memory with
//! the picture each comes with. The programs are not part of the repository:
//! `scripts/fetch-ps1-tests.sh` downloads them. What came out, and where it is
//! wrong, is left in `build/ps1/pictures/`.

#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_common::expectations::Score;
use pipit_ps1::gpu::{HEIGHT, WIDTH};
use pipit_ps1::{Ps1, Stop};
use std::path::Path;

/// They draw once or again and again, and never end.
const FRAMES: u32 = 120;
const MAX_INSTRUCTIONS: u64 = 300_000_000;

/// The colours of a picture of video memory, as a pixel there has them. A PNG
/// has no place for the mask bit.
fn read_png(path: &Path) -> Vec<u16> {
    let mut decoder = png::Decoder::new(std::fs::File::open(path).unwrap());
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width as usize, info.height as usize), (WIDTH, HEIGHT));
    let samples = info.color_type.samples();
    assert!(samples >= 3, "{:?}", info.color_type);
    pixels
        .chunks(samples)
        .map(|p| [2, 1, 0].iter().fold(0, |all, &i| all << 5 | u16::from(p[i] >> 3)))
        .collect()
}

fn write_png(path: &Path, pixels: &[u16]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, WIDTH as u32, HEIGHT as u32);
    encoder.set_color(png::ColorType::Rgb);
    let bytes: Vec<u8> =
        pixels.iter().flat_map(|p| [0, 5, 10].map(|shift| (p >> shift << 3) as u8)).collect();
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

fn colors(console: &mut Ps1) -> Vec<u16> {
    let bytes = console.vram().bytes().as_chunks::<2>().0;
    bytes.iter().map(|&pixel| u16::from_le_bytes(pixel) & 0x7FFF).collect()
}

/// Every picture goes into one suite, so they are compared together.
#[test]
fn pictures_of_video_memory() {
    const NAMES: [&str; 11] = [
        "clipping",
        "clut-cache",
        "lines",
        "quad",
        "rectangles",
        "texture-flip",
        "texture-overflow",
        "transparency",
        "triangle",
        "uv-interpolation",
        "vram-to-vram-overlap",
    ];
    let Some(folder) = expectations::test_file("ps1-tests", "fetch-ps1-tests.sh") else {
        return;
    };
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/ps1/pictures");
    std::fs::create_dir_all(&out).unwrap();
    let measure = |name: &str| {
        let folder = folder.join(name);
        let program = std::fs::read(folder.join(format!("{name}.ps-exe"))).unwrap();
        let expected = read_png(&folder.join("vram.png"));
        let mut console = Ps1::new(&program).unwrap();
        let stop = console.run_frames(FRAMES, MAX_INSTRUCTIONS);
        println!("{name}: {stop:?}, {}", String::from_utf8_lossy(&console.take_text()));
        let drawn = colors(&mut console);
        // White where a pixel is wrong.
        let wrong: Vec<u16> =
            drawn.iter().zip(&expected).map(|(a, b)| if a == b { 0 } else { 0x7FFF }).collect();
        write_png(&out.join(format!("{name}.png")), &drawn);
        write_png(&out.join(format!("{name}-wrong.png")), &wrong);
        let differ = wrong.iter().filter(|&&pixel| pixel != 0).count() as u32;
        println!("{name}: {differ} pixels differ");
        // Neither ended, nor stopped by something missing.
        let finishes = if stop == Stop::Limit { Score::Pass } else { Score::Fail };
        [(format!("{name}-runs"), finishes), (name.to_string(), Score::Differ(differ))]
    };
    let measured: Vec<_> = std::thread::scope(|scope| {
        let runs = NAMES.map(|name| {
            scope.spawn({
                let measure = &measure;
                move || measure(name)
            })
        });
        runs.into_iter().flat_map(|run| run.join().unwrap()).collect()
    });
    expectations::compare("pictures", &measured);
}
