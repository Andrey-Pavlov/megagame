//! What a grenade and bullets do to wood: bending, breaking, and what it costs.
use mechanics::space::v3;
use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
    let at = match std::env::args().nth(1).as_deref() { Some("attic") => v3(0.0, 3.1, -6.4), Some("under") => v3(0.0, 1.6, -4.6), _ => v3(-0.4, 0.5, -6.6) };
    for _ in 0..300 { w.step(); }
    let whole = w.scene.solids.len();
    w.explode(at, v3(0.0, 0.0, 0.0));
    let (mut worst, mut bends) = (0.0f64, 0);
    for f in 0..std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(240) {
        let s = w.spent;
        let b = std::time::Instant::now();
        let end = w.time + 16_667;
        while w.time < end { w.step(); bends = bends.max(w.bending()); }
        let ms = b.elapsed().as_secs_f64() * 1e3;
        if ms > 14.0 { let d: Vec<String> = (0..5).map(|i| format!("{:.1}", (w.spent[i] - s[i]) * 1e3)).collect(); println!("frame {f}: {ms:.1} ms: bullets, damage, falling, rest, air {d:?} moving {}", w.loose.moving()) }
        worst = worst.max(ms);
    }
    let wood = |i: usize| w.scene.stuff_of(street::scene::SolidId(i)).stiff > 0.0;
    let mut broken = std::collections::BTreeMap::new();
    for i in whole..w.scene.solids.len() {
        if wood(i) { *broken.entry(w.scene.solids[i].name.clone()).or_insert(0) += 1; }
    }
    println!("at most {bends} bending at once, worst {worst:.1} ms, new wooden parts: {broken:?}");
}
