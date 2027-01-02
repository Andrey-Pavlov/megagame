//! What the three laws of Asimov do to the built-in computer, for every attack.
use ships::rescue::{with_computer, with_laws};
use ships::{Content, Start, World, START};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    std::thread::scope(|all| for n in [0, 1, 2, 3, 4, 5] { let content = &content; all.spawn(move || for level in [0, 1] {
        if content.attacks.get(n).is_none() { return }
        let w = World::new(content, Start { attack: Some((n, level)), aim: -0.45, height: 0.0, ..START }).unwrap();
        let (a, b) = (with_computer(w.clone(), 0), with_laws(w, 0));
        println!("{:16} {level}: free {} saved, with the laws {}", content.attacks[n].name, a.with_air + a.escaped, b.with_air + b.escaped);
    }); });
}
