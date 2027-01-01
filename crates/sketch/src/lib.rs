//! A second, very plain screen for the simulation, without Godot. It starts the
//! same invisible program, reads the same messages and draws one picture with the
//! processor alone. It proves that the renderer can be replaced, and it is an
//! example for whoever writes the next one. See docs/new-renderer.md.

pub mod canvas;
pub mod link;
pub mod scenes;

use canvas::Canvas;
use std::path::Path;

/// Every scene the simulation program has.
pub const SCENES: [&str; 6] = ["gel", "crash", "street", "battle", "slice", "ships"];

/// Plays a scene for a moment and draws how it then looks.
pub fn sketch(program: &Path, content: &Path, scene: &str, wide: usize, high: usize) -> Result<Canvas, String> {
    let mut screen = scenes::screen(scene).ok_or_else(|| format!("there is no scene called {scene}"))?;
    let mut link = link::Link::start(program, content, scene)?;
    for line in screen.begin() {
        link.send(line)?;
    }
    loop {
        // "beat" asks for one fresh state at once, without waiting for the clock.
        if let Some(step) = screen.step() {
            link.send(&step)?;
            link.send("beat 0.05")?;
        }
        loop {
            let line = link.line()?;
            let words: Vec<&str> = line.split(' ').collect();
            if words[0] == "problem" {
                return Err(words[1..].join(" ").replace('_', " "));
            }
            screen.take(&words);
            if words[0] == screen.last_word() {
                break;
            }
        }
        if screen.done() {
            break;
        }
    }
    let mut canvas = Canvas::new(wide, high, screen.camera());
    screen.draw(&mut canvas);
    Ok(canvas)
}
