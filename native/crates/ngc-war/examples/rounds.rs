//! The rounds' bench (scale1, findings/native-scale.md): proof without a player that `Scale::Real` flies every round
//! the aircraft and the war's guns fire on its published figures, and what that does to an AI gunner.
//!
//! `cargo run --release -j 4 -p ngc-war --example rounds` (a few seconds). Prints markdown:
//! 1. **The board**: each real round fired flat at a board at its stated ranges: the time of flight, the drop below
//!    the bore line and the speed left, its maximum range on the level, its lifetime and tracer burnout, beside the
//!    published figures; and the source profile's rounds (speed, life, reach) for comparison.
//! 2. **An AI gunner against a crossing target**: the CH-46's door gunner (rotary.js `doorGuns`: its aim, its error,
//!    its cadence) firing from a hover 40 m above a target crossing at 30 m/s (a RW-3 WASP's 2.2 m hit sphere) at
//!    three ranges, on the source rules (100 m/s, life 1.6 s, the JS's lead and error) and on the real ones (the
//!    M33 at 887 m/s, the fire-control solution, the error without its range term). Both through the war's own
//!    `updateProj` (`War::update_proj`: the flight, the hit test, the damage), over open sea.
use ngc_air::rounds::{self, Ball, REAL, Scale, spec};
use ngc_core::dice::Dice;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_war::islands::IslandHooks;
use ngc_war::tick::{HitT, TickHooks};
use ngc_war::war::{Player, Unit, War, WarFx};
use ngc_war::zone::SimZone;

/// Open sea everywhere: no ground war, no ships, nobody to hurt.
struct Sea;
impl IslandHooks for Sea {
    fn terrain_h(&self, _: f64, _: f64) -> f64 {
        -30.0
    }
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, _: &str, _: u8) -> (f64, f64, bool) {
        unreachable!()
    }
    fn struct_angle(&self, _: usize) -> f64 {
        0.0
    }
    fn on_owner(&mut self, _: &War, _: usize, _: u8) {}
    fn reset_domain(&mut self, _: &mut War, _: &mut dyn Dice, _: &str) {}
    fn make_ship(&mut self, _: &mut War, _: &mut dyn Dice, _: &str, _: u8, _: f64, _: f64, _: f64) -> u64 {
        unreachable!()
    }
}
impl TickHooks for Sea {
    fn seg_hit(&mut self, _: &mut War, _: usize, _: Vector3, _: &mut dyn Dice) -> bool {
        false
    }
    fn gw_blast(&mut self, _: &War, _: f64, _: f64, _: f64, _: f64, _: f64, _: u8, _: &mut dyn Dice) {}
    fn deck_y(&mut self, _: &War, _: f64, _: f64, _: u8) -> f64 {
        -1e9
    }
    fn ship_at(&mut self, _: &War, _: f64, _: f64) -> Option<u64> {
        None
    }
    fn ship_hit(&mut self, _: &War, _: u64, _: f64, _: &mut dyn Dice) {}
    fn is_water(&self, _: f64, _: f64) -> bool {
        true
    }
    fn hurt_player(&mut self, _: f64, _: &str, _: Option<Vector3>, _: Option<Vector3>, _: Option<&str>) {}
}

fn board() {
    println!("### 1. The board (Scale::Real, sea-level standard atmosphere, fired flat)\n");
    println!(
        "| round | MV m/s | 100 m | 300 m | 600 m | 1,000 m | max effective | max range on the level (published) | life | tracer out |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for s in REAL.iter().filter(|s| s.ball != Ball::Mk82) {
        let cell = |r: f64| match rounds::fly(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default(), r) {
            Some((t, at)) => {
                // the speed left there
                let mut p = Vector3::default();
                let mut v = rounds::launch(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default());
                let mut tt = 0.0;
                rounds::step(s, &mut p, &mut v, &mut tt, t);
                format!("{:.2} s, drop {:.1} m, {:.0} m/s", t, -at.y, v.length())
            }
            None => "short".into(),
        };
        let (mr, el) = max_range(s);
        println!(
            "| {} | {:.0} | {} | {} | {} | {} | {} | {:.0} m at {:.0} deg ({:.0} m) | {:.1} s | {} |",
            s.name,
            s.motor.map_or(s.mv, |m| m.exit),
            cell(100.0),
            cell(300.0),
            cell(600.0),
            cell(1000.0),
            if s.effective > 0.0 { format!("{:.0} m: {}", s.effective, cell(s.effective)) } else { "-".into() },
            mr,
            el.to_degrees(),
            s.max_range,
            rounds::life(s.ball),
            rounds::tracer_time(s.ball).map_or("-".into(), |t| format!("{:.2} s ({:.0} m)", t, s.tracer.unwrap())),
        );
    }
    let f = spec(Ball::Ffar);
    let m = f.motor.unwrap();
    let mut p = Vector3::default();
    let mut v = rounds::launch(f, Vector3::new(1.0, 0.0, 0.0), Vector3::default());
    let mut t = 0.0;
    rounds::step(f, &mut p, &mut v, &mut t, m.burn);
    println!(
        "\nThe FFAR at burnout ({:.2} s): {:.0} m/s at {:.0} m (TM 43-0001-30: 599 m/s at 445 m, burn 1.55-1.69 s).",
        m.burn,
        v.length(),
        p.x
    );
    let mk = spec(Ball::Mk82);
    for (alt, kt) in [(150.0, 450.0), (900.0, 450.0)] {
        let vx = kt * 0.514_444;
        let g = |_: f64, _: f64| 0.0;
        let hit = rounds::ccip(mk, Vector3::new(0.0, alt, 0.0), Vector3::new(vx, 0.0, 0.0), &g).unwrap();
        let tof = (2.0 * alt / rounds::G0).sqrt();
        println!(
            "The Mk 82 released level at {alt:.0} m and {kt:.0} kt: lands {:.0} m ahead after {:.1} s (vacuum, g {:.5}; the source profile's g 9: {:.0} m, and its 12 s life ends a release above {:.0} m at this speed in the air).",
            hit.x,
            tof,
            rounds::G0,
            vx * (2.0 * alt / 9.0).sqrt(),
            0.5 * 9.0 * 144.0
        );
    }
    println!(
        "\nThe source profile (war.js `shoot` and `updateProj`): door gun 75 m/s x 1.8 s = 135 m (g 2.2); rockets 105 m/s x 3 s = 315 m (g 1.2); jet cannon 520 m/s x 1.3 s = 676 m (g 9); CH-46 door guns 100 m/s x 1.6 s = 160 m; squads 90 m/s x 1.6 s = 144 m; VADS 150 m/s to 150 m; plain AA guns' tracer 140 m/s x 0.6 s = 84 m, flak 90 m/s fused at the aim point to 150 m.\n"
    );
}

fn max_range(s: &rounds::RoundSpec) -> (f64, f64) {
    let mut best = (0.0, 0.0);
    let mut a = 0.02_f64;
    while a < 0.95 {
        let mut p = Vector3::default();
        let mut v = rounds::launch(s, Vector3::new(a.cos(), a.sin(), 0.0), Vector3::default());
        let mut t = 0.0;
        let r = loop {
            let p0 = p;
            rounds::step(s, &mut p, &mut v, &mut t, 0.02);
            if p.y < 0.0 && t > 0.05 {
                break p0.x + (p.x - p0.x) * p0.y / (p0.y - p.y);
            }
        };
        if r > best.0 {
            best = (r, a);
        }
        a += 0.01;
    }
    best
}

/// One gunner against one crossing target for `secs`: (rounds fired, rounds that hit).
fn gunner(scale: Scale, range: f64, secs: f64, seed: u32) -> (u32, u32) {
    let zone = SimZone::new();
    let mut w = War::on_islands(&zone.pads, [None, None, None]);
    w.tun.scale = scale;
    w.units.push(Unit { id: 7, ty: "gunship".into(), side: 2, hp: 1e12, hp_max: 1e12, r: 2.2, ..Default::default() });
    let mut d = Mulberry32::new(seed);
    let mut h = Sea;
    let pl = Player::default();
    let dt = 1.0 / 60.0;
    let gun = Vector3::new(0.0, 100.0, 0.0);
    let (mut fired, mut hits) = (0u32, 0u32);
    let mut gc = 0.0;
    let s = spec(Ball::M33);
    let mut t = 0.0;
    while t < secs {
        // the target: 60 m up, `range` out, crossing at 30 m/s back and forth over +-150 m
        let ph = (t * 30.0) % 600.0;
        let (z, vz) = if ph < 300.0 { (ph - 150.0, 30.0) } else { (450.0 - ph, -30.0) };
        let tp = Vector3::new(range, 60.0, z);
        let tv = Vector3::new(0.0, 0.0, vz);
        {
            let u = w.unit_mut(7).unwrap();
            u.p = tp;
            u.v = tv;
        }
        gc -= dt;
        let dd = tp.distance_to(gun);
        // (made to fire at every range: the source gunner opens inside 150 m, the real one inside 915 m)
        if gc <= 0.0 {
            gc = 0.14;
            // rotary.js doorGuns: the lead (t = d/100, the target's own x/z motion, aim 0.8 m up), the error
            let tt = dd / 100.0;
            let mut v =
                Vector3::new(tp.x + tv.x * tt - gun.x, tp.y + 0.8 - gun.y, tp.z + tv.z * tt - gun.z).normalize();
            let e = if scale.real() { 0.03 } else { 0.03 + dd / 5000.0 };
            if scale.real()
                && let Some((dir, _)) =
                    rounds::aim(s, gun, Vector3::default(), Vector3::new(tp.x, tp.y + 0.8, tp.z), tv)
            {
                v = dir;
            }
            let sp = if scale.real() { s.mv } else { 100.0 };
            let r = |d: &mut Mulberry32| ngc_core::dice::rnd(d, -e, Some(e));
            let vv = Vector3::new((v.x + r(&mut d)) * sp, (v.y + r(&mut d)) * sp, (v.z + r(&mut d)) * sp);
            let p = gun.add_scaled_vector(v, 1.9);
            if scale.real() {
                w.shoot_ball("b", 1, p, vv, Ball::M33);
            } else {
                w.shoot("b", 1, p.x, p.y, p.z, vv.x, vv.y, vv.z, 1.6);
            }
            fired += 1;
        }
        w.fx.clear();
        w.update_proj(dt, &pl, &mut h, &mut d);
        hits += w.fx.iter().filter(|f| matches!(f, WarFx::Hit { target: HitT::Unit(7), .. })).count() as u32;
        t += dt;
    }
    (fired, hits)
}

fn duel() {
    println!("### 2. The CH-46's door gunner against a crossing WASP (2.2 m), 40 m above it, 30 m/s across\n");
    println!(
        "The source gunner opens fire inside 150 m (rotary.js); here he is made to fire at every range to show what his rounds do there. 120 s of fire a cell (0.14 s a round), seeds 1-3.\n"
    );
    println!("| range | source: fired, hit, rate | real: fired, hit, rate | real: time of flight |");
    println!("|---|---|---|---|");
    for r in [120.0, 400.0, 800.0] {
        let (mut fs, mut hs, mut fr, mut hr) = (0, 0, 0, 0);
        for seed in 1..=3 {
            let (f, h) = gunner(Scale::Source, r, 120.0, seed);
            fs += f;
            hs += h;
            let (f, h) = gunner(Scale::Real, r, 120.0, seed);
            fr += f;
            hr += h;
        }
        let tof = rounds::fly(spec(Ball::M33), Vector3::new(1.0, 0.0, 0.0), Vector3::default(), r).unwrap().0;
        println!(
            "| {r:.0} m | {fs}, {hs}, {:.1} % | {fr}, {hr}, {:.1} % | {tof:.2} s (source: {:.2} s, or never past 160 m) |",
            100.0 * hs as f64 / fs as f64,
            100.0 * hr as f64 / fr as f64,
            r / 100.0
        );
    }
    println!();
}

fn main() {
    board();
    duel();
}
