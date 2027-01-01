//! Which loose things cost the time in the city battle. loads [seconds]
use std::collections::BTreeMap;
use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let seconds: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(30.0);
    let mut w = World::with_city(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house"), &t("city")).unwrap();
    w.populate(&t("body"), &format!("{}\n{}", t("folk"), t("battle"))).unwrap();
    let mut names: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    let (mut looks, mut next) = (0, 0);
    let mut class = [[0usize; 2]; 6];
    while (w.time as f64) < seconds * 1e6 {
        w.step();
        if w.time < next { continue; }
        next = w.time + 50_000;
        looks += 1;
        for b in w.loose.bodies.iter().filter(|b| b.alive && !b.parts.is_empty()) {
            let s = &w.scene.solids[b.parts[0] as usize];
            let k = if s.owner.is_some() && b.group != 0 { 0 } else if s.owner.is_some() { 1 } else if b.mass < 0.02 { 2 } else if b.mass < 0.1 { 3 } else if b.mass < 1.0 { 4 } else { 5 };
            class[k][usize::from(b.asleep)] += 1;
            if !b.asleep {
                let n = names.entry(format!("{} {k}", s.name)).or_default();
                n.0 += 1;
                n.1 += b.mass;
            }
        }
    }
    for (c, n) in class.iter().zip(["people", "bits of people", "under 20 g", "20-100 g", "0.1-1 kg", "over 1 kg"]) {
        println!("{n}: moving {:.1}, still {:.1}", c[0] as f64 / looks as f64, c[1] as f64 / looks as f64);
    }
    let mut n: Vec<_> = names.into_iter().collect();
    n.sort_by(|a, b| b.1.0.cmp(&a.1.0));
    for (k, (c, m)) in &n[..n.len().min(25)] { println!("{k}: {:.1} moving, {:.3} kg each", *c as f64 / looks as f64, m / *c as f64); }
    println!("solids there {}, spent {:?}", w.scene.solids.iter().filter(|s| !s.gone).count(), w.spent);
}
