//! Follows the fire after a hit: "burning which level aim [play 1]"
use ships::rescue::Rescue;
use ships::*;
fn main() {
    let n: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, Start { attack: Some((n[0] as usize, n[1] as usize)), aim: n[2], height: 0.0, ..START }).unwrap();
    let mut game = Rescue::new(0);
    let mut seen = (0, 0);
    while game.left(&w) > 0.0 {
        w.step();
        game.step(&mut w);
        if n.get(3) == Some(&1.0) {
            game.advise(&mut w);
        }
        if w.cruising { continue; }
        if w.steps % if w.time() - w.first_hit < 3.0 { 250 } else { 1000 } != 0 { continue; }
        let s = &w.ships[0];
        let r = &s.rooms.rooms;
        let own: Vec<usize> = (0..r.len()).filter(|i| !s.kinds[*i].is_tank()).collect();
        let sum = |f: &dyn Fn(&mechanics::compartments::Room) -> f64| own.iter().map(|i| f(&r[*i])).sum::<f64>();
        let o = s.outcome();
        println!("{:5.2} rooms burning {:2} of {} hot {:2} | MW {:6.0} | fuel spilled {:6.0} mist {:6.1} | top {:4.0} K, {:.1} bar | lost {:3} air {:3} doused {}", w.time() - w.first_hit,
            own.iter().filter(|i| r[**i].burning).count(), own.len(), own.iter().filter(|i| r[**i].heat > 420.0).count(), sum(&|q| q.fire) / 1e6, sum(&|q| q.fuel), sum(&|q| q.mist),
            own.iter().map(|i| r[*i].heat).fold(0.0, f64::max), own.iter().map(|i| r[*i].pressure() / 1e5).fold(0.0, f64::max), o.lost, o.with_air, s.deeds.doused);
        seen = (o.lost, o.with_air);
    }
    let _ = seen;
}
