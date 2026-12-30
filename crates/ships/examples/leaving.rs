//! Prints how a whole ship empties after the alarm.
use ships::*;
fn main() {
    let content = Content::load(&include_str!("../../../content/ships.txt").lines().filter(|l| !l.starts_with(&std::env::var("CUT").unwrap_or("!!".into()))).map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let mut w = World::new(&content, Start { attack: Some((1, 0)), height: 500.0, ..START }).unwrap();
    w.cruising = false;
    (0..200).for_each(|_| w.step());
    if std::env::args().nth(1).is_some() { w.ships[0].steering.clear(); }
    if std::env::args().nth(2).is_none() { w.ships[0].sound_alarm(); }
    for n in 0..16000 {
        w.step();
        if n % 1000 == 0 {
            if std::env::var("SHAKE").is_ok() {
                let s = &w.ships[0];
                let v = s.velocity();
                let mut worst: Vec<(f64, usize)> = s.built.shell.joints.iter().enumerate().filter(|j| j.1.plates > 0).map(|(n, j)| ((j.speed - v).length(), n)).collect();
                worst.sort_by(|a, b| b.0.total_cmp(&a.0));
                let on = |j: usize| s.built.shell.plates.iter().enumerate().filter(|p| p.1.corners.contains(&(j as u32))).map(|p| (s.built.parts[p.0], s.built.shell.metals[p.1.metal as usize].name.as_str())).next();
                println!("   mean {:.3} worst {:.2} {:?}", worst.iter().map(|w| w.0).sum::<f64>() / worst.len() as f64, worst[0].0, on(worst[0].1));
            }
            let s = &w.ships[0];
            let loose = s.crew.iter().filter(|b| b.pod.is_none() && s.things[b.thing as usize].floor.is_none()).count();
            println!("{:.0} spin {:.4} torn {} jets {} {:?} loose {} out {} air {:.3} {:?}", w.time(), s.spin.length(), s.built.shell.torn.len(), s.steering.iter().filter(|j| j.on).count(), s.steering.iter().map(|j| j.left as i32).collect::<Vec<_>>(), loose, s.outcome().escaped, s.air(), s.built.shell.torn.iter().map(|t| (s.built.shell.metals[s.built.shell.plates[t.plate as usize].metal as usize].name.as_str(), (t.time * 10.0) as i32)).collect::<std::collections::BTreeSet<_>>());
        }
    }
}
