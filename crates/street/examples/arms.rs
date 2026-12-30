//! Tries the beam, the soft bullets and the grenades: what happened and what it cost.
use std::time::Instant;
use street::{Command, World};

fn main() {
    let f = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let make = || World::new(&f("materials"), &f("ammo"), &f("weapons"), &f("holds"), &f("street_car"), &f("street_house")).unwrap();
    let what = std::env::args().nth(1).unwrap_or("house".into());
    let mut w = make();
    let mut worst = (0.0, 0);
    let mut all = 0.0;
    let frames: u64 = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(600);
    if what == "house" || what == "car" {
        w.command(Command::Gun(2));
    }
    if what == "house" { w.command(Command::Teleport(30.0)); }
    for frame in 0..frames {
        match &what[..] {
            "house" => {
                // Across the whole house at one height, in four seconds.
                let t = frame as f64 / 240.0;
                w.command(Command::Look { yaw: 0.45 - 0.9 * t.min(1.0), pitch: 0.0 });
                w.command(Command::Trigger(frame > 2 && t < 1.0));
            }
            // A slanting cut: the top should slide off.
            "slant" => {
                let t = (frame as f64 / 240.0).min(1.0);
                if frame == 0 { w.command(Command::Gun(2)); w.command(Command::Teleport(30.0)); }
                w.command(Command::Look { yaw: 0.2 - 0.4 * t, pitch: -0.13 + 0.40 * t });
                w.command(Command::Trigger(frame > 2 && t < 1.0));
            }
            "car" => {
                let t = frame as f64 / 120.0;
                w.command(Command::Look { yaw: 0.0, pitch: 0.05 - 0.25 * t.min(1.0) });
                w.command(Command::Trigger(frame > 2 && t < 1.0));
            }
            _ => {
                if frame == 5 || frame == 180 { w.command(Command::Throw); }
                w.command(Command::Look { yaw: if frame < 100 { 0.0 } else { 0.25 }, pitch: 0.12 });
            }
        }
        let before = w.spent;
        let start = Instant::now();
        while w.time < (frame + 1) * 16_667 { w.step(); }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        all += ms;
        if ms > worst.0 { worst = (ms, frame); }
        if ms > 12.0 {
            let d: Vec<String> = (0..4).map(|i| format!("{:.1}", (w.spent[i] - before[i]) * 1e3)).collect();
            println!("slow {frame}: {ms:.1} ms: bullets, damage, falling, rest {d:?}");
        }
        for e in w.events.drain(..) { if !matches!(e.what, street::world::Happening::Chips | street::world::Happening::Struck | street::world::Happening::Ground | street::world::Happening::Burned | street::world::Happening::Broke | street::world::Happening::Landed) { println!("{frame}: {:?} at {:.2} {:.2} {:.2}", e.size, e.at.x, e.at.y, e.at.z); } }
        if frame % 40 == 0 {
            let alive = w.loose.bodies.iter().filter(|b| b.alive).count();
            let most = w.loose.bodies.iter().filter(|b| b.alive).max_by(|a, b| a.mass.total_cmp(&b.mass)).unwrap();
            println!("{frame}: {ms:.1} ms, {alive} loose, {} moving, {} solids, heaviest {:.0} kg of {} parts at y {:.2}", w.loose.moving(), w.scene.solids.len(), most.mass, most.parts.len(), most.at.y);
        }
    }
    println!("{what}: worst frame {worst:?}, average {:.2} ms", all / frames as f64);
}
