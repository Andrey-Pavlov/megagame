//! The longest single steps while a lot happens: a long step is a pause that a
//! player sees, however quick the rest is.
use mechanics::space::{v3, V3};
use street::{Command, World};
use std::time::Instant;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let only = std::env::args().nth(1);
    for what in ["shooting", "bricks", "grenade car", "grenade house", "beam", "fire"] {
        if only.as_ref().is_some_and(|o| !what.contains(o.as_str())) { continue; }
        let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
        w.command(Command::Look { yaw: if what == "bricks" { -0.24 } else { 0.0 }, pitch: -0.05 });
        for _ in 0..500 { w.step(); }
        match what {
            "shooting" | "bricks" => w.command(Command::Trigger(true)),
            "grenade car" => w.explode(v3(0.0, 0.5, 2.0), V3::default()),
            "grenade house" => { let b = Instant::now(); w.explode(v3(-0.4, 0.5, -6.6), V3::default()); println!("explode itself {:.1} ms", b.elapsed().as_secs_f64() * 1e3); }
            "beam" => { w.command(Command::Gun(2)); w.command(Command::Trigger(true)); }
            _ => { let (l, h) = w.drapes[0].cloth.bounds(); let c = (l + h) * 0.5; w.scorch(v3(c.x, l.y + 0.1, c.z), 1.2e5); }
        }
        let long = if what == "fire" { 40.0 } else { 6.0 };
        let (mut all, mut frame, mut frames) = (vec![], 0.0, vec![]);
        let begin = w.time;
        let mut next = w.time + 16_667;
        while w.time < begin + (long * 1e6) as u64 {
            if what == "beam" { let k = (w.time - begin) as f64 * 1e-6 / long; w.command(Command::Look { yaw: 0.35 - 0.7 * k, pitch: 0.06 }); }
            let s = w.spent;
            let b = Instant::now();
            w.step();
            let ms = b.elapsed().as_secs_f64() * 1e3;
            frame += ms;
            if w.time >= next { frames.push(frame); frame = 0.0; next += 16_667; }
            if ms > 1.0 { let d: [f64; 5] = std::array::from_fn(|i| (w.spent[i] - s[i]) * 1e3); all.push((ms, (w.time - begin) as f64 * 1e-3, d)); }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        frames.sort_by(|a, b| b.total_cmp(a));
        let most = (0..w.scene.solids.len()).map(|i| (w.scene.pieces(street::scene::SolidId(i)).len(), &w.scene.solids[i].name)).max().unwrap();
        println!("most pieces {most:?}");
        println!("{what}: {} steps over 1 ms, {} over 3; pictures: average {:.1}, 1 in 100 {:.1}, worst {:.1} ms", all.len(), all.iter().filter(|a| a.0 > 3.0).count(),
            frames.iter().sum::<f64>() / frames.len() as f64, frames[frames.len() / 100], frames[0]);
        for (ms, at, d) in all.iter().take(5) { println!("   {ms:6.1} ms at {at:7.1} ms: bullets {:.1} damage {:.1} falling {:.1} rest {:.1} air {:.1}", d[0], d[1], d[2], d[3], d[4]); }
    }
}
