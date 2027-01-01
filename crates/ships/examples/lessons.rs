//! Plays every lesson of the training: nobody does anything, and the written solution.
//!   cargo run --release -p ships --example lessons [name or all] [file]
use mechanics::crew::State;
use mechanics::trial::Stand;
use ships::drill::{Deed, Drill, Training};
use ships::Content;

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let training = Training::load(&std::fs::read_to_string(std::env::args().nth(2).unwrap_or("content/training.txt".into())).unwrap()).unwrap();
    let only = std::env::args().nth(1).filter(|o| o != "all");
    std::thread::scope(|scope| {
        for n in (0..training.lessons.len()).filter(|n| only.as_ref().is_none_or(|o| *o == training.lessons[*n].name)) {
            let (content, training) = (&content, &training);
            scope.spawn(move || for solve in [false, true] {
                let begin = std::time::Instant::now();
                let (mut world, mut game, mut drill) = Drill::begin(content, training, n).unwrap();
                let mut woke = None;
                let person = (4.0 / training.lessons[n].slower / world.dt) as u64;
                while drill.step(&world) == Stand::Busy {
                    // A person needs about four seconds per click.
                    if solve && world.steps % person == person - 1 && game.waiting.is_empty() {
                        match drill.next(&world, &game) {
                            Some(Deed::Look(r)) => drill.look(r),
                            Some(Deed::Give(wish)) => { game.obey(&world, wish); }
                            None => {}
                        }
                    }
                    world.step();
                    game.step(&mut world);
                    if !world.asleep && woke.is_none() { woke = Some(world.time()); }
                }
                let s = &world.ships[0];
                let lost = s.crew.iter().filter(|b| b.lost()).count();
                let away = s.crew.iter().filter(|b| b.state == State::Away).count();
                println!("{n:2} {:14} {} {:?} after {:5.1} s, {lost} lost, {away} away, air {:.2}, calls {}, awake {woke:?}, work {:.1} s", training.lessons[n].name,
                    if solve { "solved " } else { "nothing" }, drill.trial.stand, world.time(), s.air(), game.calls.len(), begin.elapsed().as_secs_f64());
            });
        }
    });
}
