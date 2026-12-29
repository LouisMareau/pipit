//! Runs two free programs that draw a turning model and never end: the spinning
//! cube of ps1-bare-metal and the animated triangle of ps1-tests. They have no
//! result of their own, so what counts is that nothing stops them and that they
//! draw something that moves. The cube also shows that a console does the same with
//! its drawing left out, on which the speed measurement rests. They are not part of
//! the repository.

#[path = "../../../tests/expectations/ps1.rs"]
#[allow(dead_code)] // nothing here is recorded
mod expectations;

use pipit_ps1::speed::{Drawing, Switched};
use pipit_ps1::{Interpreter, Ps1};
use std::collections::HashSet;

const FRAMES: usize = 120;
/// Both have drawn their first picture by then.
const STARTED: usize = 10;

fn turns(path: &str, script: &str) {
    let Some(file) = expectations::test_file(path, script) else {
        return;
    };
    let mut console = Ps1::new(&std::fs::read(file).unwrap()).unwrap();
    let mut pictures = HashSet::new();
    for frame in 0..FRAMES {
        assert_eq!(console.run_frame(), None, "{path} stopped in frame {frame}");
        if frame < STARTED {
            continue;
        }
        let pixels = &console.picture().pixels;
        let background = pixels[0];
        let drawn = pixels.iter().filter(|&&pixel| pixel != background).count();
        // Own choice, no measurement is recorded: a fiftieth is more than a few stray
        // pixels.
        assert!(drawn > pixels.len() / 50, "{path}: {drawn} pixels drawn in frame {frame}");
        pictures.insert(pixels.clone());
    }
    // Slow turns can leave a picture or two as they were.
    let expected = (FRAMES - STARTED) * 9 / 10;
    assert!(pictures.len() >= expected, "{path}: only {} different pictures", pictures.len());
}

#[test]
fn spinning_cube() {
    turns("demo/spinning-cube.ps-exe", "build-ps1-demo.sh");
}

#[test]
fn animated_triangle() {
    turns("ps1-tests/animated-triangle/animated-triangle.ps-exe", "fetch-ps1-tests.sh");
}

#[test]
fn leaving_the_drawing_out_changes_nothing_else() {
    let Some(file) = expectations::test_file("demo/spinning-cube.ps-exe", "build-ps1-demo.sh")
    else {
        return;
    };
    let program = std::fs::read(file).unwrap();
    let [drawn, left_out] = [Drawing::On, Drawing::Off].map(|drawing| {
        let renderer = Switched { drawing, ..Switched::default() };
        let mut console = Ps1::with_parts(&program, Interpreter, renderer).unwrap();
        (0..FRAMES).for_each(|_| assert_eq!(console.run_frame(), None));
        console
    });
    assert!(drawn.picture() != left_out.picture());
    let [a, b] = [&drawn.machine, &left_out.machine];
    assert_eq!((a.cpu.clock, a.cpu.instructions), (b.cpu.clock, b.cpu.instructions));
    assert_eq!((a.cpu.gpr, a.cpu.gte.commands), (b.cpu.gpr, b.cpu.gte.commands));
    assert!(a.bus.ram == b.bus.ram);
}
