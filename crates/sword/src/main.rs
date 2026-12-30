//! The sliced car in a text window, and its speed test.
//!   slice [speed_kmh] [angle_degrees] [offset_m] [lean_degrees] [blade_height_m, 0 = upright] [sharpness 0-100]
//!   slice speed

use std::time::Instant;
use sword::{Content, Start, World, STEP};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).map_err(|e| format!("{n}: {e}"));
    let began = Instant::now();
    let mut w = World::new(Content::load(&file("materials")?, &file("slicing_car")?, &file("slicing")?)?);
    let number = |i: usize, d: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let start = Start {
        speed: number(0, 100.0) / 3.6, angle: number(1, 0.0).to_radians(), offset: number(2, 0.0), lean: number(3, 0.0).to_radians(),
        upright: number(4, 0.0) <= 0.0, height: number(4, 0.0), sharp: number(5, 85.0) / 100.0,
    };
    println!("ready in {:.0} ms: {:.0} kg, {} boxes, {} joints, {} bars, {} solid shapes", began.elapsed().as_secs_f64() * 1e3,
        w.car.mass(), w.car.cells.len(), w.car.frame.joints.len(), w.car.frame.bars.len(), w.car.cells.iter().map(|c| c.scraps.len()).sum::<usize>());
    w.begin(start);
    let mut times = vec![];
    while w.awake() && w.time() < 9.0 {
        let t = Instant::now();
        w.step();
        times.push(t.elapsed().as_secs_f64() * 1e3);
        let long = w.car.frame.bars.iter().map(|b| (w.car.frame.joints[b.a as usize].at - w.car.frame.joints[b.b as usize].at).length() / b.made).fold(0.0, f64::max);
        if long > 2.5 && args.get(6).is_some() {
            let i = w.car.frame.bars.iter().position(|b| (w.car.frame.joints[b.a as usize].at - w.car.frame.joints[b.b as usize].at).length() / b.made == long).unwrap() as u32;
            for (n, c) in w.car.cells.iter().enumerate().filter(|(_, c)| c.alive && c.bars.contains(&i)) {
                println!("{:.4} {long:.1} box {n} {:?} {:.2} kg, {} scraps sides {} loose {} body {} joints {:?}", w.time(), c.spot, c.mass, c.scraps.len(), c.sides.len(), c.loose, w.car.body[n], c.joints.map(|j| (w.car.frame.joints[j as usize].mass * 1000.0) as i32));
            }
        }
        if args.get(6).is_some() && w.steps % 48 == 0 && w.time() < 1.2 {
            println!("  {:.1} s  {:?}", w.time(), w.pieces().iter().take(4).map(|p| format!("{:.0} kg ({:.1} {:.2} {:.1}) {:.1} m/s", p.0, p.1.x, p.1.y, p.1.z, p.2.length())).collect::<Vec<_>>());
        }
    }
    for e in &w.events {
        println!("{:6.3} s  {:?}, {:.0} km/h, {} pieces", e.time, e.kind, e.speed * 3.6, e.pieces);
    }
    for (weight, names) in w.made_of() {
        println!("piece of {weight:6.1} kg: {} parts, {}", names.len(), names.iter().take(6).cloned().collect::<Vec<_>>().join(", "));
    }
    println!("cutting took {:.0} kJ, {:.0}% bent, {:.1} kg of chips, {:.1} kg of glass", w.work.energy / 1e3, w.car.bent() * 100.0, w.car.chips, w.glass_lost);
    println!("{:.1} litres left in the tanks, {:.1} litres on the road in {} puddles", w.liquid_left() * 1e3, w.spill.volume() * 1e3, w.spill.puddles.len());
    let total: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    println!("speed: {:.1} s took {:.2} s of one core. One step: usually {:.2} ms, worst {:.1} ms, allowed {:.2} ms",
        w.time(), total / 1e3, times[times.len() / 2], times[times.len() - 1], STEP * 1e3);
    Ok(())
}
