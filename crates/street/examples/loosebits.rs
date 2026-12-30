use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::with_city(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house"), &t("city")).unwrap();
    w.populate(&t("body"), &format!("{}\n{}", t("folk"), t("battle"))).unwrap();
    let limbs: Vec<Vec<usize>> = w.folk.all.iter().map(|f| f.mains.iter().map(|s| w.scene.solids[s.0].body.unwrap()).collect()).collect();
    let n0 = w.scene.solids.len();
    w.moved_to.clear();
    while w.time < 6_000_000 {
        w.step();
        for (b, s) in std::mem::take(&mut w.moved_to) {
            let o = &w.scene.solids[s.0];
            if let Some(ow) = o.owner {
                println!("{:.3} s: solid {} ({}, new {}) of {} part {} main {} goes to body {b} (limb body {}), torn {:?}", w.time as f64*1e-6, s.0, o.name, s.0 >= n0, ow.who, ow.part, ow.main, limbs[ow.who][ow.part], w.folk.all[ow.who].vitals.there[ow.part]);
            }
        }
    }
}
