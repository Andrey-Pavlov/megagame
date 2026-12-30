//! Prints how a whole ship starts to turn: "spinning [no engine 1] [no wings 1]"
use ships::*;
fn main() {
    let a: Vec<bool> = std::env::args().skip(1).map(|a| a == "1").collect();
    let text: String = include_str!("../../../content/ships.txt").lines().filter(|l| !(a[1] && l.starts_with("wing"))).map(|l| format!("{l}\n")).collect();
    let content = Content::load(&text).unwrap();
    let mut w = World::new(&content, Start { attack: Some((1, 0)), height: 500.0, ..START }).unwrap();
    w.cruising = false;
    w.ships[0].strike.shots.clear();
    w.ships[0].engines = !a[0];
    for n in 0..1500 {
        w.step();
        if n % 150 == 9 {
            let s = &w.ships[0];
            println!("{:.2} spin {:?} torn {} jets {:?} v {:?}", w.time(), s.spin, s.built.shell.torn.len(), s.steering.iter().map(|j| j.on as u8).collect::<Vec<_>>(), s.velocity());
        }
    }
}
