//! What a hand grenade on the ground does to people who stand around it, by distance.
//! cargo run --release --example grenade
use mechanics::space::{v3, ZERO};
use street::World;
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let only = std::env::args().nth(1).and_then(|a| a.parse::<f64>().ok());
    let far = [0.3f64, 0.7, 1.2, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0];
    let lines: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = far.iter().filter(|d| only.map_or(true, |o| o == **d)).map(|&d| s.spawn(move || around(d))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    println!();
    lines.iter().for_each(|l| println!("{l}"));
}
/// Eight people in a ring, in the open, half of them with plates and helmets.
fn around(far: f64) -> String {
    let (cx, cz) = (-60.0, 60.0);
    let n = 8;
    let ring: Vec<String> = (0..n).map(|i| {
        let a = (i as f64 + 0.5) * 6.2832 / n as f64;
        format!("{} {} {} 0", if i % 2 == 0 { "conscript" } else { "soldier" }, cx + far * a.cos(), cz + far * a.sin())
    }).collect();
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    // Nobody in reach on the ring at 30 centimetres stands in somebody else: one at a time there.
    let mut bled = 0;
    let gone = |f: &street::folk::Fighter| !f.vitals.awake || !f.vitals.can_stand() || f.vitals.arms[0].max(f.vitals.arms[1]) < 0.3;
    let (mut dead, mut out, mut later, mut hits, mut deaf, mut air, mut unhurt, mut count) = (0, 0, 0, 0, 0.0, 0.0, 0, 0);
    let rounds: Vec<Vec<String>> = if far < 1.0 { ring.iter().map(|r| vec![r.clone()]).collect() } else { vec![ring] };
    for r in rounds {
        let teams = format!("{}\n[team one]\nside = 0\npeople = player 40 60 0\n[team two]\nside = 1\npeople = {}\n", text("folk"), r.join(", "));
        w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        w.populate(&text("body"), &teams).unwrap();
        w.folk.calm = true;
        let run = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step(); } };
        run(&mut w, 0.1);
        w.explode(v3(cx, 0.03, cz), ZERO);
        run(&mut w, 2.0);
        for f in &w.folk.all[1..] {
            count += 1;
            dead += usize::from(!f.vitals.alive);
            out += usize::from(gone(f));
            deaf += f.vitals.hearing;
            unhurt += usize::from(f.vitals.bleeds.is_empty() && f.vitals.pain < 0.05);
            air += f.vitals.stunned;
        }
        hits += w.hits.iter().filter(|h| w.scene.solids[h.solid.0].owner.is_some_and(|o| o.main)).map(|h| h.bullet).collect::<std::collections::BTreeSet<_>>().len();
        let tell = |w: &World, when: &str| if std::env::args().nth(1).and_then(|a| a.parse::<f64>().ok()) == Some(far) {
            for (i, f) in w.folk.all.iter().enumerate().skip(1) {
                let v = &f.vitals;
                let list: Vec<String> = w.hits.iter().filter_map(|h| w.scene.solids[h.solid.0].owner.filter(|o| o.who == i).map(|o| format!("{}{}:{:.0}J/{:.0}cm", if o.main { "" } else { "*" }, o.part, h.before - h.after, 100.0 * (h.exit - h.entry).length()))).collect();
                let torn: Vec<String> = w.folk.plan.organs.iter().zip(&v.torn).filter(|(_, t)| **t > 0.05).map(|(o, t)| format!("{} {t:.1}", o.name)).collect();
                println!("{when} who {i}: blood {:.2} air {:.2} losing {:?} alive {} awake {} missing {} | {} | {}", v.blood, v.oxygen, v.losing(&w.folk.plan), v.alive, v.awake, v.there.iter().filter(|t| !**t).count(), torn.join(", "), list.join(" "));
            }
        };
        tell(&w, "2 s");
        run(&mut w, 58.0);
        tell(&w, "60 s");
        later += w.folk.all[1..].iter().filter(|f| gone(f)).count();
        bled += w.folk.all[1..].iter().filter(|f| f.vitals.oxygen < 0.1 || !f.vitals.alive).count();
    }
    let n = count as f64;
    format!("{far:4.1} m ({:5.0} kPa): dead at once {dead} of {count}, out of the fight at once {out}, after a minute {later}, dead or dying then {bled}, {:.1} fragments each, hearing left {:.0}%, stunned {:.1}, unhurt {unhurt}",
        mechanics::blast::pressure(w.charge(), far), hits as f64 / n, 100.0 * deaf / n, air / n)
}
