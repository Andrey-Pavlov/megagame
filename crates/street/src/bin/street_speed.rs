//! Speed test of the street: ten seconds of holding the trigger down.

use std::time::Instant;
use street::{Command, World};

fn main() -> Result<(), String> {
    let file = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).map_err(|e| e.to_string());
    let start = Instant::now();
    let mut w = World::new(&file("materials")?, &file("ammo")?, &file("weapons")?, &file("holds")?,
        &file("street_car")?, &file("street_house")?)?;
    println!("built {} solids in {:.0} ms", w.scene.solids.len(), start.elapsed().as_secs_f64() * 1e3);
    let (start, mut worst) = (Instant::now(), 0.0f64);
    w.command(Command::Trigger(true));
    for frame in 0..600u64 {
        let f = Instant::now();
        // Sweep over car and wall.
        let t = frame as f64 / 600.0;
        w.command(Command::Look { yaw: 0.2 - 0.4 * t, pitch: -0.07 });
        while w.time < (frame + 1) * 16_667 {
            w.step();
        }
        let ms = f.elapsed().as_secs_f64() * 1e3;
        if std::env::var("FRAMES").is_ok() && ms > 4.0 {
            println!("frame {frame}: {ms:.1} ms, {} hits", w.hits.len());
            for h in w.hits.iter().rev().take(6) {
                println!("    {:?} {} {}", h.bullet, w.scene.solids[h.solid.0].name, w.scene.pieces(h.solid).len());
            }
        }
        worst = worst.max(ms);
    }
    let s = start.elapsed().as_secs_f64();
    println!("10 s of automatic fire: {} bullets, {} solids hit, {:.2} s of work ({:.0} times faster than real time)",
        w.bullets.len(), w.hits.len(), s, 10.0 / s);
    let count = |i| w.scene.pieces(street::scene::SolidId(i)).len();
    let most = (0..w.scene.solids.len()).map(|i| (count(i), &w.scene.solids[i].name)).max();
    let part: Vec<String> = ["bullets", "damage", "falling", "rest", "air"].iter().zip(w.spent).map(|(n, s)| format!("{n} {s:.2}")).collect();
    println!("seconds: {}", part.join(", "));
    println!("slowest frame {worst:.1} ms of 16.7 ms; most pieces in one solid: {most:?}");
    Ok(())
}
