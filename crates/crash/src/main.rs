//! The crash in a text window, and its speed test.
//!   crash [speed_kmh] [skid_degrees] [spin] [resistance]
//!   crash speed

use crash::{Content, EventKind, Start, World};
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).map_err(|e| format!("{n}: {e}"));
    let content = Content::load(&file("solids")?, &file("structures")?, &file("vehicles")?)?;
    let began = Instant::now();
    let mut w = World::new(&content);
    let loading = began.elapsed().as_secs_f64() * 1000.0;
    if args.first().map(String::as_str) == Some("speed") {
        println!("{} solids in house and curb, {} joints between them, {} bars in the car", w.solid.pieces.len(), w.solid.bonds.len(), w.car.frame.bars.len());
        println!("getting the house ready: {loading:.0} ms");
        w.begin(Start::default());
        let mut times = vec![];
        while w.awake() {
            let t = Instant::now();
            w.step();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let total: f64 = times.iter().sum();
        println!("{:.1} s of crash takes {:.2} s of one processor core", w.time(), total / 1000.0);
        times.sort_by(f64::total_cmp);
        println!("one step: usually {:.1} ms, worst {:.1} ms. Real time allows {:.1} ms", times[times.len() / 2], times[times.len() - 1], crash::STEP * 1000.0);
        return Ok(());
    }
    let d = Start::default();
    let number = |i: usize, default: f64| args.get(i).map_or(Ok(default), |t| t.parse::<f64>().map_err(|_| format!("'{t}' is not a number")));
    w.begin(Start {
        speed: number(0, d.speed * 3.6)? / 3.6,
        skid: number(1, d.skid.to_degrees())?.to_radians(),
        spin: number(2, d.spin)?,
        resistance: number(3, d.resistance)?,
    });
    let mut shown = 0;
    while w.awake() {
        w.step();
        for e in &w.events[shown..] {
            let what = match e.kind {
                EventKind::CurbHit => "hits the curb",
                EventKind::TookOff => "leaves the ground",
                EventKind::HouseTouched => "reaches the house",
                EventKind::WheelLost => "loses a wheel",
                EventKind::FloorFell => "a big piece of the house comes down",
                EventKind::CarStopped => "the car lies still",
                EventKind::AllStill => "everything is still",
            };
            println!("{:6.2} s  {:4.0} km/h  {what}", e.time, e.speed * 3.6);
        }
        shown = w.events.len();
        if std::env::var("TRACE").is_ok() && w.steps % 12 == 0 {
            let (at, v, s) = w.car.frame.motion();
            println!("   {:.2} at {:.1} {:.1} {:.1} v {:.1} {:.1} {:.1} spin {:.1} {:.1} {:.1} dmg {:.2} snapped {} bodies {} stand {:.2} over {} contacts {} pieces {}", w.time(), at.x, at.y, at.z, v.x, v.y, v.z, s.x, s.y, s.z,
                w.car.damage(), w.car.frame.snapped, w.solid.bodies.iter().filter(|b| b.alive).count(), w.standing(), w.solid.overloaded, w.solid.contacts, w.solid.pieces.iter().filter(|p| p.alive).count());
        }
    }
    for (i, b) in w.solid.bodies.iter().enumerate().filter(|(_, b)| b.alive && !b.fixed && !b.asleep) {
        println!("still moving: {i} mass {:.0} speed {:.2} spin {:.2} height {:.2} parts {}", b.mass, b.speed.length(), b.spin.length(), b.at.y, b.pieces.len());
    }
    println!("\nturned over {:.1} times, {:.0}% of the car is bent, {} wheels lost", w.turns, w.car.damage() * 100.0, w.wheels_lost());
    println!("curb lost {:.1}%, car erased {:.1} t of house, {:.0}% of the house still stands", w.curb_lost() * 100.0, w.erased / 1000.0, w.standing() * 100.0);
    println!("fingerprint {:016x}", w.fingerprint());
    Ok(())
}
