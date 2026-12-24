//! Scratch measurements of a tug that jams against the Meridian. Delete this
//! file before landing, and turn `battery` into a fast permanent test.
//!
//! `cargo test --release -p server <name> -- --ignored --nocapture` runs
//! `headless` (launch, W, then S), `count_stuck` (3,000 random poses and
//! sticks; `OLD=1` runs the former solver), `cost` (the time `fly_ships`
//! takes) and `homing` (a pilot who flies at the berth's marker).
#![allow(unused_imports, dead_code)]
use super::docking::Dock;
use super::flight::*;
use super::test_support::*;
use super::*;
use crate::game::field::Rng;
use crate::protocol::{DockPhase, Seat, Vec3};
use glam::{DQuat, DVec3};

fn show(w: &World, p: PlayerId) -> String {
    let s = ship(w, p);
    let berth = w.mothership.berth(s.tug).0;
    let d = old::depth_in_meridian(s, &w.mothership);
    let nose = s.orientation * DVec3::NEG_Z;
    format!(
        "pos {:.1} off-berth {:.1} ({:.1} m) v {:.2} depth {:.3} at {:.1} slack {:.1} nose {:.2} {:?}",
        s.position,
        s.position - berth,
        (s.position - berth).length(),
        s.velocity.length(),
        d.map_or(0.0, |d| d.0),
        d.map_or(DVec3::ZERO, |d| d.1),
        s.hull_slack,
        nose,
        dock_phase(w, p)
    )
}

#[test]
#[ignore]
fn headless() {
    for tug in [0, 1] {
        for yaw in [-60.0f64, -30.0, -10.0, 0.0, 10.0, 30.0, 60.0] {
            for pitch in [-40.0f64, -15.0, 0.0, 15.0, 40.0] {
                let mut w = world();
                w.add_player(P1);
                if tug == 1 {
                    let o = other_tug(&w, P1);
                    w.take_seat(P1, o, Seat::Pilot);
                }
                let facing = ship(&w, P1).orientation;
                w.launch(P1);
                steps(&mut w, 8.0);
                let gaze = facing * DQuat::from_euler(glam::EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
                let fwd = gaze * DVec3::NEG_Z;
                w.set_input(P1, aimed(fwd, fwd));
                steps(&mut w, 3.5);
                let out = show(&w, P1);
                w.set_input(P1, aimed(-fwd, fwd));
                let caught = step_until(&mut w, 15.0, |w| dock_phase(w, P1) == DockPhase::Berthing);
                if !caught || true {
                    println!(
                        "tug {tug} yaw {yaw} pitch {pitch}: caught {caught}\n     out {out}\n     end {}",
                        show(&w, P1)
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Saved {
    x: DVec3,
    v: DVec3,
    q: DQuat,
    slack: f64,
    thrust: DVec3,
    aim: DVec3,
    boost: bool,
    drift: Option<DVec3>,
}
pub fn save(s: &Ship) -> Saved {
    Saved {
        x: s.position,
        v: s.velocity,
        q: s.orientation,
        slack: s.hull_slack,
        thrust: s.thrust,
        aim: s.aim,
        boost: s.boost,
        drift: s.drift,
    }
}
pub fn load_(s: &mut Ship, k: Saved) {
    s.position = k.x;
    s.velocity = k.v;
    s.orientation = k.q;
    s.hull_slack = k.slack;
    s.thrust = k.thrust;
    s.aim = k.aim;
    s.boost = k.boost;
    s.drift = k.drift;
    s.dock = Dock::Free;
}

pub fn tick(w: &mut World) {
    w.work_berths(DT);
    w.fly_ships(DT);
}

pub fn worst(w: &World, p: PlayerId) -> f64 {
    let s = ship(w, p);
    least(&w.mothership, s.position, s.orientation, 3.0)
}
pub fn sphere(n: usize) -> Vec<DVec3> {
    (0..n)
        .map(|k| {
            let z = 2.0 * (k as f64 + 0.5) / n as f64 - 1.0;
            let phi = k as f64 * 2.399_963;
            let s = (1.0 - z * z).sqrt();
            DVec3::new(s * phi.cos(), s * phi.sin(), z)
        })
        .collect()
}
const TOL: f64 = 0.005;
/// The best share of the thrust along which the hull is free to move half a metre.
pub fn free_along(w: &World, p: PlayerId) -> f64 {
    let s = ship(w, p);
    let now = worst(w, p).min(0.0);
    let t = s.thrust.normalize_or_zero();
    let mut best: f64 = -1.0;
    for d in sphere(300) {
        if d.dot(t) <= best {
            continue;
        }
        let ok = [0.1, 0.2, 0.35, 0.5]
            .iter()
            .all(|&m| least(&w.mothership, s.position + d * m, s.orientation, 0.1) >= now - TOL);
        if ok {
            best = d.dot(t);
        }
    }
    best
}
/// The contacts of the hull, and the best share of the thrust along a direction no contact stops.
pub fn linear(w: &World, p: PlayerId) -> (f64, Vec<(f64, DVec3, DVec3)>) {
    let s = ship(w, p);
    let t = s.thrust.normalize_or_zero();
    let mut c = Vec::new();
    for q in HULL_PROBES.iter() {
        let at = s.position + s.orientation * *q;
        let (gap, n) = w.mothership.hull_clearance(at);
        if gap < 0.004 {
            c.push((gap, n, *q));
        }
    }
    let best = sphere(3000)
        .into_iter()
        .filter(|d| c.iter().all(|(_, n, _)| n.dot(*d) >= 0.0))
        .map(|d| d.dot(t))
        .fold(-1.0, f64::max);
    (best, c)
}
pub fn unit(rng: &mut Rng) -> DVec3 {
    loop {
        let mut a = || rng.next_u64() as f64 / u64::MAX as f64 * 2.0 - 1.0;
        let v = DVec3::new(a(), a(), a());
        if v.length() < 1.0 && v.length() > 0.05 {
            return v.normalize();
        }
    }
}
pub fn share(rng: &mut Rng) -> f64 {
    rng.next_u64() as f64 / u64::MAX as f64
}

/// How far each of the six thrusts (looking along `gaze`) and each of six turns takes the tug in `secs`.
pub fn escapes(w: &mut World, p: PlayerId, gaze: DQuat, secs: f64) -> Vec<f64> {
    let keep = save(ship(w, p));
    let mut out = Vec::new();
    let fwd = gaze * DVec3::NEG_Z;
    let mut tries: Vec<(DVec3, DVec3)> = [DVec3::NEG_Z, DVec3::Z, DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y]
        .iter()
        .map(|d| (gaze * *d, fwd))
        .collect();
    for d in [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z] {
        tries.push((d, d));
    }
    for (thrust, aim) in tries {
        load_(ship_mut(w, p), keep);
        ship_mut(w, p).assist = true;
        let (t, a) = (thrust, aim);
        ship_mut(w, p).boost = false;
        ship_mut(w, p).thrust = t;
        ship_mut(w, p).aim = a;
        let mut gone: f64 = 0.0;
        for _ in 0..(secs / DT) as usize {
            tick(w);
            if ship(w, p).held() {
                gone = 99.0;
                break;
            }
            gone = gone.max(ship(w, p).position.distance(keep.x));
        }
        out.push(gone);
    }
    load_(ship_mut(w, p), keep);
    out
}

pub struct Tally {
    pub runs: usize,
    pub berthed: usize,
    pub away: usize,
    pub resting: usize,
    pub frozen: usize,
    pub trapped: usize,
    pub deepest: f64,
    pub energy: usize,
}

pub fn battery(seed: u64, n: usize, verbose: bool) -> Tally {
    let mut w = world();
    w.add_player(P1);
    let mut rng = Rng::new(seed);
    let mut t = Tally { runs: 0, berthed: 0, away: 0, resting: 0, frozen: 0, trapped: 0, deepest: 0.0, energy: 0 };
    let zone = DVec3::new(0.0, -62.0, 55.0);
    for run in 0..n {
        let launch = run % 3 == 0;
        ship_mut(&mut w, P1).propellant = ship::PROPELLANT_CAPACITY;
        ship_mut(&mut w, P1).assist = run % 5 != 4;
        let gaze;
        if launch {
            ship_mut(&mut w, P1).dock = Dock::Docked;
            w.carry_docked_ships();
            assert!(w.launch(P1));
            ship_mut(&mut w, P1).assist = run % 5 != 4;
            let secs = share(&mut rng) * 12.0;
            for _ in 0..(secs / DT) as usize {
                tick(&mut w);
            }
            let facing = ship(&w, P1).orientation;
            gaze = look_rotation(unit(&mut rng), facing).unwrap();
        } else {
            fly_out(&mut w, P1);
            loop {
                let u = unit(&mut rng) * share(&mut rng).cbrt();
                let x = zone + u * DVec3::new(35.0, 45.0, 45.0);
                let q = look_rotation(unit(&mut rng), DQuat::IDENTITY).unwrap();
                let s = ship_mut(&mut w, P1);
                s.position = x;
                s.orientation = q;
                s.hull_slack = 0.0;
                s.drift = None;
                if worst(&w, P1) > 0.0 {
                    break;
                }
            }
            let to = (DVec3::new(
                share(&mut rng) * 20.0 - 10.0,
                -45.0 - 25.0 * share(&mut rng),
                30.0 + 50.0 * share(&mut rng),
            ) - ship(&w, P1).position)
                .normalize_or_zero();
            let speed = share(&mut rng) * 40.0;
            ship_mut(&mut w, P1).velocity = to * speed;
            gaze = if share(&mut rng) < 0.5 {
                ship(&w, P1).orientation
            } else {
                look_rotation(if share(&mut rng) < 0.5 { to } else { unit(&mut rng) }, DQuat::IDENTITY).unwrap()
            };
        }
        let fwd = gaze * DVec3::NEG_Z;
        let axes = [DVec3::NEG_Z, DVec3::NEG_Z, DVec3::Z, DVec3::Z, DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y];
        let mut stick = axes[(share(&mut rng) * 7.999) as usize];
        if share(&mut rng) < 0.3 {
            stick = (stick + axes[(share(&mut rng) * 7.999) as usize]).normalize_or(stick);
        }
        let mut c = aimed(gaze * stick, fwd);
        c.boost = share(&mut rng) < 0.2;
        w.set_input(P1, c);
        let mut then = DVec3::ZERO;
        t.runs += 1;
        let mut held = false;
        let start = save(ship(&w, P1));
        for k in 0..600 {
            let v0 = ship(&w, P1).velocity;
            tick(&mut w);
            let s = ship(&w, P1);
            if s.held() {
                held = true;
                break;
            }
            let most = v0.length() + 30.0 * 3.0 * 1.7 * DT + 1e-6;
            if s.velocity.length() > most {
                t.energy += 1;
            }
            if k == 540 {
                then = s.position;
            }
            t.deepest = t.deepest.max(-worst(&w, P1) - s.hull_slack);
        }
        if held {
            t.berthed += 1;
            println!("BERTH {seed}/{run} launch {launch} stick {stick:.1} start {:.1} v {:.1}", start.x, start.v);
            continue;
        }
        let s = ship(&w, P1);
        let moved = s.position.distance(then);
        if moved > 0.5 || worst(&w, P1) > 0.3 {
            t.away += 1;
            continue;
        }
        t.resting += 1;
        let free = free_along(&w, P1);
        let e = escapes(&mut w, P1, gaze, 4.0);
        let best = e.iter().copied().fold(0.0, f64::max);
        if free > 0.25 {
            t.frozen += 1;
        }
        if best < 3.0 {
            t.trapped += 1;
        }
        if verbose && (free > 0.25 || best < 3.0) {
            println!(
                "run {run} launch {launch} stick {stick} free {free:.2} esc {:?} worst {:.3}\n   start {:.1} v {:.1} nose {:.2}\n   {}",
                e.iter().map(|x| (x * 10.0).round() / 10.0).collect::<Vec<_>>(),
                worst(&w, P1),
                start.x,
                start.v,
                start.q * DVec3::NEG_Z,
                show(&w, P1)
            );
            let (l, c) = linear(&w, P1);
            if std::env::var("TRACE").is_ok() {
                for _ in 0..8 {
                    let x = ship(&w, P1).position;
                    tick(&mut w);
                    let s = ship(&w, P1);
                    println!("      dx {:.4} v {:.3} worst {:.4}", s.position - x, s.velocity, worst(&w, P1));
                }
            }
            println!(
                "   linear {l:.2} thrust {:.2} contacts {}",
                ship(&w, P1).thrust.normalize_or_zero(),
                c.iter().map(|(g, n, q)| format!("[{g:.3} n {n:.2} q {q:.1}]")).collect::<String>()
            );
        }
    }
    t
}

#[test]
#[ignore]
fn count_stuck() {
    OLD.store(std::env::var("OLD").is_ok(), std::sync::atomic::Ordering::Relaxed);
    let t0 = std::time::Instant::now();
    let all: Vec<Tally> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..4).map(|i| sc.spawn(move || battery(100 + i, 750, true))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let sum = |f: fn(&Tally) -> usize| all.iter().map(f).sum::<usize>();
    println!(
        "runs {} berthed {} away {} resting {} frozen {} trapped {} deepest {:.3} energy {} in {:?}",
        sum(|t| t.runs),
        sum(|t| t.berthed),
        sum(|t| t.away),
        sum(|t| t.resting),
        sum(|t| t.frozen),
        sum(|t| t.trapped),
        all.iter().map(|t| t.deepest).fold(0.0, f64::max),
        sum(|t| t.energy),
        t0.elapsed()
    );
}

pub static OLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub mod old {
    use super::super::Mothership;
    use super::super::flight::*;
    use super::super::impacts::Strike;
    use super::super::ship::Ship;
    use super::*;
    use crate::protocol::Obstacle;
    const SWEEP_STEP: f64 = 1.0;
    const MAX_PUSHES: usize = 4;
    const CONTACT_SLOP: f64 = 0.01;
    /// Moves `ship` for a tick near the Meridian, turning it to `turned` on the
    /// way. The move and the turn go together in steps that carry no part of the
    /// hull further than SWEEP_STEP, so neither can swing the tug through a thin
    /// part. A step that would leave the tug deeper in the hull than it was is
    /// undone. If the turn was what wedged the tug, say with its tail against the
    /// bay's wall, the tug flies on without turning until its tail is clear. If
    /// not, the step ends the tick's movement. A tug's `hull_slack` lasts until
    /// it's clear of the hull.
    pub fn move_past_meridian(ship: &mut Ship, turned: Option<DQuat>, ms: &Mothership, dt: f64) {
        let from = ship.orientation;
        let mut turned = turned;
        let travel = ship.velocity.length() * dt + turned.map_or(0.0, |to| from.angle_between(to)) * HULL_REACH;
        let steps = (travel / SWEEP_STEP).ceil().max(1.0);
        let mut depth = depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| (depth - ship.hull_slack).max(0.0));
        for step in 1..=steps as usize {
            let before = (ship.position, ship.orientation, ship.velocity);
            let struck = ship.strikes.hardest();
            ship.position += ship.velocity * (dt / steps);
            if let Some(to) = turned {
                ship.orientation = from.slerp(to, step as f64 / steps).normalize();
            }
            let mut left = push_out_of_meridian(ship, ms);
            if left > depth + CONTACT_SLOP && turned.take().is_some() {
                (ship.position, ship.orientation, ship.velocity) = before;
                ship.strikes.set_hardest(struck); // the turn never happened, nor what it struck
                ship.position += ship.velocity * (dt / steps);
                left = push_out_of_meridian(ship, ms);
            }
            if left > depth + CONTACT_SLOP {
                let wedged = depth_in_meridian(ship, ms);
                (ship.position, ship.orientation) = (before.0, before.1);
                let lost = ms.velocity - ship.velocity;
                if let (Some(push), Some((_, at))) = (lost.try_normalize(), wedged) {
                    let (speed, impulse) = (lost.length(), lost.length() * ship.mass());
                    ship.strike(Strike { with: Obstacle::Meridian, other: None, at, push, speed, impulse });
                }
                ship.velocity = ms.velocity;
                break;
            }
            depth = left;
        }
        if ship.hull_slack > 0.0 && depth_in_meridian(ship, ms).is_none() {
            ship.hull_slack = 0.0;
        }
    }

    /// Pushes `ship`'s hull out of the Meridian's, down to its slack, and removes
    /// most of its speed into it (relative to the Meridian, which moves when it
    /// burns). Returns how much deeper than its slack the hull still is, m: 0
    /// unless the tug is wedged between two parts.
    fn push_out_of_meridian(ship: &mut Ship, ms: &Mothership) -> f64 {
        for _ in 0..MAX_PUSHES {
            let Some((depth, at)) = depth_in_meridian(ship, ms) else { return 0.0 };
            let depth = depth - ship.hull_slack;
            if depth <= 0.0 {
                return 0.0;
            }
            let out = ms.hull_clearance(at).1;
            ship.position += out * depth;
            bounce(ship, Obstacle::Meridian, None, at + out * depth, out, ms.velocity);
        }
        depth_in_meridian(ship, ms).map_or(0.0, |(depth, _)| (depth - ship.hull_slack).max(0.0))
    }

    /// How deep `ship`'s hull is in the Meridian's at the deepest of its probes,
    /// and where that probe is. `None`: clear.
    pub fn depth_in_meridian(ship: &Ship, ms: &Mothership) -> Option<(f64, DVec3)> {
        let mut deepest: Option<(f64, DVec3)> = None;
        for probe in HULL_PROBES.iter() {
            let point = ship.position + ship.orientation * *probe;
            let depth = -ms.clearance(point);
            if depth > deepest.map_or(0.0, |(d, _)| d) {
                deepest = Some((depth, point));
            }
        }
        deepest
    }
}

/// The least clearance over the hull's surface, sampled every half metre. Independent of the solver.
pub fn least(ms: &Mothership, x: DVec3, q: DQuat, floor: f64) -> f64 {
    static PATCHES: std::sync::LazyLock<Vec<(DVec3, f64, Vec<DVec3>)>> = std::sync::LazyLock::new(|| {
        let mut out: std::collections::BTreeMap<[i32; 3], Vec<DVec3>> = Default::default();
        let n = (HULL_BOX_HALF * 2.0 / 0.5).ceil();
        for i in 0..=n.x as i32 {
            for j in 0..=n.y as i32 {
                for k in 0..=n.z as i32 {
                    if i == 0 || j == 0 || k == 0 || i == n.x as i32 || j == n.y as i32 || k == n.z as i32 {
                        let t = DVec3::new(i as f64, j as f64, k as f64) / n;
                        out.entry([i / 6, j / 6, k / 6])
                            .or_default()
                            .push(HULL_BOX_CENTRE + (t * 2.0 - 1.0) * HULL_BOX_HALF);
                    }
                }
            }
        }
        out.into_values()
            .map(|v| {
                let c = v.iter().sum::<DVec3>() / v.len() as f64;
                let r = v.iter().map(|p| p.distance(c)).fold(0.0, f64::max);
                (c, r, v)
            })
            .collect()
    });
    let mut least = floor;
    for (c, r, v) in PATCHES.iter() {
        if ms.clearance(x + q * *c) - r * 1.2 > least {
            continue;
        }
        for p in v {
            least = least.min(ms.clearance(x + q * *p));
        }
    }
    least
}

#[test]
#[ignore]
fn cost() {
    for old in [true, false, true, false] {
        OLD.store(old, std::sync::atomic::Ordering::Relaxed);
        let mut w = world();
        two_solo_tugs(&mut w);
        let mut rng = Rng::new(5);
        let zone = DVec3::new(0.0, -62.0, 55.0);
        for boost in [false, true] {
            let mut times = Vec::new();
            for run in 0..150 {
                for p in [P1, P2] {
                    let side = if p == P1 { 20.0 } else { -20.0 };
                    loop {
                        let x = zone + unit(&mut rng) * DVec3::new(60.0, 60.0, 60.0) + DVec3::Z * side;
                        let q = look_rotation(unit(&mut rng), DQuat::IDENTITY).unwrap();
                        let s = ship_mut(&mut w, p);
                        s.dock = Dock::Free;
                        s.position = x;
                        s.orientation = q;
                        s.velocity = DVec3::ZERO;
                        s.propellant = 18.0;
                        if worst(&w, p) > 0.0 {
                            break;
                        }
                    }
                    let to = (zone + unit(&mut rng) * 15.0 - ship(&w, p).position).normalize();
                    let mut c = aimed(to, to);
                    c.boost = boost;
                    w.set_input(p, c);
                }
                for _ in 0..150 {
                    let t = std::time::Instant::now();
                    w.fly_ships(DT);
                    times.push(t.elapsed().as_secs_f64() * 1e6);
                    let (c, n) = (
                        contact::CALLS.swap(0, std::sync::atomic::Ordering::Relaxed),
                        contact::POINTS.swap(0, std::sync::atomic::Ordering::Relaxed),
                    );
                    if *times.last().unwrap() > 150.0 && !old && run % 5 == 0 {
                        println!("   {:.0} µs calls {c} points {n}", times.last().unwrap());
                    }
                }
                let _ = run;
            }
            times.sort_by(f64::total_cmp);
            let at = |q: f64| times[(times.len() as f64 * q) as usize];
            println!(
                "old {old} boost {boost}: mean {:.1} p50 {:.1} p90 {:.1} p99 {:.1} p999 {:.1} max {:.1} µs",
                times.iter().sum::<f64>() / times.len() as f64,
                at(0.5),
                at(0.9),
                at(0.99),
                at(0.999),
                times.last().unwrap()
            );
        }
    }
}

#[test]
#[ignore]
fn homing() {
    for old in [true, false] {
        OLD.store(old, std::sync::atomic::Ordering::Relaxed);
        let mut w = world();
        w.add_player(P1);
        let mut rng = Rng::new(77);
        let (mut caught, mut stalled, mut n) = (0, Vec::new(), 0);
        let mut times = Vec::new();
        for run in 0..600 {
            let (tug, berth) = (ship(&w, P1).tug, w.mothership.berth(ship(&w, P1).tug).0);
            let _ = tug;
            fly_out(&mut w, P1);
            let zone = w.mothership.dock_centre();
            let mut d = unit(&mut rng);
            if d.y > 0.2 {
                d.y = -d.y;
            }
            let x = zone + d * (100.0 + 200.0 * share(&mut rng));
            {
                let s = ship_mut(&mut w, P1);
                s.position = x;
                s.velocity = DVec3::ZERO;
                s.propellant = 18.0;
                s.hull_slack = 0.0;
                s.assist = true;
                s.orientation = look_rotation(zone - x, DQuat::IDENTITY).unwrap();
            }
            if worst(&w, P1) < 0.5 {
                continue;
            }
            n += 1;
            let mut got = false;
            for k in 0..(60 * 30) {
                let s = ship(&w, P1);
                let alongside = dock_phase(&w, P1) != DockPhase::Out;
                let at = s.position;
                let target = if alongside { berth } else { zone };
                let to = target - at;
                let want = ((berth - at).length() / 2.0 - 2.0).clamp(3.5, 50.0);
                let gaze = to.normalize_or(DVec3::Y);
                // The pilot reacts five times a second.
                if k % 6 == 0 {
                    let c = if s.velocity.dot(gaze) < want { aimed(gaze, gaze) } else { aimed(DVec3::ZERO, gaze) };
                    w.set_input(P1, c);
                }
                tick(&mut w);
                if ship(&w, P1).held() {
                    got = true;
                    times.push(k as f64 / 30.0);
                    break;
                }
            }
            if got {
                caught += 1;
            } else {
                let s = ship(&w, P1);
                stalled.push((s.position - berth).length());
                {
                    let (b, q) = w.mothership.berth(s.tug);
                    let local = q.inverse() * (s.position - b);
                    let nose = q.inverse() * (s.orientation * DVec3::NEG_Z);
                    let up = q.inverse() * (s.orientation * DVec3::Y);
                    let hull = (s.orientation.inverse() * (b - s.position) - HULL_BOX_CENTRE);
                    let gap = (hull - hull.clamp(-HULL_BOX_HALF, HULL_BOX_HALF)).length();
                    println!(
                        "STALL old {old} lane [{:.1} side, {:.1} lift, {:.1} out] nose {:.2} up {:.2} hull-to-berth {gap:.1} v {:.2}",
                        local.x,
                        local.y,
                        -local.z,
                        nose,
                        up,
                        s.velocity.length()
                    );
                }
                if stalled.len() < 0 {
                    println!("old {old} run {run} from {:.0}: {}\n    {:?}", x, show(&w, P1), linear(&w, P1));
                }
            }
        }
        stalled.sort_by(f64::total_cmp);
        times.sort_by(f64::total_cmp);
        println!(
            "HOME old {old}: {n} flights, caught {caught} (median {:.1} s), stalled {} at {:.0?}",
            times[times.len() / 2],
            stalled.len(),
            stalled
        );
    }
}
