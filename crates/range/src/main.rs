//! Shooting range in a text window, and the speed test.
//!   range [thickness_cm] [wobble_degrees]
//!   range speed

use sim::{content::Content, Command, EventKind, World};
use std::time::Instant;

fn world() -> Result<World, String> {
    let file = |n: &str| {
        let path = format!("content/{n}.txt");
        std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
    };
    World::new(Content::load(&file("materials")?, &file("ammo")?, &file("weapons")?)?)
}

fn shoot(w: &mut World, cm: f64, degrees: f64) -> Result<(), String> {
    let material = w.content.material_id("ballistic gel")?;
    let weapon = w.content.weapon_id("ak-103")?;
    w.command(Command::NewBlock { material, thickness: cm / 100.0 });
    w.command(Command::Fire { weapon, wobble: degrees.to_radians() });
    w.run();
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut w = world()?;
    if args.first().map(String::as_str) == Some("speed") {
        let shots = 200;
        let start = Instant::now();
        let mut steps = 0;
        for i in 0..shots {
            shoot(&mut w, 50.0, 0.25 + i as f64 * 0.01)?;
            steps += w.steps;
        }
        let s = start.elapsed().as_secs_f64();
        println!("{shots} shots, {steps} steps: {:.2} ms per shot", s * 1000.0 / shots as f64);
        return Ok(());
    }
    let number = |i: usize, default: f64| match args.get(i) {
        Some(t) => t.parse::<f64>().map_err(|_| format!("'{t}' is not a number")),
        None => Ok(default),
    };
    shoot(&mut w, number(0, 50.0)?, number(1, 0.25)?)?;
    println!("AK-103 into {:.0} cm of ballistic gel\n", w.block.thickness * 100.0);
    for e in &w.events {
        let what = match e.kind {
            EventKind::Fired => "fired",
            EventKind::EnteredBlock => "enters the gel",
            EventKind::StartedTumbling => "starts to tumble",
            EventKind::TurnedSideways => "fully sideways",
            EventKind::LeftBlock => "leaves the gel",
            EventKind::StoppedInBlock => "stops in the gel",
            EventKind::BlockSettled => "gel is still",
            EventKind::Refused => "command refused",
        };
        print!("{:6.2} ms  {what:<17}", e.time * 1000.0);
        if e.speed > 0.0 || e.kind == EventKind::StoppedInBlock {
            print!("{:6.1} cm {:5.0} m/s {:6.0} J", e.depth * 100.0, e.speed, e.energy);
        }
        println!();
    }
    println!("\n depth  energy  widest cavity");
    for (i, group) in w.block.slices.chunks(5).enumerate() {
        let energy: f64 = group.iter().map(|s| s.energy).sum();
        let wide = group.iter().fold(0.0, |a: f64, s| a.max(s.widest)) * 200.0;
        let bar = "#".repeat((wide * 3.0) as usize);
        println!("{:4.1} cm {energy:5.0} J {wide:5.1} cm {bar}", (i + 1) as f64 * 2.5);
    }
    println!("\nfingerprint {:016x}", w.fingerprint());
    Ok(())
}
