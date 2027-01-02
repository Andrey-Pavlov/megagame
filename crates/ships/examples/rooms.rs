//! The neighbours of a room, by its name in content/training.txt.
use ships::{Content, World};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let w = World::alone(&content).unwrap();
    let s = &w.ships[0];
    let count = |r: u32| s.crew.iter().filter(|b| s.things[b.thing as usize].room == r).count();
    for name in std::env::args().skip(1) {
        let Some(r) = s.named(&name) else { println!("no {name}"); continue };
        println!("{name} = {r}, {} people, section {}: {:?}", count(r), s.sections[r as usize], s.doors_of(r).map(|(d, q)| (d, q, s.kinds[q as usize].letter, count(q))).collect::<Vec<_>>());
    }
}
