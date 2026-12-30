//! Making a plan out of single actions, the way the enemies in F.E.A.R. do: nobody
//! writes down what to do in which situation. Every action says what it needs and
//! what it changes, and the cheapest row of actions that reaches the goal is
//! found each time again.

/// Up to 64 yes-or-no facts, one bit each.
pub type Facts = u64;

#[derive(Clone, Debug)]
pub struct Action {
    pub name: &'static str,
    /// Must be true, and must be false, before it can be done.
    pub needs: Facts,
    pub forbids: Facts,
    /// Becomes true, and stops being true, by doing it.
    pub gives: Facts,
    pub ends: Facts,
    /// Seconds, risk, or whatever counts: less is better.
    pub cost: f64,
}

/// The cheapest actions that make all of `goal` true. Empty: it is already.
pub fn plan(now: Facts, goal: Facts, actions: &[Action]) -> Option<Vec<usize>> {
    struct Node {
        facts: Facts,
        cost: f64,
        from: usize,
        by: usize,
        done: bool,
    }
    let mut all = vec![Node { facts: now, cost: 0.0, from: 0, by: 0, done: false }];
    loop {
        let (i, _) = all.iter().enumerate().filter(|(_, n)| !n.done).min_by(|a, b| a.1.cost.total_cmp(&b.1.cost))?;
        all[i].done = true;
        let (facts, cost) = (all[i].facts, all[i].cost);
        if facts & goal == goal {
            let (mut steps, mut i) = (vec![], i);
            while i != 0 {
                steps.push(all[i].by);
                i = all[i].from;
            }
            steps.reverse();
            return Some(steps);
        }
        if all.len() > 400 {
            return None;
        }
        for (k, a) in actions.iter().enumerate() {
            if facts & a.needs != a.needs || facts & a.forbids != 0 {
                continue;
            }
            let (next, c) = (facts & !a.ends | a.gives, cost + a.cost.max(0.01));
            match all.iter().position(|n| n.facts == next) {
                Some(j) if all[j].cost <= c || all[j].done => {}
                Some(j) => (all[j].cost, all[j].from, all[j].by) = (c, i, k),
                None => all.push(Node { facts: next, cost: c, from: i, by: k, done: false }),
            }
        }
    }
}

/// How well something passes by: when it is nearest, and how far away then.
/// `at` and `speed` of the thing, and an upright person from `feet` to `top`.
pub fn passes(at: crate::space::V3, speed: crate::space::V3, feet: crate::space::V3, top: f64) -> (f64, f64) {
    let flat = speed.x * speed.x + speed.z * speed.z;
    let to = feet - at;
    let time = if flat > 1e-9 { ((to.x * speed.x + to.z * speed.z) / flat).max(0.0) } else { 0.0 };
    let p = at + speed * time;
    let y = p.y.clamp(feet.y, feet.y + top);
    (time, (p - crate::space::v3(feet.x, y, feet.z)).length())
}

/// Upward throw that lands `far` metres away and `up` metres higher, at this
/// speed: the lower of the two angles, or none when it is too far.
pub fn throw_angle(speed: f64, far: f64, up: f64, gravity: f64) -> Option<f64> {
    let v2 = speed * speed;
    let root = v2 * v2 - gravity * (gravity * far * far + 2.0 * up * v2);
    let up = (v2 - root.max(0.0).sqrt()) / (gravity * far.max(1e-9));
    let l = (1.0 + up * up).sqrt();
    (root >= 0.0 && far > 0.0).then(|| crate::math::angle_of(up / l, 1.0 / l))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    const LOADED: Facts = 1;
    const SAFE: Facts = 2;
    const SEES: Facts = 4;
    const PINNED: Facts = 8;
    const WON: Facts = 16;

    fn actions(open_fire: f64) -> Vec<Action> {
        let a = |name, needs, forbids, gives, ends, cost| Action { name, needs, forbids, gives, ends, cost };
        vec![
            a("shoot from cover", LOADED | SAFE | SEES, 0, WON, 0, 2.0),
            a("shoot in the open", LOADED | SEES, SAFE, WON, 0, open_fire),
            a("reload", 0, LOADED, LOADED, 0, 2.5),
            a("take cover", 0, SAFE, SAFE | SEES, 0, 3.0),
            a("flank", PINNED, 0, SAFE | SEES, 0, 1.0),
        ]
    }

    /// With an empty weapon under fire somebody loads and takes cover before
    /// shooting; when a friend keeps the enemy down, the plan becomes to go around.
    #[test]
    fn plans_follow_the_situation() {
        let names = |now, cost| {
            let a = actions(cost);
            plan(now, WON, &a).unwrap().into_iter().map(|i| a[i].name).collect::<Vec<_>>()
        };
        let mut p = names(SEES, 20.0);
        assert_eq!(p.pop(), Some("shoot from cover"));
        p.sort();
        assert_eq!(p, ["reload", "take cover"]);
        assert_eq!(names(SEES | LOADED, 1.0), ["shoot in the open"]);
        assert_eq!(names(LOADED | PINNED, 20.0), ["flank", "shoot from cover"]);
        assert!(plan(0, 32, &actions(1.0)).is_none());
    }

    /// A bullet that will miss by half a metre in a tenth of a second is known in
    /// advance, and a thrown thing lands where it should.
    #[test]
    fn looks_ahead() {
        let (t, far) = passes(v3(0.5, 1.2, -70.0), v3(0.0, 0.0, 700.0), v3(0.0, 0.0, 0.0), 1.8);
        assert!((t - 0.1).abs() < 1e-9 && (far - 0.5).abs() < 1e-9);
        let a = throw_angle(15.0, 12.0, -1.0, 9.81).unwrap();
        let (s, c) = crate::math::sin_cos(a);
        let t = 12.0 / (15.0 * c);
        assert!((15.0 * s * t - 4.905 * t * t + 1.0).abs() < 1e-6);
        assert!(throw_angle(5.0, 30.0, 0.0, 9.81).is_none());
    }
}
