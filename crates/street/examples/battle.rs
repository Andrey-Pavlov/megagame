//! The city battle without a screen: who does what, and what it costs.
//! battle [seconds] [quiet]
use std::{collections::BTreeMap, time::Instant};
use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let args: Vec<String> = std::env::args().collect();
    let seconds: f64 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(30.0);
    let begun = Instant::now();
    let mut w = World::with_city(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house"), &t("city")).unwrap();
    println!("built in {:.0} ms: {} solids", begun.elapsed().as_secs_f64() * 1e3, w.scene.solids.len());
    w.command(street::Command::Rapier(std::env::var("OURS").is_err()));
    let b = Instant::now();
    w.populate(&t("body"), &format!("{}\n{}", t("folk"), t("battle"))).unwrap();
    println!("people in {:.0} ms", b.elapsed().as_secs_f64() * 1e3);
    let begun = Instant::now();
    let (mut frame, mut steps) = (vec![], vec![]);
    let mut acts: BTreeMap<String, usize> = BTreeMap::new();
    let mut slow: BTreeMap<u64, f64> = BTreeMap::new();
    let mut next = 0;
    let (mut climbs, mut fails, mut falls) = (0, 0, 0);
    let mut was: Vec<(bool, bool)> = vec![(false, false); w.folk.all.len()];
    while (w.time as f64) < seconds * 1e6 {
        let end = w.time + 16_000;
        let (f, had) = (Instant::now(), w.spent);
        while w.time < end {
            let (s, was) = (Instant::now(), w.spent);
            w.step();
            let ms = s.elapsed().as_secs_f64() * 1e3;
            steps.push(ms);
            if ms > 12.0 {
                println!("{} ms: {ms:.0} = bullets {:.0} damage {:.0} falling {:.0} people {:.0} air {:.0}", w.time / 1000, (w.spent[0] - was[0]) * 1e3, (w.spent[1] - was[1]) * 1e3, (w.spent[2] - was[2]) * 1e3, (w.spent[3] - was[3]) * 1e3, (w.spent[4] - was[4]) * 1e3);
            }
            if ms > 4.0 {
                slow.insert(w.time / 1000, ms);
            }
        }
        for (f, old) in w.folk.all.iter().zip(&mut was) {
            let now = (f.going.climb.is_some(), f.limp);
            climbs += usize::from(now.0 && !old.0);
            falls += usize::from(now.1 && !old.1 && f.vitals.awake);
            fails += usize::from(f.going.failed.is_some());
            *old = now;
        }
        let ms = f.elapsed().as_secs_f64() * 1e3;
        if ms > 30.0 {
            let d: Vec<String> = ["bullets", "damage", "falling", "people", "air"].iter().enumerate().map(|(k, n)| format!("{n} {:.0}", (w.spent[k] - had[k]) * 1e3)).collect();
            println!("{} picture: {ms:.0} = {}; flying {}, moving {}", w.time / 1000, d.join(" "), w.bullets.iter().filter(|b| b.fate == street::world::Fate::Flying).count(), w.loose.moving());
        }
        if w.loose.moving() > 250 && next % 2 == 0 && args.get(2).is_some() {
            let mut names: BTreeMap<String, usize> = BTreeMap::new();
            for b in w.loose.bodies.iter().filter(|b| b.alive && !b.asleep) {
                let s = &w.scene.solids[b.parts[0] as usize];
                *names.entry(format!("{} {:?}", s.name, s.owner.map(|o| o.who))).or_default() += 1;
            }
            let mut n: Vec<_> = names.into_iter().collect();
            n.sort_by(|a, b| b.1.cmp(&a.1));
            println!("moving: {:?}", &n[..n.len().min(12)]);
        }
        frame.push(ms);
        for f in w.folk.all.iter().skip(1).filter(|f| !f.limp) {
            for p in f.mind.plan.iter().take(1) {
                *acts.entry(p.to_string()).or_default() += 1;
            }
        }
        if w.time / 3_000_000 >= next {
            next = w.time / 3_000_000 + 1;
            let line: String = w.folk.all.iter().map(|f| format!("{}{} ", if f.side == 0 { "W" } else { "E" }, if !f.vitals.alive { "dead".into() } else if !f.vitals.awake { "out".into() } else if let Some(b) = f.resolve.broken { format!("{b:?}({:.0}s,{:.1}/{:.1},{:.1})", f.resolve.since, f.resolve.strain, f.resolve.nerve, f.vitals.felt()) } else if f.limp { "down".into() } else {
                format!("{:.0},{:.0}{}", f.body.feet.x, f.body.feet.z, if f.mind.sees { "!" } else { "" }) })).collect();
            println!("{:4.0} s: {line}", w.time as f64 * 1e-6);
            if args.get(2).is_some() {
                for (i, f) in w.folk.all.iter().enumerate().skip(1).filter(|(_, f)| !f.limp) {
                    let a = f.arms.get(f.held);
                    println!("     {i} {:?} plan {:?} spot {} path {} target {:?} rounds {:?} busy {:?} pinned {} felt {:.2} down {:.1}", f.mind.act, f.mind.plan, f.mind.spot.is_some(), f.mind.path.len(), f.mind.target,
                        a.map(|a| (a.rounds, a.spares)), f.busy, f.mind.pinned > w.time, f.vitals.felt(), f.down);
                }
            }
        }
    }
    frame.sort_by(f64::total_cmp);
    steps.sort_by(f64::total_cmp);
    let shots = w.bullets.iter().filter(|b| b.by.is_some()).count();
    let said = w.folk.shouts.len();
    println!("shots {shots}, grenades {}, hits on people {}, shouts {said}, bullets {}", w.scene.craters.all.len(), w.hits.iter().filter(|h| w.scene.solids[h.solid.0].owner.is_some_and(|o| o.flesh)).count(), w.bullets.len());
    println!("climbs {climbs}, failed {fails}, knocked over {falls}, tired {:?}", w.folk.all.iter().map(|f| (f.going.effort.fresh() * 100.0) as i32).collect::<Vec<_>>());
    println!("ms per 16 ms of the world: middle {:.2}, 1 in 20 {:.2}, worst {:.2}; longest step {:.2}; in all {:.1} s", frame[frame.len() / 2], frame[frame.len() * 19 / 20], frame[frame.len() - 1], steps[steps.len() - 1], begun.elapsed().as_secs_f64());
    println!("spent: bullets {:.1} damage {:.1} falling {:.1} people {:.1} air {:.1}", w.spent[0], w.spent[1], w.spent[2], w.spent[3], w.spent[4]);
    let mut most: Vec<(usize, usize)> = (0..w.scene.solids.len()).map(|i| (w.scene.pieces(street::scene::SolidId(i)).len(), i)).collect();
    most.sort_by(|a, b| b.cmp(a));
    println!("most pieces: {}", most[..8].iter().map(|(n, i)| { let s = &w.scene.solids[*i]; let d = s.high - s.low; format!("{n} {} {} {:.1}x{:.1}x{:.1}, ", s.name, w.scene.stuff_of(street::scene::SolidId(*i)).name, d.x, d.y, d.z) }).collect::<String>());
    println!("{acts:?}\nslow steps: {:?}", slow.iter().take(12).collect::<Vec<_>>());
}
