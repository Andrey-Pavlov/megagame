//! Ten seconds of fire: what came loose, and what the time went into.
use std::time::Instant;
use street::{Command, World};

fn main() {
    let f = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(&f("materials"), &f("ammo"), &f("weapons"), &f("holds"), &f("street_car"), &f("street_house")).unwrap();
    w.command(Command::Trigger(true));
    for frame in 0..std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(600u64) {
        let t = frame as f64 / 600.0;
        w.command(Command::Look { yaw: 0.2 - 0.4 * t, pitch: -0.07 });
        let before = w.spent;
        let start = Instant::now();
        while w.time < (frame + 1) * 16_667 {
            w.step();
        }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        if ms > 8.0 {
            let d: Vec<String> = (0..4).map(|i| format!("{:.1}", (w.spent[i] - before[i]) * 1e3)).collect();
            let new: Vec<(usize, &str)> = w.loose.bodies.iter().rev().take(6).map(|b| (b.parts.len(), &w.scene.solids[*b.parts.first().unwrap_or(&0) as usize].name[..])).collect();
            println!("{new:?}");
            println!("slow {frame}: {ms:.1} ms: bullets, damage, falling, rest {d:?}");
        }
        if frame % 40 == 0 {
            let alive = w.loose.bodies.iter().filter(|b| b.alive).count();
            println!("{frame}: {ms:.1} ms, {} hits, {alive} loose, {} moving, {} solids; {:?}", w.hits.len(), w.loose.moving(), w.scene.solids.len(), w.spent);
        }
    }
    w.command(Command::Trigger(false));
    while w.time < 14_000_000 && std::env::args().count() < 2 { w.step(); }
    for b in w.loose.bodies.iter().filter(|b| b.alive && !b.asleep).take(25) {
        println!("awake {:.4} kg {} at {:.3} {:.3} {:.3} speed {:.3} spin {:.2} reach {:.3}", b.mass, w.scene.solids[b.parts[0] as usize].name, b.at.x, b.at.y, b.at.z, b.speed.length(), b.spin.length(), b.reach);
    }
    println!("{} still moving", w.loose.moving());
    let mut big: Vec<(f64, String)> = w.loose.bodies.iter().filter(|b| b.alive)
        .map(|b| (b.mass, format!("{} ({} parts) at {:.2} {:.2} {:.2}", w.scene.solids[b.parts[0] as usize].name, b.parts.len(), b.at.x, b.at.y, b.at.z))).collect();
    big.sort_by(|a, b| b.0.total_cmp(&a.0));
    for b in big.iter().take(25) { println!("{:.2} kg {}", b.0, b.1); }
}
