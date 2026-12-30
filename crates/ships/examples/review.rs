//! Plays an attack with the built-in computer or nobody, prints the radio calls
//! and the report: "review which level aim [play 1] [no report 1]"
use mechanics::hindsight::study;
use ships::review::Review;
use ships::rescue::Rescue;
use ships::*;
fn main() {
    let n: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let start = if n[0] < 0.0 { Start { speed: n[1], aim: n[2], ..START } } else { Start { attack: Some((n[0] as usize, n[1] as usize)), aim: n[2], height: 0.0, ..START } };
    let mut w = World::new(&content, start).unwrap();
    w.ships[0].fans = std::env::var("NOFANS").is_err();
    let mut game = Rescue::new(w.target());
    let mut review = Review::new(&w);
    let begin = std::time::Instant::now();
    while game.left(&w) > 0.0 {
        w.step();
        for c in game.step(&mut w) {
            review.asked(&w, &game, c);
            let call = &game.calls[c as usize];
            println!("{:.2} {:?} in {}: {} against {} {:?}", w.time() - w.first_hit, call.ask, w.ships[game.ship].kinds[call.room as usize].name, call.few, call.many, call.answers);
        }
        if n.get(3) == Some(&1.0) && !w.cruising && w.steps % 100 == 0 {
            if let Some(o) = game.advice(&w) {
                review.ordered(&w, &game, o);
                game.order(&w, o);
            }
        }
    }
    let s = &w.ships[game.ship];
    let mut why = std::collections::BTreeMap::new();
    for b in s.crew.iter().filter(|b| b.lost()) { *why.entry(format!("{:?}", b.state)).or_insert(0) += 1; }
    println!("real: {:?} {:?} {why:?} in {:.1} s", game.outcome(&w), s.deeds, begin.elapsed().as_secs_f64());
    for e in w.events.iter().filter(|e| matches!(e.kind, Kind::Panic | Kind::Shock | Kind::Patched | Kind::PlugGone | Kind::DoorByHand | Kind::DoorStuck | Kind::Doused)) { println!("  {:.2} {:?} {:?} {}", e.time - w.first_hit, e.kind, e.room.map(|r| &s.kinds[r as usize].name), e.value); }
    if n.get(4) == Some(&1.0) {
        return;
    }
    let begin = std::time::Instant::now();
    let jobs = review.log.jobs();
    println!("{} jobs", jobs.len());
    let mut all: Vec<_> = study(jobs, 4).iter().collect();
    all.sort_by_key(|a| (a.0, a.1));
    for (m, c, o) in all {
        let moment = &review.log.moments[m];
        println!("{:.2} given {:?} | {:?} -> air {} pods {} lost {}", moment.at as f64 * w.dt - w.first_hit, moment.given.iter().map(|g| g.1).collect::<Vec<_>>(), if c == 0 { None } else { Some(&moment.instead[c - 1]) }, o.with_air, o.escaped, o.lost);
    }
    println!("report in {:.1} s", begin.elapsed().as_secs_f64());
}
