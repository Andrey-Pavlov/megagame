//! What bullets do to people: energies, organs, pieces.
use mechanics::{space::{v3, ZERO}, tumble::Tumbler};
use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    for (part, x, y, round) in [("left forearm", -0.225, 1.05, "7.62x39 hollow point"), ("chest", -0.08, 1.33, "7.62x39 steel core"), ("chest", -0.08, 1.33, "7.62x39 hollow point"),
        ("head", 0.0, 1.70, "7.62x39 steel core"), ("belly", 0.05, 1.12, ".45 full jacket"), ("left thigh", -0.09, 0.7, "7.62x39 steel core")] {
        let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
        let folk = format!("{}\n[team one]\nside = 0\npeople = soldier 0 0 0\n[team two]\nside = 1\npeople = soldier 0 20 180\n", t("folk"));
        w.populate(&t("body"), &folk).unwrap();
        w.folk.calm = true;
        for _ in 0..100 { w.step(); }
        let p = w.folk.plan.part(part).unwrap();
        println!("--- {part}, {round}");
        for k in 0..6 {
            let id = w.folk.all[1].mains[p];
            let (at, way) = w.now_at(id, v3(x + 0.012 * (k as f64 - 2.0), y, 0.0), v3(0.0, 0.0, 1.0));
            let r = street::scene::RoundId(w.rounds.iter().position(|r| r.name == round).unwrap());
            let speed = w.rounds[r.0].muzzle_speed;
            let known = w.hits.len();
            w.shoot_from(r, Tumbler { at: at - way * 0.6, speed: way * speed, axis: way, turn: ZERO });
            let end = w.time + 30_000;
            while w.time < end { w.step(); }
            for h in &w.hits[known..] {
                if !w.is_splinter(h.bullet) {
                    println!("  {} {:.0} -> {:.0} J, {:.0} mm{}", w.scene.solids[h.solid.0].name, h.before, h.after, (h.exit - h.entry).length() * 1e3, if h.stuck { " stuck" } else { "" });
                }
            }
            let f = &w.folk.all[1];
            let weight = w.scene.pieces(f.mains[p]).iter().map(|p| p.shape.volume()).sum::<f64>() * 1e3;
            println!("  now {} pieces, {weight:.2} l, torn: {:?}, there {}", w.scene.pieces(f.mains[p]).len(),
                w.folk.plan.organs.iter().zip(&f.vitals.torn).filter(|t| *t.1 > 0.0).map(|(o, t)| format!("{} {t:.2}", o.name)).collect::<Vec<_>>(), f.vitals.there[p]);
            if part != "left forearm" { break; }
        }
    }
}
