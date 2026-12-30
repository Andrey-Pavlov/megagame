//! Prints what an attack does over time: "attack which level aim".
use ships::*;
fn main() {
    let n: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, Start { attack: Some((n[0] as usize, n[1] as usize)), aim: n[2], height: 0.0, ..START }).unwrap();
    let mut told = 0;
    for k in 0..45 {
        while w.time() < k as f64 * 0.1 { w.step(); }
        if w.time() < 1.4 { continue; }
        let s = &w.ships[0];
        let (m, p) = s.built.shell.motion();
        let hot = s.rooms.rooms.iter().enumerate().max_by(|a, b| a.1.pressure().total_cmp(&b.1.pressure())).unwrap();
        let burning = s.rooms.rooms.iter().filter(|r| r.burning).count();
        println!("{:.1} mass {:.0} t speed {:.1?} air {:.2} burning {burning} most {} {:.1} bar {:.0} K, lost {}", w.time(), m / 1000.0, (p * (1.0 / m)).array(), s.air(), s.kinds[hot.0].name, hot.1.pressure() / 1e5, hot.1.heat, s.crew.iter().filter(|b| b.lost()).count());
        for e in &w.events[told..] { if matches!(e.kind, Kind::Blast | Kind::ShellBursts | Kind::TankTorn | Kind::FuelLeak | Kind::Crushed) { println!("      {:.3} {:?} {:?} {:.2}", e.time, e.kind, e.room.map(|r| &s.kinds[r as usize].name), e.value); } }
        told = w.events.len();
    }
}
