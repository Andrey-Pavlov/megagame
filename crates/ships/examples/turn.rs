//! A short piece of a crash, always the same work, for a profiler that counts instructions:
//! valgrind --tool=callgrind target/release/examples/turn
use ships::{Content, Start, World, START};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, Start { fine: 1, ..START }).unwrap();
    while w.cruising || w.time() < w.first_hit + std::env::args().nth(1).map_or(0.15, |t| t.parse().unwrap()) {
        w.step();
    }
    // The same numbers mean the same crash.
    let sum: f64 = w.ships.iter().flat_map(|s| &s.built.shell.joints).map(|j| j.at.x + j.at.y * 3.0 + j.speed.z).sum();
    println!("{} steps, {sum}", w.steps);
}
