//! Sets something alight and tells how the fire goes on, and what it costs.
//! Try: fire curtain, fire petrol, fire sofa
use mechanics::space::v3;
use street::World;

fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
    match std::env::args().nth(1).as_deref() {
        Some("petrol") => {
            for k in 0..200 {
                w.flood.add(-1.5 + 0.01 * (k % 20) as f64, 0.9, 0, 4e-5);
                for _ in 0..60 { w.step(); }
            }
            w.light_petrol(v3(-1.4, 0.0, 0.9), 0.3);
        }
        Some("sofa") => w.scorch(v3(-3.2, 0.41, -6.8), 3e5),
        _ => w.scorch(v3(-2.2, 0.9, -3.78), 3e5),
    }
    let mut worst: f64 = 0.0;
    let mut all = 0.0;
    let begun = std::time::Instant::now();
    for s in 0..180 {
        for _ in 0..62 {
            let b = std::time::Instant::now();
            for _ in 0..16 { w.step(); }
            let ms = b.elapsed().as_secs_f64() * 1e3;
            worst = worst.max(ms);
            all += ms;
        }
        if s % 10 == 9 {
            let f = &w.fire.flames;
            let lit = f.patches.iter().filter(|p| p.lit).count();
            let mut names: Vec<_> = f.patches.iter().filter(|p| p.lit).map(|p| w.scene.solids[p.owner as usize].name.clone()).collect();
            names.sort();
            names.dedup();
            names.truncate(9);
            println!("{} s: {:.2} ms, worst {worst:.1}; {lit} of {} parts burn, {} squares of petrol, {:.0} kW, {} loose, moving {}, burnt {}: {}", s + 1, all / 620.0, f.patches.len(),
                w.fire.pools.len(), f.places.iter().map(|p| p.1).sum::<f64>() / 1e3, w.loose.bodies.iter().filter(|b| b.alive).count(), w.loose.moving(),
                f.patches.iter().filter(|p| p.left <= 0.0).count(), names.join(", "));
            (worst, all) = (0.0, 0.0);
        }
        if begun.elapsed().as_secs() > 50 { break }
    }
}
