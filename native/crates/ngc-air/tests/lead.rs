//! (sim5, goal 4) The AI pilot's gun lead on `Scale::Real`: pilot.js's lead (`tof = r / speed`, the target's motion
//! over it, `0.5 * 9 * tof^2` of drop: on Real with the M56's muzzle velocity, scale1) against the round's own
//! fire-control solution (`rounds::aim`, what `pilot::Gun::ball` now selects). Each shot is an M56 fired along the
//! lead from a shooter at 200 m/s, flown on its real ballistics (`rounds::step`) against a target flying straight at
//! constant speed; the miss is the closest approach. No war, no dice: the aim alone (the war's 0.006 rad muzzle
//! dispersion and the pilot's firing cone come on top of it in a war).
use ngc_air::rounds::{self, Ball, spec};
use ngc_core::three::Vector3;

fn miss(dir: Vector3, from: Vector3, vel: Vector3, tp: Vector3, tv: Vector3) -> f64 {
    let s = spec(Ball::M56);
    let mut p = from;
    let mut v = rounds::launch(s, dir, vel);
    let mut t = 0.0;
    let mut best = f64::INFINITY;
    let dt = 1.0 / 240.0;
    while t < 3.0 {
        let p0 = p;
        rounds::step(s, &mut p, &mut v, &mut t, dt);
        // the closest approach on this sub-step's segment to the target's place at its middle
        let q = tp.add_scaled_vector(tv, t - dt / 2.0);
        let seg = p.sub(p0);
        let k = (q.sub(p0).dot(seg) / seg.length_sq().max(1e-12)).clamp(0.0, 1.0);
        best = best.min(p0.add_scaled_vector(seg, k).distance_to(q));
    }
    best
}

#[test]
fn the_real_lead_hits_where_the_source_lead_misses() {
    let s = spec(Ball::M56);
    let from = Vector3::new(0.0, 1500.0, 0.0);
    let vel = Vector3::new(0.0, 0.0, -200.0);
    let (mut n, mut old_hits, mut new_hits, mut old_sum, mut new_sum) = (0, 0, 0, 0.0, 0.0);
    let mut rows = Vec::new();
    for r in [150.0, 250.0, 380.0] {
        let (mut ro, mut rn, mut k) = (0.0f64, 0.0f64, 0);
        for off_deg in [0.0, 10.0, 20.0] {
            for (tvx, tvy) in [(0.0, 0.0), (60.0, 0.0), (120.0, 0.0), (80.0, 40.0), (-100.0, -30.0)] {
                let off = f64::to_radians(off_deg);
                let tp = from.add(Vector3::new(r * off.sin(), 0.0, -r * off.cos()));
                let tv = Vector3::new(tvx, tvy, -190.0);
                // pilot.js's lead (with the M56's speed: scale1's AirWar::add_escort)
                let tof = r / s.mv;
                let mut av = tp.add_scaled_vector(tv, tof).sub(from);
                av.y += 0.5 * 9.0 * tof * tof;
                let old = miss(av.normalize(), from, vel, tp, tv);
                let (dir, _) = rounds::aim(s, from, vel, tp, tv).unwrap();
                let new = miss(dir, from, vel, tp, tv);
                n += 1;
                k += 1;
                old_sum += old;
                new_sum += new;
                ro += old;
                rn += new;
                if old < 3.0 {
                    old_hits += 1;
                }
                if new < 3.0 {
                    new_hits += 1;
                }
            }
        }
        rows.push(format!("| {r:.0} m | {:.2} m | {:.2} m |", ro / k as f64, rn / k as f64));
    }
    println!("| range | pilot.js's lead: mean miss | the round's own: mean miss |\n|---|---|---|");
    for r in &rows {
        println!("{r}");
    }
    println!(
        "{n} shots: within 3 m (a fighter's hit sphere): pilot.js's lead {old_hits}, the round's own {new_hits}; mean \
         miss {:.2} m -> {:.2} m",
        old_sum / n as f64,
        new_sum / n as f64
    );
    assert!(new_sum < old_sum);
    assert!(new_hits >= old_hits);
    assert!(new_sum / (n as f64) < 0.5, "the solution misses by {} m on average", new_sum / n as f64);
}
