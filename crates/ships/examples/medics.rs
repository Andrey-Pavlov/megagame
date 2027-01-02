//! Does it help to send medics? The built-in computer with and without that order, and how fast the wounded bleed.
use ships::rescue::{Order, Rescue};
use ships::{Content, Start, World, START};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    std::thread::scope(|all| for (n, level) in [(3, 1), (4, 1), (2, 1), (5, 1)] { let content = &content; all.spawn(move || for send in [false, true] {
        let mut w = World::new(content, Start { attack: Some((n, level)), aim: -0.45, height: 0.0, ..START }).unwrap();
        let mut g = Rescue::new(0);
        while g.left(&w) > 0.0 {
            w.step();
            g.step(&mut w);
            if let Some(o) = g.tips(&w).iter().filter_map(|t| t.order).find(|o| send || !matches!(o, Order::Medics(_))).filter(|_| g.waiting.is_empty()) { g.order(&w, o); }
        }
        let (s, o) = (&w.ships[0], g.outcome(&w));
        let mut t: Vec<i64> = s.crew.iter().filter(|b| !b.lost() && b.wound.open()).map(|b| b.wound.minutes() as i64).collect(); t.sort();
        println!("{} medics {send}: safe {} wounded {} dying {} dressed {} bed {} calls {} minutes {t:?}", content.attacks[n].name, o.with_air + o.escaped, o.wounded, o.dying, s.deeds.dressed, s.deeds.bedded, g.calls.iter().filter(|c| c.ask == ships::rescue::Ask::Hurt).count());
    }); });
}
