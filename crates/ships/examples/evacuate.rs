//! Prints how people get to the pods: "evacuate which level" (nothing: no attack harm, just the alarm).
use mechanics::crew::State;
use ships::*;
fn main() {
    let n: Vec<usize> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let start = Start { attack: Some((n.first().copied().unwrap_or(1), n.get(1).copied().unwrap_or(0))), aim: 0.1, height: if n.is_empty() { 500.0 } else { 0.0 }, ..START };
    let mut w = World::new(&content, start).unwrap();
    println!("{} pods, {} people, {:?}, {} cables", w.ships[0].pods.len(), w.ships[0].crew.len(), w.ships[0].computers, w.ships[0].system(0).len());
    if n.is_empty() {
        w.cruising = false;
    }
    for k in 0..45 {
        while w.time() < k as f64 { w.step(); }
        if k == 3 { w.ships[0].sound_alarm(); }
        let s = &w.ships[0];
        let c = |f: &dyn Fn(&mechanics::crew::Body) -> bool| s.crew.iter().filter(|b| f(b)).count();
        println!("{k} called {} aboard {} suits {} flown {} away {} well {} lost {} obey {} computers {:?}", c(&|b| b.called), c(&|b| b.pod.is_some()), c(&|b| b.suit), s.flown, c(&|b| b.state == State::Away), c(&|b| b.state == State::Well), c(&|b| b.lost()),
            s.obeys.iter().filter(|o| **o).count(), s.computers.iter().map(|c| (c.works, c.racks.len(), c.battery)).collect::<Vec<_>>());
    }
}
