//! One rifle bullet somewhere into each of many people: who stops fighting, and
//! after how long? To compare with real shootings.
//! stops [kind] [count]
use mechanics::{chance::Chance, space::{v3, ZERO}, tumble::Tumbler};
use street::World;

fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let args: Vec<String> = std::env::args().collect();
    let kind = args.get(1).cloned().unwrap_or("soldier".into());
    let count: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(60);
    let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
    let people: Vec<String> = (0..count).map(|i| format!("{kind} {} {} 180", -30 + 2 * (i % 30) as i32, 20 + 4 * (i / 30) as i32)).collect();
    w.populate(&t("body"), &format!("{}\n[team one]\nside = 0\npeople = soldier 0 60 0\n[team two]\nside = 1\npeople = {}\n", t("folk"), people.join(", "))).unwrap();
    w.folk.calm = true;
    let wait = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step(); } };
    wait(&mut w, 0.3);
    let round = street::scene::RoundId(w.rounds.iter().position(|r| r.name.starts_with("7.62x39 steel")).unwrap());
    let speed = w.rounds[round.0].muzzle_speed;
    let mut luck = Chance::new(5);
    for who in 1..=count {
        // Where bullets arrive: spread around the chest.
        let f = &w.folk.all[who];
        let at = f.body.feet + v3(luck.bell() * 0.11, 1.12 + luck.bell() * 0.24, 0.0);
        let way = v3(0.0, 0.0, 1.0);
        let t = Tumbler { at: at - way * 1.1, speed: way * speed, axis: way, turn: ZERO };
        w.shoot_from(round, t);
        wait(&mut w, 0.01);
    }
    let mut stopped = vec![None; count + 1];
    let (mut why, mut fits) = (vec![String::new(); count + 1], 0);
    let mut jerked = vec![false; count + 1];
    for tick in 0..120 {
        for who in 1..=count {
            let f = &w.folk.all[who];
            let out = !f.vitals.awake || f.resolve.broken.is_some() || !f.armed;
            if out && stopped[who].is_none() {
                stopped[who] = Some(tick as f64 * 0.25);
                why[who] = if !f.vitals.awake { "faints".into() } else if let Some(b) = f.resolve.broken { format!("{b:?}") } else { "no hands".into() };
            }
            if f.vitals.spasm(3).is_some() && !std::mem::replace(&mut jerked[who], true) {
                fits += 1;
            }
        }
        wait(&mut w, 0.25);
    }
    let hit: Vec<usize> = (1..=count).filter(|&i| !w.folk.all[i].vitals.bleeds.is_empty()).collect();
    let share = |s: f64| 100 * hit.iter().filter(|&&i| stopped[i].is_some_and(|t| t <= s)).count() / hit.len().max(1);
    println!("{kind}: {} hit; out of the fight at once {} %, in 3 s {} %, in 10 s {} %, in 30 s {} %; convulsions {fits}", hit.len(), share(0.0), share(3.0), share(10.0), share(30.0));
    let out = |w: &World| hit.iter().filter(|&&i| !w.folk.all[i].vitals.awake).count();
    let (soon, fight) = (out(&w), hit.iter().filter(|&&i| w.folk.all[i].vitals.awake && w.folk.all[i].resolve.broken.is_none()).count());
    wait(&mut w, 150.0);
    println!("{kind}: unconscious after 30 s {soon}, after 3 minutes {} without help; able to fight after 30 s {fight}", out(&w));
    let mut n = std::collections::BTreeMap::new();
    hit.iter().for_each(|&i| *n.entry(why[i].clone()).or_insert(0) += 1);
    println!("{n:?}; dead after 30 s: {}", hit.iter().filter(|&&i| !w.folk.all[i].vitals.alive).count());
}
