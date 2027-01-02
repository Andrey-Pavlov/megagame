//! What small bits and falling things do to people in a battle: every hit by a splinter,
//! by what it was, and how hard it hit. cargo run --release --example debris 60
use street::World;
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let seconds: f64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(40.0);
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    w.populate(&text("body"), &format!("{}\n{}", text("folk"), text("battle"))).unwrap();
    while (w.time as f64) < seconds * 1e6 {
        w.step();
    }
    let mut all = std::collections::BTreeMap::<String, (usize, f64, f64, f64)>::new();
    for h in w.hits.iter().filter(|h| w.scene.solids[h.solid.0].owner.is_some_and(|o| o.main)) {
        let b = &w.bullets[h.bullet.0];
        let e = all.entry(w.rounds[b.round.0].name.clone()).or_default();
        let deep = (h.exit - h.entry).length();
        *e = (e.0 + 1, e.1 + h.before, e.2.max(h.before), e.3.max(deep));
    }
    for (name, (n, sum, most, deep)) in all {
        println!("{name}: {n} hits, {:.0} J on average, {most:.0} J at most, up to {:.0} cm deep", sum / n as f64, deep * 100.0);
    }
    for f in &w.folk.all {
        println!("side {} {:5.2} l of blood, pain {:.2}, alive {}", f.side, f.vitals.blood, f.vitals.pain, f.vitals.alive);
    }
}
