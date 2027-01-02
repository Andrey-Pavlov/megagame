//! Loose solid objects, moved by the ready-made library Rapier. It works on the
//! same list of bodies as `mechanics::loose`, so a game can switch between the two
//! at any moment: speeds, places, joints and shapes live in `Loose`, and this only
//! keeps a copy for the library.
//!
//! What it adds to the library: shapes that are cut while they move, scenery that
//! is only looked up where something moves, ground with holes, drag of the air,
//! muscles, and bodies led by something else that feel what pushes them.

use mechanics::{
    carve::Shape,
    loose::{Body, Loose, Place, Thud},
    pierce::Piece,
    space::{v3, Turn, V3, ZERO},
};
use rapier3d_f64::{parry::utils::Array2, prelude::*};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};

const GRIP: f64 = 0.55;
/// Broken walls by the tonne slide on crumbs and edges that give way.
const GRIP_BIG: f64 = 0.35;
const BOUNCE: f64 = 0.2;
const FASTEST: f64 = 80.0;
const AIR: f64 = 1.2;
/// Things this light (kilogrammes) do not hit each other.
const LIGHT: f64 = 0.02;
/// How stiff a contact is. Softer, and heavy stacks sink into each other.
const STIFF: f64 = 90.0;
/// The step it is made for, in seconds. Half as long works too.
pub const STEP: f64 = 0.008;
/// Slower than this (metres per second) for so long (seconds) is at rest.
const CALM: f64 = 0.09;
const REST: f64 = 0.35;
/// Something that trembles but has not left its place (metres, and the same for how far
/// it turned) for so many steps is at rest too. One shaking book would otherwise keep
/// everything awake that touches it.
const PLACE: f64 = 0.004;
const TREMBLES: u32 = 125;
/// Blows slower than this are not reported.
const BLOW: f64 = 0.5;
/// Ground is made in squares of this size, and holes in it from smaller ones.
const TILE: f64 = 4.0;
const FINE: usize = 32;
/// Every so many steps a body looks again at who is near.
const LOOK: usize = 8;

/// Solids of more pieces than this are made simpler for the library: convex parts
/// may be this much bigger than what they stand for, and are halved this often.
const FEW: usize = 3;
const FILLED: f64 = 1.25;
/// Bodies of more parts than this keep one shape per part.
const MANY: usize = 40;
const DEEPEST: usize = 4;

/// What moves further than this (metres) in one step is followed all the way.
const QUICK: f64 = 0.03;

/// How many other processor cores help when much breaks at once.
const HELPERS: usize = 3;
/// Fewer pieces than this are done sooner than helpers are called.
const WORTH_IT: usize = 120;

/// What appears this deep (metres) inside somebody, such as a weapon that falls
/// out of a hand, is not pressed out of them. The two pass through each other until
/// they are no deeper in each other than the second number.
const BORN_INSIDE: f64 = 0.01;
const OUT_AGAIN: f64 = 0.002;

/// Somebody on their feet who bumps into a body that lies there pushes with this force
/// at most (newtons per limb): the legs behind it give way. Without a limit every step
/// would hit like a ton and throw the body into the air.
const SHOVES: f64 = 120.0;

const SMALL: Group = Group::GROUP_1;
const LARGE: Group = Group::GROUP_2;

fn to(v: V3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}
fn from(v: Vector) -> V3 {
    v3(v.x, v.y, v.z)
}
fn spot(at: V3, turn: Turn) -> Pose {
    Pose::from_parts(to(at), Rotation::from_xyzw(turn.v.x, turn.v.y, turn.v.z, turn.w).normalize())
}

/// What the library knows about one body.
struct Twin {
    handle: RigidBodyHandle,
    /// Parts, the stamp of their shape, and their colliders.
    parts: Vec<(u32, u32, Option<ColliderHandle>)>,
    mass: f64,
    small: bool,
    /// The first part carries the shape of all.
    one: bool,
    group: u32,
    led: bool,
    asleep: bool,
    at: V3,
    turn: Turn,
    speed: V3,
    spin: V3,
    /// Before the last step, to see how hard it hit.
    before: (V3, V3, V3),
    /// Scenery it can touch as long as it stays in this box.
    around: (V3, V3),
    near: Vec<u32>,
    seen: bool,
    /// Half of its thinnest side: what moves further than this in a step needs care.
    thin: f64,
    /// New, or let go a moment ago: in the next step it may turn out to be inside something.
    fresh: bool,
    /// Its contacts are looked at before they count.
    checked: bool,
    /// Where it has been for so many steps.
    stays: (V3, Turn, u32),
}

struct Hooks {
    /// Group, led, by number of the body.
    who: Vec<(u32, bool)>,
    /// Neighbours on a joint, in order.
    kin: Vec<(u32, u32)>,
    selves: bool,
    fresh: Vec<bool>,
    inside: BTreeSet<(u32, u32)>,
    /// Pairs looked at in this step, and those that are too deep in each other.
    looked: Mutex<(BTreeSet<(u32, u32)>, BTreeSet<(u32, u32)>)>,
    /// Who stands or walks (first) touches who lies there: points, how deep, and the way
    /// from the first to the second.
    bumps: Mutex<BTreeMap<(u32, u32), Vec<(V3, f64, V3)>>>,
}

impl PhysicsHooks for Hooks {
    fn filter_contact_pair(&self, c: &PairFilterContext) -> Option<SolverFlags> {
        let number = |h: ColliderHandle| c.colliders[h].user_data as usize;
        let (i, j) = (number(c.collider1), number(c.collider2));
        let yes = Some(SolverFlags::COMPUTE_RIGID_IMPULSES);
        if i == 0 || j == 0 {
            return yes;
        }
        let (a, b) = (self.who[i - 1], self.who[j - 1]);
        if a.0 == 0 || a.0 != b.0 {
            return yes;
        }
        let pair = (i.min(j) as u32 - 1, i.max(j) as u32 - 1);
        (self.selves && !a.1 && !b.1 && self.kin.binary_search(&pair).is_err()).then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }

    fn modify_solver_contacts(&self, c: &mut ContactModificationContext) {
        let number = |h: ColliderHandle| (c.colliders[h].user_data as u32).checked_sub(1);
        let (Some(i), Some(j)) = (number(c.collider1), number(c.collider2)) else { return };
        let ModifiableContacts::Rigid(m) = &mut c.contacts else { return };
        let pair = (i.min(j), i.max(j));
        let (a, b) = (self.who[i as usize], self.who[j as usize]);
        if a.0 != 0 && b.0 != 0 && a.1 != b.1 {
            let (key, sign) = if a.1 { ((i, j), 1.0) } else { ((j, i), -1.0) };
            let way = from(*m.normal) * sign;
            let mut bumps = self.bumps.lock().unwrap();
            let all = bumps.entry(key).or_default();
            all.extend(m.solver_contacts.iter().map(|c| ((from(c.anchor1) + from(c.anchor2)) * 0.5, -c.dist, way)));
            m.solver_contacts.clear();
            return;
        }
        let (inside, fresh) = (self.inside.contains(&pair), self.fresh[i as usize] || self.fresh[j as usize]);
        // Only around what is led or has limbs. Broken walls start out in contact, and have
        // to go on carrying each other.
        let someone = |i: u32| self.who[i as usize] != (0, false);
        if !inside && !(fresh && (someone(i) || someone(j))) {
            return;
        }
        let deep = -m.solver_contacts.iter().map(|c| c.dist).fold(0.0, f64::min);
        let mut looked = self.looked.lock().unwrap();
        looked.0.insert(pair);
        if deep > if inside { OUT_AGAIN } else { BORN_INSIDE } {
            looked.1.insert(pair);
        }
        if inside || deep > OUT_AGAIN {
            m.solver_contacts.clear();
        }
    }
}

pub struct Rigid {
    world: PhysicsWorld,
    twins: Vec<Option<Twin>>,
    /// What stands still, by number of the part, with the stamp of its shape.
    still: BTreeMap<u32, (u32, Option<ColliderHandle>, (V3, V3))>,
    ground: BTreeMap<(i32, i32), ColliderHandle>,
    joints: BTreeMap<(usize, usize), ImpulseJointHandle>,
    /// Shapes worked out before. Holding on to them keeps their address theirs.
    hulls: HashMap<usize, (Arc<Shape>, Option<(Pose, SharedShape)>)>,
    /// Pairs of bodies that pass through each other until they are apart.
    inside: BTreeSet<(u32, u32)>,
    /// Worked out at the start of a step for bodies that are new or changed.
    ready: BTreeMap<u32, Vec<(Pose, SharedShape)>>,
    steps: usize,
    /// Is anything moving so quickly that its whole way has to be followed?
    quick: bool,
}

impl Default for Rigid {
    fn default() -> Rigid {
        let mut world = PhysicsWorld::default();
        let p = &mut world.integration_parameters;
        p.length_unit = 0.1;
        p.contact_softness.natural_frequency = STIFF;
        p.static_contact_softness.natural_frequency = STIFF;
        Rigid { world, twins: vec![], still: BTreeMap::new(), ground: BTreeMap::new(), joints: BTreeMap::new(), hulls: HashMap::new(), inside: BTreeSet::new(), ready: BTreeMap::new(), steps: 0, quick: false }
    }
}

fn apart(al: V3, ah: V3, bl: V3, bh: V3) -> bool {
    al.x > bh.x || al.y > bh.y || al.z > bh.z || bl.x > ah.x || bl.y > ah.y || bl.z > ah.z
}

/// A piece as the library wants it. Plain boxes are much quicker than other shapes.
fn hull(p: &Piece) -> Option<(Pose, SharedShape)> {
    let corners = p.shape.corners();
    let (middle, half) = ((p.low + p.high) * 0.5, (p.high - p.low) * 0.5);
    let edge = |v: f64, l: f64, h: f64| (v - l).abs() < 1e-7 || (v - h).abs() < 1e-7;
    let size = p.high - p.low;
    let full = (p.volume - size.x * size.y * size.z).abs() < 1e-6 * p.volume;
    if full && corners.iter().all(|c| edge(c.x, p.low.x, p.high.x) && edge(c.y, p.low.y, p.high.y) && edge(c.z, p.low.z, p.high.z)) {
        return Some((Pose::from_translation(to(middle)), SharedShape::cuboid(half.x, half.y, half.z)));
    }
    // Around its own middle, so that numbers stay small and exact.
    let points: Vec<Vector> = corners.iter().map(|&c| to(c - middle)).collect();
    if points.len() < 4 || half.x.min(half.y).min(half.z) < 1e-5 {
        return None;
    }
    SharedShape::convex_hull(&points).map(|s| (Pose::from_translation(to(middle)), s))
}

/// A solid full of bullet holes lies and slides like one without them. So many
/// pieces become a few convex ones, split only where the solid is really hollow.
/// False when that changed the shape a lot.
fn simpler(pieces: &mut [&Loosely], deep: usize, out: &mut Vec<(Pose, SharedShape)>) -> bool {
    let far = v3(1e9, 1e9, 1e9);
    let (low, high) = pieces.iter().fold((far, -far), |b, p| (b.0.min(p.0.low + p.1), b.1.max(p.0.high + p.1)));
    let middle = (low + high) * 0.5;
    if let [one] = pieces {
        out.extend(hull(one.0).map(|h| (Pose::from_translation(to(one.1)) * h.0, h.1)));
        return true;
    }
    let points: Vec<Vector> = pieces.iter().flat_map(|p| p.0.shape.corners().into_iter().map(|c| to(c + p.1 - middle))).collect();
    if let Some(s) = SharedShape::convex_hull(&outermost(points, (high - low) * 0.5)) {
        let full = s.mass_properties(1.0).mass();
        let fits = full < pieces.iter().map(|p| p.0.volume).sum::<f64>() * FILLED;
        if deep >= DEEPEST || fits {
            out.push((Pose::from_translation(to(middle)), s));
            return fits;
        }
    }
    let size = (high - low).array();
    let axis = (0..3).fold(0, |b, i| if size[i] > size[b] { i } else { b });
    let place = |p: &Loosely| (p.0.low + p.0.high + p.1 * 2.0).array()[axis];
    pieces.sort_by(|p, q| place(p).total_cmp(&place(q)));
    let (a, b) = pieces.split_at_mut(pieces.len() / 2);
    simpler(a, deep + 1, out) & simpler(b, deep + 1, out)
}

/// The same for many parts. A blast breaks a lot at once, and making it simpler is most
/// of the work, so other processor cores help. Who does what changes nothing in the result.
fn shared_out<'a>(parts: impl Iterator<Item = (u32, &'a [Piece])>) -> BTreeMap<u32, Vec<(Pose, SharedShape)>> {
    let hard: Vec<(u32, &[Piece])> = parts.filter(|p| p.1.len() > FEW).collect();
    let mut ready = BTreeMap::new();
    if hard.iter().map(|p| p.1.len()).sum::<usize>() < WORTH_IT || hard.len() < 2 {
        return ready;
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = vec![];
        while let Some((p, pieces)) = hard.get(next.fetch_add(1, Ordering::Relaxed)) {
            done.push((*p, simple(pieces)));
        }
        done
    };
    std::thread::scope(|s| {
        let others: Vec<_> = (0..HELPERS).map(|_| s.spawn(work)).collect();
        ready.extend(work());
        others.into_iter().for_each(|o| ready.extend(o.join().unwrap()));
    });
    ready
}

/// Only the points furthest out in 26 directions, when there are many: the sides,
/// edges and corners of the box around them. `half`: half the size of that box.
fn outermost(points: Vec<Vector>, half: V3) -> Vec<Vector> {
    if points.len() <= 40 {
        return points;
    }
    let mut kept: Vec<usize> = (0..27).filter(|&d| d != 13).filter_map(|d| {
        let way = |k: usize, size: f64| ((d / k % 3) as f64 - 1.0) / size.max(1e-6);
        let way = Vector::new(way(1, half.x), way(3, half.y), way(9, half.z));
        (0..points.len()).max_by(|&a, &b| points[a].dot(way).total_cmp(&points[b].dot(way)))
    }).collect();
    kept.sort_unstable();
    kept.dedup();
    kept.into_iter().map(|i| points[i]).collect()
}

/// A few shapes that stand for one part of many pieces. None for a part of few.
fn simple(pieces: &[Piece]) -> Vec<(Pose, SharedShape)> {
    let mut all = vec![];
    if pieces.len() > FEW {
        let whole: Vec<Loosely> = pieces.iter().map(|p| (p, ZERO)).collect();
        simpler(&mut whole.iter().collect::<Vec<_>>(), 0, &mut all);
    }
    all
}

/// A piece and how far it is shifted.
type Loosely<'a> = (&'a Piece, V3);

impl Rigid {
    /// The shape of a part as one collider, moved by `shift`.
    fn collider(&mut self, pieces: &[Piece], shift: V3) -> Option<ColliderBuilder> {
        let mut all = simple(pieces);
        if all.is_empty() {
            for p in pieces {
                let found = self.hulls.entry(Arc::as_ptr(&p.shape) as usize).or_insert_with(|| (p.shape.clone(), hull(p)));
                all.extend(found.1.clone());
            }
        }
        joined(all, shift)
    }

    /// The shape of a whole body, if a few convex ones can stand for it.
    fn as_one(&self, b: &Body, place: &impl Place) -> Option<ColliderBuilder> {
        if b.parts.len() > MANY || b.parts.len() < 2 {
            return None;
        }
        let all: Vec<Loosely> = b.parts.iter().flat_map(|&p| {
            let (pieces, shift) = place.shape(p);
            pieces.iter().map(move |p| (p, shift))
        }).collect();
        if all.is_empty() {
            return None;
        }
        let mut list: Vec<&Loosely> = all.iter().collect();
        let mut out = vec![];
        // Limbs are nearly convex: one shape for each.
        let fits = simpler(&mut list, if b.group != 0 { DEEPEST } else { 1 }, &mut out);
        (fits || b.group != 0).then(|| joined(out, b.middle * -1.0)).flatten()
    }
}

fn joined(mut all: Vec<(Pose, SharedShape)>, shift: V3) -> Option<ColliderBuilder> {
        let shifted = Pose::from_translation(to(shift));
        let c = match all.len() {
            0 => return None,
            1 => {
                let (at, shape) = all.pop()?;
                ColliderBuilder::new(shape).position(shifted * at)
            }
            _ => ColliderBuilder::compound(all).position(shifted),
        };
        Some(c.mass_properties(MassProperties::default()).friction(GRIP).restitution(BOUNCE))
}

impl Rigid {
    fn drop_collider(&mut self, c: Option<ColliderHandle>) {
        let w = &mut self.world;
        if let Some(c) = c {
            w.colliders.remove(c, &mut w.islands, &mut w.bodies, &mut w.soft_bodies, false);
        }
    }

    /// Makes sure that these parts of the scenery are there, in their present shape.
    fn stand(&mut self, parts: &[u32], place: &impl Place) {
        let new: Vec<(u32, u32)> = parts.iter().map(|&p| (p, place.stamp(p))).filter(|p| self.still.get(&p.0).is_none_or(|s| s.0 != p.1)).collect();
        let mut ready = shared_out(new.iter().map(|p| (p.0, place.shape(p.0).0)));
        for (part, stamp) in new {
            self.drop_collider(self.still.get(&part).and_then(|s| s.1));
            let (pieces, shift) = place.shape(part);
            let c = match ready.remove(&part).filter(|r| !r.is_empty()) {
                Some(all) => joined(all, shift),
                None => self.collider(pieces, shift),
            };
            let c = c.map(|c| self.world.colliders.insert(c.collision_groups(groups(false))));
            self.still.insert(part, (stamp, c, place.around(part)));
        }
    }

    /// Where the scenery changed: forget what is gone, and have everybody look again.
    fn look_again(&mut self, l: &mut Loose, place: &impl Place) {
        let changes = l.take_changes();
        let (low, high) = changes.iter().fold((v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9)), |a, c| (a.0.min(c.0), a.1.max(c.1)));
        let mut close: Vec<(u32, (V3, V3))> = if changes.is_empty() { vec![] } else { self.still.iter().filter(|s| !apart(low, high, s.1 .2 .0, s.1 .2 .1)).map(|s| (*s.0, s.1 .2)).collect() };
        for (low, high) in changes {
            for t in self.twins.iter_mut().flatten() {
                t.seen &= apart(low, high, t.around.0, t.around.1);
            }
            let mut there = vec![];
            place.standing(low, high, &mut there);
            there.sort_unstable();
            close.retain(|(p, s)| {
                let stays = apart(low, high, s.0, s.1) || there.binary_search(p).is_ok();
                if !stays {
                    let old = self.still.remove(p).and_then(|s| s.1);
                    self.drop_collider(old);
                }
                stays
            });
            // Only holes reach below the ground.
            if low.y < -0.1 {
                let at = |v: f64| (v / TILE).floor() as i32;
                for x in at(low.x)..=at(high.x) {
                    for z in at(low.z)..=at(high.z) {
                        let old = self.ground.remove(&(x, z));
                        self.drop_collider(old);
                    }
                }
            }
        }
    }

    fn lay_ground(&mut self, low: V3, high: V3, place: &impl Place) {
        if low.y > 0.3 {
            return;
        }
        let at = |v: f64| (v / TILE).floor() as i32;
        for x in at(low.x)..=at(high.x) {
            for z in at(low.z)..=at(high.z) {
                if self.ground.contains_key(&(x, z)) {
                    continue;
                }
                let step = TILE / FINE as f64;
                let height = |i: usize, j: usize| place.floor(x as f64 * TILE + i as f64 * step, z as f64 * TILE + j as f64 * step);
                let heights = Array2::from_fn(FINE + 1, FINE + 1, |j, i| height(i, j));
                let middle = Vector::new((x as f64 + 0.5) * TILE, 0.0, (z as f64 + 0.5) * TILE);
                let c = if heights.data().iter().all(|h| *h == 0.0) {
                    ColliderBuilder::cuboid(TILE / 2.0, 0.5, TILE / 2.0).translation(middle - Vector::Y * 0.5)
                } else {
                    ColliderBuilder::heightfield(heights, Vector::new(TILE, 1.0, TILE)).translation(middle)
                };
                let c = c.friction(GRIP).restitution(BOUNCE).collision_groups(groups(false));
                self.ground.insert((x, z), self.world.colliders.insert(c));
            }
        }
    }

    /// Brings the copy of one body up to date with what the game did to it.
    fn follow(&mut self, i: usize, b: &Body, place: &impl Place) {
        if !b.alive {
            if let Some(t) = self.twins[i].take() {
                self.world.remove_body(t.handle);
            }
            return;
        }
        let small = b.mass <= LIGHT;
        let fresh = self.twins[i].is_none();
        if fresh {
            let kind = if b.led { RigidBodyBuilder::kinematic_velocity_based() } else { RigidBodyBuilder::dynamic() };
            let mut r = kind.pose(spot(b.at, b.turn)).linvel(to(b.speed)).angvel(to(b.spin)).build();
            let a = r.activation_mut();
            a.normalized_linear_threshold = CALM / 0.1;
            a.time_until_sleep = REST;
            self.twins[i] = Some(Twin {
                handle: self.world.insert_body(r), parts: vec![], mass: 0.0, small, one: false, group: b.group, led: b.led, asleep: false, at: b.at, turn: b.turn,
                speed: b.speed, spin: b.spin, before: (b.at, b.speed, b.spin), around: (ZERO, ZERO), near: vec![], seen: false, thin: 1.0, fresh: true, checked: false, stays: (b.at, b.turn, 0),
            });
        }
        let mut t = self.twins[i].take().unwrap();
        let same = t.small == small && t.parts.len() == b.parts.len() && t.parts.iter().zip(&b.parts).all(|(o, p)| o.0 == *p && o.1 == place.stamp(*p));
        if !same {
            let mut old: BTreeMap<u32, (u32, Option<ColliderHandle>)> = t.parts.drain(..).map(|p| (p.0, (p.1, p.2))).collect();
            let (mut low, mut high) = (v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9));
            // A few parts that fill their space are one shape for the library. So is
            // everything in an arm or a leg.
            let one = self.as_one(b, place);
            for (k, &p) in b.parts.iter().enumerate() {
                let stamp = place.stamp(p);
                let (l, h) = place.around(p);
                (low, high) = (low.min(l), high.max(h));
                let kept = old.get(&p).filter(|o| o.0 == stamp && t.small == small && one.is_none() && !t.one).copied();
                let c = match kept {
                    Some(o) => {
                        old.remove(&p);
                        o.1
                    }
                    None => {
                        let c = match &one {
                            Some(shape) => (k == 0).then(|| shape.clone()),
                            None => {
                                let (pieces, shift) = place.shape(p);
                                match self.ready.remove(&p).filter(|r| !r.is_empty()) {
                                    Some(all) => joined(all, shift - b.middle),
                                    None => self.collider(pieces, shift - b.middle),
                                }
                            }
                        };
                        c.map(|c| {
                            let c = if b.parts.len() > MANY { c.friction(GRIP_BIG).friction_combine_rule(CoefficientCombineRule::Min) } else { c };
                            let c = c.collision_groups(groups(small)).user_data(i as u128 + 1)
                                .active_hooks(hooks_of(b, t.checked));
                            self.world.insert_collider(c, Some(t.handle))
                        })
                    }
                };
                t.parts.push((p, stamp, c));
            }
            for o in old.into_values() {
                self.drop_collider(o.1);
            }
            t.one = one.is_some();
            let s = high - low;
            t.thin = 0.5 * s.x.min(s.y).min(s.z);
            t.small = small;
        }
        t.fresh |= t.led && !b.led;
        let checked = t.fresh || self.inside.iter().any(|p| p.0 == i as u32 || p.1 == i as u32);
        if t.group != b.group || t.checked != checked {
            t.checked = checked;
            for c in t.parts.iter().filter_map(|p| p.2) {
                self.world.colliders[c].set_active_hooks(hooks_of(b, checked));
            }
            t.group = b.group;
        }
        let r = &mut self.world.bodies[t.handle];
        if t.mass != b.mass {
            let heavy = b.lightness().undo().0;
            let m = Matrix::from_cols(to(heavy[0]), to(heavy[1]), to(heavy[2]));
            r.set_additional_mass_properties(MassProperties::with_inertia_matrix(Vector::ZERO, b.mass, m), false);
            t.mass = b.mass;
        }
        if t.led != b.led {
            r.set_body_type(if b.led { RigidBodyType::KinematicVelocityBased } else { RigidBodyType::Dynamic }, false);
            t.led = b.led;
        }
        if t.at != b.at || t.turn != b.turn {
            r.set_position(spot(b.at, b.turn), false);
        }
        if t.speed != b.speed || t.spin != b.spin || b.led {
            r.set_linvel(to(b.speed), false);
            r.set_angvel(if b.led { Vector::ZERO } else { to(b.spin) }, false);
        }
        let asleep = b.asleep && !b.led;
        if asleep && (!t.asleep || fresh) {
            r.sleep();
        } else if !asleep && (t.asleep || fresh) {
            r.wake_up(true);
        }
        t.asleep = asleep;
        // Contacts of quick things are looked for further ahead. That is much cheaper
        // than following their way, which only really quick ones need.
        let way = if b.led || asleep { 0.0 } else { (b.speed.length() + b.spin.length() * b.reach) * self.world.integration_parameters.dt };
        r.set_soft_ccd_prediction(if way > 0.001 { way.min(QUICK) * 1.2 } else { 0.0 });
        self.quick |= b.speed.length() * self.world.integration_parameters.dt > QUICK && way > 0.0 && t.thin < 0.1;
        t.before = (b.at, b.speed, b.spin);
        self.twins[i] = Some(t);
    }

    /// Joints, with their muscles.
    fn tie(&mut self, l: &mut Loose) {
        let old = std::mem::take(&mut self.joints);
        for t in &l.ties {
            let (Some(a), Some(b)) = (&self.twins[t.a], &self.twins[t.b]) else { continue };
            let mut j = GenericJoint::new(JointAxesMask::LOCKED_SPHERICAL_AXES);
            let w = t.want;
            // The frames agree exactly when the muscle has what it wants.
            j.set_local_frame1(spot(t.at - l.bodies[t.a].middle, w)).set_local_frame2(spot(t.at - l.bodies[t.b].middle, Turn::NONE));
            j.set_contacts_enabled(true);
            for axis in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] {
                if t.strength > 0.0 {
                    j.set_motor(axis, 0.0, 0.0, 11.0 * 150.0, 150.0).set_motor_max_force(axis, t.strength);
                } else {
                    j.set_motor(axis, 0.0, 0.0, 0.0, 15.0);
                }
            }
            let h = match old.get(&(t.a, t.b)) {
                Some(&h) => {
                    if let Some(o) = self.world.impulse_joints.get_mut(h, false) {
                        o.data = j;
                    }
                    h
                }
                None => self.world.impulse_joints.insert(a.handle, b.handle, j, false),
            };
            self.joints.insert((t.a, t.b), h);
            // Bent too far: turn it back.
            let (ba, bb) = (&l.bodies[t.a], &l.bodies[t.b]);
            let (ua, ub) = (ba.table.of(V3::axis(1)), bb.table.of(V3::axis(1)));
            let bent = t.bend - ua.dot(ub);
            if bent > 0.0 && !(ba.asleep && bb.asleep) {
                let back = ub.cross(ua).unit() * (bent * 12.0).min(6.0);
                let stop = (back - (bb.spin - ba.spin)) * 0.45;
                if !ba.led {
                    l.bodies[t.a].spin -= stop;
                }
                if !l.bodies[t.b].led {
                    l.bodies[t.b].spin += stop;
                }
            }
        }
        for (k, h) in old {
            if !self.joints.contains_key(&k) {
                self.world.impulse_joints.remove(h, false);
            }
        }
    }

    pub fn step(&mut self, l: &mut Loose, place: &impl Place, gravity: f64, dt: f64) {
        l.thuds.clear();
        self.steps += 1;
        self.world.gravity = Vector::new(0.0, -gravity, 0.0);
        self.world.integration_parameters.dt = dt;
        self.twins.resize_with(l.bodies.len(), || None);
        self.look_again(l, place);
        // Air slows light flat things much more than heavy ones.
        let awake: Vec<usize> = (0..l.bodies.len()).filter(|&i| l.bodies[i].alive && !l.bodies[i].asleep && !l.bodies[i].led).collect();
        for &i in &awake {
            let b = &mut l.bodies[i];
            b.spin = b.spin * (1.0 - 0.4 * dt);
            let (v, front) = (b.speed.length(), 1.1 * b.reach * b.reach);
            b.speed = b.speed * (1.0 / (1.0 + 0.5 * AIR * front * v / b.mass * dt));
            if v > FASTEST {
                b.speed = b.speed * (FASTEST / v);
            }
        }
        // Who takes part: what moves, and what it could meet.
        let mut part: Vec<bool> = self.twins.iter().map(|t| t.is_some()).collect();
        for &i in &awake {
            part[i] = true;
            let b = &l.bodies[i];
            let t = self.twins[i].as_ref();
            let inside = t.is_some_and(|t| t.seen && !(b.low.x < t.around.0.x || b.low.y < t.around.0.y || b.low.z < t.around.0.z
                || b.high.x > t.around.1.x || b.high.y > t.around.1.y || b.high.z > t.around.1.z));
            if !inside || (self.steps + i) % LOOK == 0 {
                let e = 0.1 + b.speed.length() * dt * LOOK as f64;
                l.near(b.low - v3(e, e, e), b.high + v3(e, e, e)).into_iter().for_each(|n| part[n] = true);
            }
        }
        for t in &l.ties {
            (part[t.a], part[t.b]) = (l.bodies[t.a].alive, l.bodies[t.b].alive);
        }
        let all: Vec<usize> = (0..part.len()).filter(|&i| part[i]).collect();
        self.quick = false;
        // New shapes that keep their own parts, all at once.
        self.ready = shared_out(all.iter().map(|&i| (&l.bodies[i], &self.twins[i])).filter(|(b, _)| b.alive && (b.parts.len() == 1 || b.parts.len() > MANY)).flat_map(|(b, t)| {
            b.parts.iter().enumerate().filter(move |(k, p)| t.as_ref().and_then(|t| t.parts.get(*k)).is_none_or(|o| o.0 != **p || o.1 != place.stamp(**p)))
        }).map(|(_, &p)| (p, place.shape(p).0)));
        for &i in &all {
            // What lies still and was left alone needs no look every time.
            let b = &l.bodies[i];
            let same = self.twins[i].as_ref().is_some_and(|t| t.asleep && b.alive && b.asleep && !b.led && !t.led && t.at == b.at && t.parts.len() == b.parts.len());
            if same && (self.steps + i) % LOOK != 0 {
                continue;
            }
            self.follow(i, b, place);
        }
        let mut near: Vec<u32> = vec![];
        for &i in &awake {
            let b = &l.bodies[i];
            let mut t = self.twins[i].take().unwrap();
            let e = 0.02 + b.speed.length() * dt;
            let (low, high) = (b.low - v3(e, e, e), b.high + v3(e, e, e));
            if !t.seen || low.x < t.around.0.x || low.y < t.around.0.y || low.z < t.around.0.z || high.x > t.around.1.x || high.y > t.around.1.y || high.z > t.around.1.z {
                let m = 0.03 + b.speed.length() * 0.03;
                t.around = (low - v3(m, m, m), high + v3(m, m, m));
                t.near.clear();
                place.standing(t.around.0, t.around.1, &mut t.near);
                t.seen = true;
                self.lay_ground(t.around.0, t.around.1, place);
            }
            near.extend(&t.near);
            self.twins[i] = Some(t);
        }
        near.sort_unstable();
        near.dedup();
        self.stand(&near, place);
        self.tie(l);
        for t in &l.ties {
            for i in [t.a, t.b] {
                if let Some(w) = self.twins[i].as_ref().filter(|w| !w.led && w.spin != l.bodies[i].spin) {
                    self.world.bodies[w.handle].set_angvel(to(l.bodies[i].spin), false);
                }
            }
        }
        let mut kin: Vec<(u32, u32)> = vec![];
        if l.selves {
            for (n, t) in l.ties.iter().enumerate() {
                let mut add = |a: usize, b: usize| kin.push((a.min(b) as u32, a.max(b) as u32));
                add(t.a, t.b);
                l.ties[..n].iter().filter(|o| o.a == t.a).for_each(|o| add(o.b, t.b));
            }
            kin.sort_unstable();
        }
        self.world.integration_parameters.max_ccd_substeps = usize::from(self.quick);
        let hooks = Hooks { who: l.bodies.iter().map(|b| (b.group, b.led)).collect(), kin, selves: l.selves,
            fresh: self.twins.iter().map(|t| t.as_ref().is_some_and(|t| t.fresh)).collect(),
            inside: std::mem::take(&mut self.inside), looked: Mutex::default(), bumps: Mutex::default(),
        };
        self.world.step_with_events(&hooks, &());
        for ((i, j), points) in hooks.bumps.into_inner().unwrap() {
            self.bump(l, i as usize, j as usize, &points, dt);
        }
        let (seen, deep) = hooks.looked.into_inner().unwrap();
        self.inside = hooks.inside.into_iter().filter(|p| !seen.contains(p)).filter(|&(i, j)| {
            let (a, b) = (&l.bodies[i as usize], &l.bodies[j as usize]);
            a.alive && b.alive && !apart(a.low, a.high, b.low, b.high)
        }).collect();
        self.inside.extend(deep);
        for &i in &all {
            if let Some(t) = &mut self.twins[i] {
                t.fresh = false;
            }
        }
        self.report(l, place);
        // Shapes nobody uses any more.
        if self.steps % 500 == 0 {
            self.hulls.retain(|_, h| Arc::strong_count(&h.0) > 1);
        }
    }

    /// The one who is led pushes the other one aside, with the force of a leg.
    fn bump(&mut self, l: &mut Loose, led: usize, other: usize, points: &[(V3, f64, V3)], dt: f64) {
        let Some(t) = &self.twins[other] else { return };
        let touching: Vec<_> = points.iter().filter(|p| p.1 > 0.0).collect();
        let Some(share) = (!touching.is_empty()).then(|| 1.0 / touching.len() as f64) else { return };
        let (at, way) = touching.iter().fold((ZERO, ZERO), |s, p| (s.0 + p.0 * share, s.1 + p.2));
        let (way, deep) = (way.unit(), touching.iter().map(|p| p.1).fold(0.0, f64::max));
        let r = &mut self.world.bodies[t.handle];
        let a = &l.bodies[led];
        let closing = (a.speed + a.spin.cross(at - a.at) - from(r.velocity_at_point(to(at)))).dot(way);
        let wants = closing + (4.0 * deep).min(0.4);
        let heft = l.bodies[other].heft(at, way);
        let push = way * (heft * wants).clamp(0.0, SHOVES * dt);
        // Only a real shove wakes what lies still.
        if push != ZERO && (!r.is_sleeping() || closing > 0.3) {
            r.apply_impulse_at_point(to(push), to(at), true);
            let mass = l.bodies[other].mass;
            l.bodies[led].feel(at, push * -1.0, mass, heft, 0.0);
        }
    }

    /// Writes back where everything is now, and what hit what.
    fn report(&mut self, l: &mut Loose, place: &impl Place) {
        for i in 0..self.twins.len() {
            let Some(t) = &mut self.twins[i] else { continue };
            let r = &self.world.bodies[t.handle];
            let asleep = r.is_sleeping();
            if t.led || asleep && t.asleep {
                continue;
            }
            let (at, q) = (from(r.translation()), r.rotation());
            let turn = Turn { w: q.w, v: v3(q.x, q.y, q.z) };
            let (speed, spin) = if asleep { (ZERO, ZERO) } else { (from(r.linvel()), from(r.angvel())) };
            l.bodies[i].moved(at, turn, speed, spin, asleep);
            let old = t.stays;
            let turned = (turn.v - old.1.v).length().min((turn.v + old.1.v).length()) * 2.0 * l.bodies[i].reach;
            let here = (at - old.0).length() < PLACE && turned < PLACE;
            t.stays = if here && !asleep { (old.0, old.1, old.2 + 1) } else { (at, turn, 0) };
            if (t.stays.2 > TREMBLES) != (old.2 > TREMBLES) {
                let calm = if t.stays.2 > TREMBLES { 20.0 * CALM } else { CALM };
                self.world.bodies[t.handle].activation_mut().normalized_linear_threshold = calm / 0.1;
            }
            (t.at, t.turn, t.speed, t.spin, t.asleep) = (at, turn, speed, spin, asleep);
            // Whatever happens, nothing ends up under the ground.
            let floor = place.floor(at.x, at.z).min(0.0);
            if at.y < floor - 0.03 {
                // A limb comes up bit by bit: at once it would tear at its joint and
                // throw the whole body into the air.
                let b = &mut l.bodies[i];
                b.at.y = if b.group != 0 { at.y + 0.008 } else { floor + 0.01 };
                b.speed.y = b.speed.y.max(0.0);
            }
        }
        let who = |h: ColliderHandle| (self.world.colliders[h].user_data as usize).checked_sub(1);
        let quick = |i: Option<usize>, at: V3| i.and_then(|i| self.twins[i].as_ref()).map_or(ZERO, |t| t.before.1 + t.before.2.cross(at - t.before.0));
        let small = self.world.integration_parameters.num_solver_iterations as f64;
        for pair in self.world.contact_pairs() {
            let (a, b) = (who(pair.collider1), who(pair.collider2));
            let active = |i: Option<usize>| i.and_then(|i| self.twins[i].as_ref()).is_some_and(|t| !t.led && !t.asleep);
            if !active(a) && !active(b) || !pair.has_any_active_contact() {
                continue;
            }
            for m in pair.solver_manifolds().iter().filter(|m| !m.data.solver_contacts.is_empty()) {
                let n = from(m.data.normal);
                let touch: Vec<V3> = m.data.solver_contacts.iter().map(|c| {
                    let (p, q) = m.data.solver_contact_world_points(c, &self.world.bodies);
                    (from(p) + from(q)) * 0.5
                }).collect();
                // The library keeps the push of the last of its small steps only.
                let total: f64 = m.points.iter().map(|p| p.data.impulse).sum::<f64>() * small;
                // Looked at ahead of time, or really there?
                let close = m.data.solver_contacts.iter().any(|c| c.dist < 0.0005);
                let middle = touch.iter().fold(ZERO, |s, p| s + *p) * (1.0 / touch.len() as f64);
                if total <= 0.0 && !close {
                    continue;
                }
                let closing = touch.iter().map(|&p| (quick(a, p) - quick(b, p)).dot(n)).fold(0.0, f64::max);
                for (me, sign) in [(a, -1.0), (b, 1.0)] {
                    let Some(i) = me else { continue };
                    if l.bodies[i].led {
                        // A blow is over before that last small step: then it is what
                        // the other one lost of its movement.
                        let other = if i + 1 == a.map_or(0, |a| a + 1) { b } else { a };
                        let lost = other.filter(|&o| closing > BLOW && !l.bodies[o].led).map(|o| {
                            let t = self.twins[o].as_ref().unwrap();
                            (l.bodies[o].speed - t.before.1).dot(n).abs() * l.bodies[o].mass
                        });
                        let push = n * (lost.unwrap_or(total) * sign);
                        // Only what it brought along itself is a blow.
                        let comes = touch.iter().map(|&p| quick(other, p).dot(n) * sign).fold(0.0, f64::max).min(closing);
                        let (mass, heft) = other.map_or((0.0, 0.0), |o| (l.bodies[o].mass, l.bodies[o].heft(middle, n)));
                        l.bodies[i].feel(middle, push, mass, heft, if comes > BLOW { comes } else { 0.0 });
                    } else if closing > BLOW && active(me) {
                        l.thuds.push(Thud { body: i, at: middle, speed: closing });
                    }
                }
            }
        }
    }
}

/// Only people have parts that pass through each other.
fn hooks_of(b: &Body, checked: bool) -> ActiveHooks {
    let all = if b.group != 0 { ActiveHooks::FILTER_CONTACT_PAIRS | ActiveHooks::MODIFY_SOLVER_CONTACTS } else { ActiveHooks::empty() };
    if checked { all | ActiveHooks::MODIFY_SOLVER_CONTACTS } else { all }
}

fn groups(small: bool) -> InteractionGroups {
    if small {
        InteractionGroups::new(SMALL, LARGE, InteractionTestMode::And)
    } else {
        InteractionGroups::new(LARGE, SMALL | LARGE, InteractionTestMode::And)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mechanics::loose::{Tie, Weight};

    /// Parts, how many of them stand still, how often each was cut, depth of a pit.
    struct Yard(Vec<Vec<Piece>>, usize, Vec<u32>, f64);

    impl Place for Yard {
        fn standing(&self, low: V3, high: V3, out: &mut Vec<u32>) {
            out.extend((0..self.1 as u32).filter(|&p| !apart(low, high, self.around(p).0, self.around(p).1)));
        }
        fn shape(&self, part: u32) -> (&[Piece], V3) {
            (&self.0[part as usize], ZERO)
        }
        fn around(&self, part: u32) -> (V3, V3) {
            let far = v3(1e9, 1e9, 1e9);
            self.0[part as usize].iter().fold((far, -far), |b, p| (b.0.min(p.low), b.1.max(p.high)))
        }
        fn stamp(&self, part: u32) -> u32 {
            self.2[part as usize]
        }
        fn floor(&self, x: f64, z: f64) -> f64 {
            if x.abs() < 1.0 && z.abs() < 1.0 { -self.3 } else { 0.0 }
        }
    }

    fn block(l: V3, h: V3) -> Vec<Piece> {
        vec![Piece::new(Shape::cuboid(l, h))]
    }

    fn yard(parts: Vec<Vec<Piece>>, still: usize) -> Yard {
        let n = parts.len();
        Yard(parts, still, vec![0; n], 0.0)
    }

    fn all(y: &Yard) -> Loose {
        let mut l = Loose::default();
        for p in y.1..y.0.len() {
            l.add(Body::new(vec![p as u32], Weight::of(&y.0[p], ZERO, 1800.0), y));
        }
        l
    }

    fn run(r: &mut Rigid, l: &mut Loose, y: &Yard, seconds: f64) {
        for _ in 0..(seconds / STEP) as usize {
            r.step(l, y, 9.81, STEP);
        }
    }

    fn bricks(n: usize) -> Yard {
        yard((0..n).map(|i| block(v3(-0.125, 0.066 * i as f64, -0.06), v3(0.125, 0.066 * i as f64 + 0.065, 0.06))).collect(), 0)
    }

    /// A tower of twenty bricks stands, comes to rest and does not sink together.
    #[test]
    fn a_tower_of_bricks_stands() {
        let y = bricks(20);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        run(&mut r, &mut l, &y, 4.0);
        let top = l.bodies[19].at;
        assert!(l.moving() == 0 && top.y > 1.24 && top.x.abs() + top.z.abs() < 0.02, "{top:?} {} moving", l.moving());
    }

    /// The same fall gives exactly the same end, to the last digit.
    #[test]
    fn the_same_fall_ends_the_same() {
        let end = || {
            let y = bricks(12);
            let (mut r, mut l) = (Rigid::default(), all(&y));
            l.bodies[3].push(v3(0.1, 0.23, 0.0), v3(4.0, 0.0, 1.0));
            run(&mut r, &mut l, &y, 2.0);
            l.bodies.iter().map(|b| (b.at, b.turn)).collect::<Vec<_>>()
        };
        assert_eq!(end(), end());
    }

    /// A brick lies on a table; when the table is taken away, it falls.
    #[test]
    fn a_brick_falls_when_its_table_goes() {
        let mut y = yard(vec![block(v3(-1.0, 0.7, -1.0), v3(1.0, 0.75, 1.0)), block(v3(0.0, 1.0, 0.0), v3(0.25, 1.065, 0.12))], 1);
        y.2 = vec![0, 0];
        let (mut r, mut l) = (Rigid::default(), all(&y));
        run(&mut r, &mut l, &y, 2.0);
        assert!(l.bodies[0].asleep && (l.bodies[0].at.y - 0.7825).abs() < 0.004, "{:?}", l.bodies[0].at);
        // Cut in two with a gap where the brick lies.
        y.0[0] = vec![Piece::new(Shape::cuboid(v3(-1.0, 0.7, -1.0), v3(-0.4, 0.75, 1.0))), Piece::new(Shape::cuboid(v3(0.6, 0.7, -1.0), v3(1.0, 0.75, 1.0)))];
        y.2[0] += 1;
        l.scenery_changed(v3(-1.0, 0.7, -1.0), v3(1.0, 0.75, 1.0));
        l.wake_near(v3(-1.0, 0.7, -1.0), v3(1.0, 0.76, 1.0));
        run(&mut r, &mut l, &y, 2.0);
        assert!(l.bodies[0].asleep && (l.bodies[0].at.y - 0.0325).abs() < 0.004, "{:?}", l.bodies[0].at);
    }

    /// Neither a hard throw nor a slow fall goes through a metal sheet of less than
    /// a millimetre.
    #[test]
    fn thin_sheets_stop_things() {
        for (speed, high) in [(1.0, 0.03), (4.0, 0.03), (7.0, 0.002), (30.0, 0.03)] {
            let y = yard(vec![block(v3(-1.0, 0.7, -1.0), v3(1.0, 0.7008, 1.0)), block(v3(0.0, 1.5, 0.0), v3(0.1, 1.5 + high, 0.1))], 1);
            let (mut r, mut l) = (Rigid::default(), all(&y));
            l.bodies[0].speed = v3(0.0, -speed, 0.0);
            let mut low = 9.0f64;
            for _ in 0..500 {
                r.step(&mut l, &y, 9.81, STEP);
                low = low.min(l.bodies[0].at.y);
            }
            assert!(low > 0.7, "{speed} m/s, {high} m: {low}");
        }
    }

    /// A box falls into a hole that was dug under it.
    #[test]
    fn a_box_falls_into_a_hole_in_the_ground() {
        let mut y = yard(vec![block(v3(-0.1, 0.0, -0.1), v3(0.1, 0.2, 0.1))], 0);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        run(&mut r, &mut l, &y, 1.0);
        y.3 = 0.6;
        l.scenery_changed(v3(-1.0, -0.6, -1.0), v3(1.0, 0.1, 1.0));
        l.bodies[0].wake();
        run(&mut r, &mut l, &y, 2.0);
        assert!((l.bodies[0].at.y + 0.5).abs() < 0.01, "{:?}", l.bodies[0].at);
    }

    /// Somebody led by muscles is not pushed aside, but feels the whole weight.
    #[test]
    fn what_is_led_feels_the_weight_on_it() {
        let y = yard(vec![block(v3(-0.3, 0.5, -0.3), v3(0.3, 0.6, 0.3)), block(v3(-0.1, 0.601, -0.1), v3(0.1, 0.701, 0.1))], 0);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        (l.bodies[0].led, l.bodies[0].asleep) = (true, true);
        run(&mut r, &mut l, &y, 0.3);
        l.bodies[0].nudge = ZERO;
        run(&mut r, &mut l, &y, 0.2);
        // 7.2 kg for 0.2 seconds.
        let n = l.bodies[0].nudge;
        assert!((n.y + 7.2 * 9.81 * 0.2).abs() < 2.2 && (l.bodies[0].at.y - 0.55).abs() < 1e-6, "{n:?} {:?}", l.bodies[0].at);
    }

    /// A box that drops on somebody gives a knock as hard as its fall was.
    #[test]
    fn what_is_led_feels_a_knock() {
        let y = yard(vec![block(v3(-0.3, 0.5, -0.3), v3(0.3, 0.6, 0.3)), block(v3(-0.1, 1.1, -0.1), v3(0.1, 1.2, 0.1))], 0);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        (l.bodies[0].led, l.bodies[0].asleep) = (true, true);
        run(&mut r, &mut l, &y, 0.5);
        // 7.2 kg after half a metre, against one and a half times what it lands on.
        let (k, own) = (l.bodies[0].knock, 1.5 * l.bodies[0].mass);
        let most = 0.5 * 7.2 * own / (7.2 + own) * 3.13 * 3.13;
        assert!(k > 0.6 * most && k < 1.1 * most, "{k} {most}");
    }

    /// A lump of a quarter of a ton that somebody runs into at four metres a second does
    /// them no harm; the same lump falling on them from three metres does.
    #[test]
    fn running_into_something_heavy_is_no_blow() {
        let y = yard(vec![block(v3(-0.3, 0.5, -0.3), v3(0.3, 1.1, 0.3)), block(v3(-0.25, 0.0, 1.0), v3(0.25, 0.5, 1.5)), block(v3(-0.25, 4.1, -0.25), v3(0.25, 4.6, 0.25))], 0);
        let blow = |runs: f64, gone: usize| {
            let (mut r, mut l) = (Rigid::default(), all(&y));
            (l.bodies[0].led, l.bodies[0].asleep, l.bodies[gone].alive) = (true, true, false);
            (1..3).for_each(|i| l.bodies[i].mass = 250.0);
            for _ in 0..125 {
                let b = &mut l.bodies[0];
                let (to, turn) = (b.at + v3(0.0, 0.0, runs * STEP), b.turn);
                b.lead(to, turn, STEP);
                r.step(&mut l, &y, 9.81, STEP);
            }
            l.bodies[0].knock
        };
        let (ran, fell) = (blow(4.0, 2), blow(0.0, 1));
        assert!(ran < 15.0 && fell > 500.0, "{ran} {fell}");
    }

    /// What falls hard is reported with the speed of its blow.
    #[test]
    fn a_fall_reports_how_hard_it_was() {
        let y = yard(vec![block(v3(-0.1, 1.0, -0.1), v3(0.1, 1.2, 0.1))], 0);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        let mut hardest = 0.0f64;
        for _ in 0..200 {
            r.step(&mut l, &y, 9.81, STEP);
            hardest = l.thuds.iter().map(|t| t.speed).fold(hardest, f64::max);
        }
        assert!((hardest - 4.43).abs() < 0.2, "{hardest}");
    }

    /// A joint with a muscle holds a rod up that would fall over without it.
    #[test]
    fn a_muscle_holds_a_rod_up() {
        let y = yard(vec![block(v3(-0.25, 0.0, -0.25), v3(0.25, 0.3, 0.25)), block(v3(-0.05, 0.31, -0.05), v3(0.05, 0.9, 0.05)), block(v3(-0.05, 0.92, -0.05), v3(0.05, 1.4, 0.05))], 0);
        let end = |strength: f64| {
            let (mut r, mut l) = (Rigid::default(), all(&y));
            l.selves = true;
            l.bodies.iter_mut().for_each(|b| b.group = 1);
            l.bodies[2].spin = v3(2.5, 0.0, 0.0);
            let mut gap = 0.0f64;
            for _ in 0..500 {
                let tie = |a, b, high| Tie { a, b, at: v3(0.0, high, 0.0), bend: -0.9, want: Turn::NONE, strength };
                l.ties = vec![tie(0, 1, 0.305), tie(1, 2, 0.91)];
                r.step(&mut l, &y, 9.81, STEP);
                let at = v3(0.0, 0.91, 0.0);
                gap = gap.max((l.bodies[1].to_world(at) - l.bodies[2].to_world(at)).length());
            }
            (l.bodies[2].at.y, gap)
        };
        let (held, fell) = (end(150.0), end(0.0));
        assert!(held.0 > 1.1 && fell.0 < 0.8 && held.1.max(fell.1) < 0.02, "{held:?} {fell:?}");
    }

    /// Something that appears inside somebody, like a weapon let go in a tight arm, drops
    /// out without a blow; the next thing that lands on them is felt again.
    #[test]
    fn what_appears_inside_something_slips_out() {
        let y = yard(vec![block(v3(-0.2, 0.3, -0.2), v3(0.2, 0.8, 0.2)), block(v3(0.14, 0.4, -0.1), v3(0.4, 0.5, 0.1)), block(v3(-0.1, 1.6, -0.1), v3(0.1, 1.8, 0.1))], 0);
        let (mut r, mut l) = (Rigid::default(), all(&y));
        (l.bodies[0].led, l.bodies[0].asleep) = (true, true);
        let (mut early, mut late, mut quick) = (0.0f64, 0.0f64, 0.0f64);
        for n in 0..100 {
            r.step(&mut l, &y, 9.81, STEP);
            let felt = std::mem::take(&mut l.bodies[0].knock);
            if n < 30 {
                early = early.max(felt);
                quick = quick.max(v3(l.bodies[1].speed.x, 0.0, l.bodies[1].speed.z).length());
            } else {
                late = late.max(felt);
            }
        }
        assert!(early == 0.0 && quick < 0.5 && l.bodies[1].at.y < 0.2 && late > 20.0, "{early} {quick} {late} {:?}", l.bodies[1].at);
    }
}
