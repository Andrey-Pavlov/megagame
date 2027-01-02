//! Looks for people who fly off without a reason: battle after battle, everybody who
//! lies there limp and suddenly gets quicker than a fall or a push explains.
//! flung [battles] [seconds] [first]
use mechanics::space::{v3, V3, ZERO};
use street::World;
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let args: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let get = |i: usize, d: f64| args.get(i).copied().unwrap_or(d);
    let (battles, seconds, first) = (get(0, 4.0) as usize, get(1, 40.0), get(2, 0.0) as usize);
    let work = |n: usize| {
        let mut out = format!("battle {n}\n");
        let mut w = World::with_city(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house"), &t("city")).unwrap();
        w.command(street::Command::Rapier(std::env::var("OURS").is_err()));
        w.populate(&t("body"), &format!("{}\n{}", t("folk"), t("battle"))).unwrap();
        for (i, f) in w.folk.all.iter_mut().enumerate() {
            f.body.feet = f.body.feet + v3(0.0, 0.0, 0.013 * (n * (i + 3) % 17) as f64);
        }
        let people = w.folk.all.len();
        let mut was: Vec<Option<(V3, u64)>> = vec![None; people];
        let mut told = vec![0u64; people];
        let mut limp_at = vec![0u64; people];
        let mut blast: Option<(u64, V3)> = None;
        while (w.time as f64) < seconds * 1e6 {
            w.step();
            for e in w.events.drain(..).filter(|e| matches!(e.what, street::world::Happening::Blast)) { blast = Some((w.time, e.at)); }
            if w.time % 8000 != 0 { continue; }
            for who in 0..people {
                let f = &w.folk.all[who];
                if !f.limp { was[who] = None; limp_at[who] = w.time; continue; }
                let (mut p, mut mass, mut high) = (ZERO, 0.0, 0.0f64);
                for (i, id) in f.mains.iter().enumerate().filter(|(i, _)| f.joined[*i] && f.vitals.there[*i]) {
                    let _ = i;
                    let Some(b) = w.scene.solids[id.0].body.map(|b| &w.loose.bodies[b]) else { continue };
                    p += b.speed * b.mass; mass += b.mass; high = high.max(b.at.y);
                }
                let v = p * (1.0 / f64::max(mass, 1e-6));
                let old = was[who].map_or(v, |o| o.0);
                was[who] = Some((v, w.time));
                let gain = (v - old).length();
                if (gain > 1.2 || v.y > 2.2) && w.time > told[who] + 700_000 {
                    told[who] = w.time;
                    let me = w.on_body(who, 0, v3(0.0, 1.0, 0.0));
                    let near = (0..people).filter(|&o| o != who && !w.folk.all[o].limp).map(|o| ((w.folk.all[o].body.feet - me).length(), o)).min_by(|a, b| a.0.total_cmp(&b.0));
                    let near = near.map_or(String::new(), |(d, o)| { let g = &w.folk.all[o]; format!("nearest {o} {d:.2} m going {:.1} m/s kick {}", g.body.speed.length(), g.kick.is_some()) });
                    let fastest = f.mains.iter().enumerate().filter_map(|(i, id)| w.scene.solids[id.0].body.map(|b| (w.loose.bodies[b].speed.length(), i))).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
                    let blast = blast.map_or(String::new(), |b| format!("last blast {:.2} s ago {:.1} m", (w.time - b.0) as f64 * 1e-6, (b.1 - me).length()));
                    out += &format!("{:7.3} who {who} gain {gain:.1} speed {:.1} up {:.1} high {high:.2} limp for {:.2} s awake {} spasm {} fastest {:?} | {near} | {blast}\n", w.time as f64 * 1e-6, v.length(), v.y, (w.time - limp_at[who]) as f64 * 1e-6, f.vitals.awake, f.vitals.spasm(0).is_some(), fastest);
                }
            }
        }
        out
    };
    std::thread::scope(|s| {
        let all: Vec<_> = (first..first + battles).map(|n| s.spawn(move || work(n))).collect();
        for a in all { print!("{}", a.join().unwrap()); }
    });
}
