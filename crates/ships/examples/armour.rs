//! Prints what armour is worth: the same attacks on a ship with and without it.
//! "armour letters millimetres"
use ships::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = include_str!("../../../content/ships.txt");
    let bare: String = text.lines().filter(|l| !l.starts_with("armour")).map(|l| format!("{l}\n")).collect();
    let plated = bare.replace("[ship cruiser]", &format!("[ship cruiser]\narmour = armour {}\narmour_rooms = {}", a[1].parse::<f64>().unwrap() / 1000.0, a[0]));
    let runs: Vec<_> = [bare, plated].into_iter().flat_map(|t| {
        [(4, 0, -0.3), (4, 1, -0.3), (4, 1, 0.1), (0, 0, -0.2), (3, 0, 0.1), (3, 0, -0.45)].map(|(which, level, aim)| {
            let t = t.clone();
            std::thread::spawn(move || {
                let mut w = World::new(&Content::load(&t).unwrap(), Start { attack: Some((which, level)), aim, height: 0.0, ..START }).unwrap();
                let mass = w.ships[0].mass / 1000.0;
                while w.time() < 13.0 { w.step(); }
                let s = &w.ships[0];
                let o = s.outcome();
                let mut why = std::collections::BTreeMap::new();
                for b in s.crew.iter().filter(|b| b.lost()) { *why.entry(format!("{:?}", b.state)).or_insert(0) += 1; }
                format!("{which} {level} {aim}: {mass:.0} t, lost {} with air {} air {:.2} holes {} computers {} reactor {} pieces {} deeds {:?} {why:?}", o.lost, o.with_air, o.air, s.strike.holes.len(), s.computers.iter().filter(|c| c.works).count(), s.reactor_on, s.pieces.len(), s.deeds)
            })
        })
    }).collect();
    for r in runs { println!("{}", r.join().unwrap()); }
}
