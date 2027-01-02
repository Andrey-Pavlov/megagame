//! Who gets wounded in every attack, what the crew does about it, and how many pull through,
//! without orders and with the built-in computer.

use mechanics::crew::{Cause, State};
use ships::rescue::Rescue;
use ships::{Content, Start, World, START};

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let w = World::new(&content, START).unwrap();
    let s = &w.ships[0];
    for (r, k) in s.kinds.iter().enumerate().filter(|(_, k)| k.beds > 0) {
        println!("{} {} section {}: {} beds, medic there: {}", k.letter, r, s.sections[r], s.beds[r], s.medic_in(r as u32));
    }
    std::thread::scope(|all| {
        for (n, a) in content.attacks.iter().enumerate() {
            for helped in [false, true] {
                let content = &content;
                all.spawn(move || {
                    let mut w = World::new(content, Start { attack: Some((n, 1)), aim: -0.45, height: 0.0, ..START }).unwrap();
                    let mut g = Rescue::new(0);
                    let begun = std::time::Instant::now();
                    while g.left(&w) > 0.0 && begun.elapsed().as_secs() < 50 {
                        w.step();
                        g.step(&mut w);
                        if helped {
                            g.advise(&mut w);
                        }
                    }
                    let (s, o) = (&w.ships[0], g.outcome(&w));
                    let bled = s.crew.iter().filter(|b| b.state == State::Lost(Cause::Bled)).count();
                    println!("{:16} {} {} saved {}, lost {} ({bled} bled), wounded {} (any {}), dying {}, dressings {}, to bed {}, calls {:?}", a.name, if helped { "computer" } else { "nobody  " },
                        o.people, o.with_air + o.escaped, o.lost, o.wounded, s.crew.iter().filter(|b| !b.lost() && b.wound.any()).count(), o.dying, s.deeds.dressed, s.deeds.bedded, g.calls.iter().filter(|c| c.ask == ships::rescue::Ask::Hurt).count());
                });
            }
        }
    });
}
