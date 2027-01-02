//! How often something is where it cannot be: limbs and weapons in walls, and people or
//! weapons in other people. Shares of all looks at living people who are on their feet.
//! cargo run --release -p street --example clips 40
use mechanics::space::V3;
use street::World;
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
/// How near two lines come to each other.
fn apart(a: (V3, V3), b: (V3, V3)) -> f64 {
    let mut best = 9e9f64;
    for i in 0..=8 {
        let p = a.0 + (a.1 - a.0) * (i as f64 / 8.0);
        let d = b.1 - b.0;
        let t = ((p - b.0).dot(d) / d.dot(d).max(1e-9)).clamp(0.0, 1.0);
        best = best.min((p - b.0 - d * t).length());
    }
    best
}
fn main() {
    let seconds: f64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(40.0);
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    w.populate(&text("body"), &format!("{}\n{}", text("folk"), text("battle"))).unwrap();
    let n = w.folk.all.len();
    let parts = w.folk.plan.parts.clone();
    let mut walls = vec![0.0; parts.len()];
    let (mut looks, mut barrel, mut bodies, mut others, mut deep, mut legs) = (0.0, 0.0, 0.0, 0.0, 0.0f64, 0.0);
    let trace = std::env::var("TRACE").is_ok();
    while (w.time as f64) < seconds * 1e6 {
        w.step();
        if w.time % 100_000 != 0 {
            continue;
        }
        let line = |i: usize, k: usize| (w.on_body(i, k, parts[k].joint), w.on_body(i, k, parts[k].end));
        let blocked = |a: V3, b: V3| {
            let d = b - a;
            let l = d.length().max(1e-6);
            w.scene.look(a, d * (1.0 / l), l).map(|x| (l - x.0, x.1))
        };
        for i in 0..n {
            let f = &w.folk.all[i];
            if f.limp || !f.vitals.awake {
                continue;
            }
            looks += 1.0;
            for k in 0..parts.len() {
                let (a, b) = line(i, k);
                // Soles touch the ground, that is fine.
                let b = if k > 8 { a + (b - a) * 0.7 } else { b };
                if f.joined[k] {
                    if let Some((l, id)) = blocked(a, b) {
                        walls[k] += 1.0;
                        if trace { println!("{:.1} who {i} {} {l:.2} deep in {:?} speed {:.1} low {:.1} down {:.1} climbs {}", w.time as f64 * 1e-6, parts[k].name, w.scene.solids[id.0].name, f.body.speed.length(), f.low, f.down, f.going.climb.is_some()); }
                    }
                }
            }
            let gun = (f.shoulder, f.shoulder + f.barrel * (w.guns[f.gun].reach - f.tuck.0));
            if f.armed {
                if let Some((l, id)) = blocked(gun.0, gun.1) {
                    barrel += 1.0;
                    deep = deep.max(l);
                    if trace { println!("{:.1} who {i} barrel {l:.2} deep in {:?} speed {:.1} low {:.1} down {:.1} climbs {} tuck {:?}", w.time as f64 * 1e-6, w.scene.solids[id.0].name, f.body.speed.length(), f.low, f.down, f.going.climb.is_some(), f.tuck); }
                }
            }
            legs += f64::from(apart(line(i, 9), line(i, 10)) < 0.085);
            for o in (0..n).filter(|&o| o != i) {
                let g = &w.folk.all[o];
                if (g.body.feet - f.body.feet).length() > 2.5 { continue; }
                let chest = |i: usize| (line(i, 0).0, line(i, 1).1);
                if apart(chest(i), chest(o)) < 0.26 {
                    bodies += 1.0;
                    if trace { println!("{:.1} who {i} in {o}, who is limp {}", w.time as f64 * 1e-6, g.limp); }
                }
                others += f64::from(f.armed && apart(gun, chest(o)) < 0.12);
            }
        }
    }
    println!("{looks:.0} looks. Barrel in a wall {:.2} %, deepest {:.2} m; body in a body {:.2} %; barrel in somebody {:.2} %; shins through each other {:.2} %", barrel / looks * 100.0, deep, bodies / looks * 100.0, others / looks * 100.0, legs / looks * 100.0);
    for (k, x) in walls.iter().enumerate() {
        print!("{} {:.2} %  ", parts[k].name, x / looks * 100.0);
    }
    println!();
}
