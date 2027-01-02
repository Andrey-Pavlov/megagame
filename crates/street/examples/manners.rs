//! How people behave in a battle without the player doing anything: how often they trip,
//! fall, fire blindly, hit their own, and who is left. cargo run --release --example manners 40
use street::World;
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let seconds: f64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(40.0);
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    w.populate(&text("body"), &format!("{}\n{}", text("folk"), text("battle"))).unwrap();
    let n = w.folk.all.len();
    let (mut blind, mut falls, mut limp) = (vec![0.0; n], 0, vec![false; n]);
    let (mut seen, mut own, mut hurt, mut spin) = (0, 0, 0, 0.0f64);
    while (w.time as f64) < seconds * 1e6 {
        w.step();
        for h in &w.hits[seen..] {
            let (Some(o), Some(by)) = (w.scene.solids[h.solid.0].owner, w.bullets[h.bullet.0].by) else { continue };
            hurt += 1;
            own += usize::from(w.folk.all[o.who].side == w.folk.all[by].side && o.who != by);
        }
        seen = w.hits.len();
        if w.time % 20_000 == 0 {
            for i in 0..n {
                let f = &w.folk.all[i];
                blind[i] += if f.blind.to.is_some() { 0.02 } else { 0.0 };
                falls += usize::from(f.limp && !limp[i] && f.vitals.awake);
                limp[i] = f.limp;
                spin = spin.max(f.yaw_rate.abs());
            }
        }
        if w.time % 10_000_000 == 0 {
            let left = |s: u8| w.folk.all.iter().filter(|f| f.side == s && f.vitals.awake).count();
            println!("{:3.0} s: {} against {}; tripped {}, fell awake {falls}, weapon held out blindly {:.1} s by {}; {hurt} hits in bodies, {own} by their own side; quickest turn {spin:.1} rad/s",
                w.time as f64 * 1e-6, left(0), left(1), w.folk.tripped, blind.iter().sum::<f64>(), blind.iter().filter(|b| **b > 0.0).count());
        }
    }
    let mut said = std::collections::BTreeMap::new();
    for (_, s) in &w.folk.shouts {
        *said.entry(format!("{s:?}")).or_insert(0) += 1;
    }
    println!("called: {said:?}");
}
