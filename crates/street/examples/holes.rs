//! holes : how much slower a scene gets when somebody lies against a wall that is shot full of holes.
use mechanics::{space::{v3, ZERO}, tumble::Tumbler};
use street::{scene::RoundId, World};
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    for shots in [0, 300] {
        let mut w = World::with_city(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house"), &t("city")).unwrap();
        let i = w.scene.solids.iter().position(|s| s.name == "wall end b").unwrap();
        let (l, h) = (w.scene.solids[i].low, w.scene.solids[i].high);
        let m = (l + h) * 0.5;
        let thin_x = h.x - l.x < h.z - l.z;
        let (side, way) = if thin_x { (v3(0.0, 0.0, 1.0), v3(1.0, 0.0, 0.0)) } else { (v3(1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0)) };
        let long = if thin_x { h.z - l.z } else { h.x - l.x };
        let feet = v3(m.x, 0.0, m.z) - way * 0.75;
        let list: Vec<String> = (0..4).map(|k| { let p = feet + side * (0.5 * k as f64 - 0.8); format!("soldier {} {} 0", p.x, p.z) }).collect();
        let folk = format!("{}\n[team one]\nside = 0\npeople = soldier 30 20 0\n[team two]\nside = 1\npeople = {}\n", t("folk"), list.join(", "));
        w.populate(&t("body"), &folk).unwrap();
        w.folk.calm = true;
        let r = RoundId(w.rounds.iter().position(|r| r.name == "7.62x39 steel core").unwrap());
        let wait = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step() } };
        for k in 0..shots {
            let p = m + side * (long * 0.8 * ((k * 37 % 100) as f64 / 100.0 - 0.5)) + v3(0.0, 0.5 * ((k * 61 % 97) as f64 / 97.0 - 0.5), 0.0);
            w.shoot_from(r, Tumbler { at: p + way * 1.0, speed: way * -700.0, axis: way * -1.0, turn: ZERO });
            wait(&mut w, 0.01);
        }
        for f in &mut w.folk.all[1..] { f.vitals.stunned = 6.0; f.vitals.blood = 1.0; }
        wait(&mut w, 0.3);
        let before = w.spent;
        wait(&mut w, 1.5);
        println!("{shots} shots: {} pieces; per 16 ms of the world: falling {:.2} ms, people {:.2} ms", w.scene.pieces(street::scene::SolidId(i)).len(), (w.spent[2] - before[2]) * 16.0 / 1.5, (w.spent[3] - before[3]) * 16.0 / 1.5);
    }
}
