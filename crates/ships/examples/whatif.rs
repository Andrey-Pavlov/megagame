//! Every call of one game played again with each answer: how many are safe.
use mechanics::hindsight::study;
use ships::{rescue::Rescue, review::Review, Content, Start, World, START};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, Start { attack: Some((3, 0)), aim: -0.45, height: 0.0, ..START }).unwrap();
    let (mut game, mut review) = (Rescue::new(0), Review::new(&w));
    while game.left(&w) > 0.0 {
        w.step();
        for call in game.step(&mut w) { review.asked(&w, &game, call); }
    }
    println!("real {:?}", game.outcome(&w));
    review.log.moments.truncate(9);
    let m: Vec<String> = review.log.moments.iter().map(|m| format!("{:?} room {} {:?}", m.question.map(|q| game.calls[q as usize].ask), m.question.map_or(0, |q| game.calls[q as usize].room), m.instead)).collect();
    for (n, c, o) in study(review.log.jobs(), 4).iter() { println!("{} choice {c}: safe {} dying-free lost {}", m[n as usize], o.with_air + o.escaped, o.lost); }
}
