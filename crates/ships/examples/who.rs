//! Who stands where at the start, and how long the crew needs to mend a cut cable there, by itself and when it is sent.

use ships::rescue::{Order, Rescue};
use ships::{Content, World};

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    for name in std::env::args().skip(1) {
        let time = |sent: bool| {
            let (mut w, mut g) = (World::alone(&content).unwrap(), Rescue::new(0));
            g.lasts = Some(100.0);
            w.ships[0].sense(0.0);
            let r = w.ships[0].named(&name).unwrap();
            w.ships[0].cut(0, r);
            if sent { g.order(&w, Order::Repairs(r)); }
            while w.time() < 60.0 && w.ships[0].broken(r) { w.step(); g.step(&mut w); }
            w.time()
        };
        let w = World::alone(&content).unwrap();
        let s = &w.ships[0];
        let r = s.named(&name).unwrap();
        let jobs: Vec<u16> = (0..s.crew.len()).filter(|n| s.things[s.crew[*n].thing as usize].room == r).map(|n| s.skills[n].job).collect();
        println!("{name}: room {r}, jobs {jobs:?}, mended after {:.1} s alone, {:.1} s when sent", time(false), time(true));
    }
}
