//! What loose things cost with Rapier and without, on the same shots.
//! stack_cost [seconds]
use std::time::Instant;
use street::{Command, World};
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let seconds: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8.0);
    for rapier in [false, true] {
        let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
        w.command(Command::Rapier(rapier));
        w.command(Command::Trigger(true));
        let (begun, mut moving, mut frames, mut worst, mut late) = (Instant::now(), 0, 0, 0.0f64, 0);
        let mut line = vec![];
        while (w.time as f64) < seconds * 1e6 {
            let share = w.time as f64 / seconds / 1e6;
            w.command(Command::Look { yaw: 0.2 - 0.4 * share, pitch: -0.07 });
            let (f, end) = (Instant::now(), w.time + 16_000);
            while w.time < end {
                w.step();
            }
            let ms = f.elapsed().as_secs_f64() * 1e3;
            (moving, frames, worst, late) = (moving + w.loose.moving(), frames + 1, worst.max(ms), late + usize::from(ms > 16.0));
            if frames % 60 == 0 {
                line.push(w.loose.moving());
            }
        }
        println!("{}: {:.2} s of work, falling {:.2}, worst {worst:.1} ms, {late} late of {frames}; moving {} on average, each second {line:?}; {} bodies",
            if rapier { "rapier" } else { "ours  " }, begun.elapsed().as_secs_f64(), w.spent[2], moving / frames, w.loose.bodies.iter().filter(|b| b.alive).count());
    }
}
