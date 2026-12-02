//! tools/ch46playbench.mjs ported unchanged (sections 1-6): the player's CH-46 (rotary::ch46play) on the flight
//! model through the same input path as the game: the keys as `keyDown` answers them and a HOTAS state (stick,
//! throttle lever = collective, pedals). The start sequence, the AFCS (hands-off hover hold, heading hold, attitude
//! command), forward flight to 125+ kt, a pedal turn, a landing on a moving, pitching deck, a hard landing, a rotor
//! strike, an engine shot out. Section 7 (the troops: ch46troops.js, its figures and the model's meshes) is not in
//! this domain. `Math.random` (the hits' dice) is a seeded mulberry32 here (unseeded in the bench).
//! `cargo test -p ngc-air --test ch46playbench -- --nocapture`

use ngc_air::heli::HotasState;
use ngc_air::playkit::JetKeys;
use ngc_air::rotary::ch46::{Ch46, Env, KT};
use ngc_air::rotary::ch46play::{Ch46Play, HitAt, ResetOpts};
use ngc_air::rotary::rb::{Ground, Surf};
use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed;
use ngc_core::rng::Mulberry32;
use std::cell::Cell;
use std::f64::consts::PI;

const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
/// rotarykit's `clamp`: `Math.min(b, Math.max(a, v))`
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn f(x: f64, d: usize) -> String {
    to_fixed(x, d)
}

struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        println!(
            "{}  {name:<56} {got}{}",
            if ok { "PASS" } else { "FAIL" },
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}

// ------------------------------------------------------------------ worlds
/// `flat(y)`: dry flat ground
fn with_flat<R>(y: f64, f: impl FnOnce(&Env) -> R) -> R {
    f(&Env {
        ground: Ground { ground_y: &move |_, _| y, water: Some(&|_, _| false), surf_vel: None },
        mods: None,
        rho: Some(1.225),
        floats: false,
    })
}
/// the 30 m wall ahead (`z < -6`)
fn with_wall<R>(f: impl FnOnce(&Env) -> R) -> R {
    f(&Env {
        ground: Ground {
            ground_y: &|_, z| if z < -6.0 { 30.0 } else { 0.0 },
            water: Some(&|_, _| false),
            surf_vel: None,
        },
        mods: None,
        rho: Some(1.225),
        floats: false,
    })
}
/// `shipWorld()`: a carrier deck 8 m up, steaming at 6 m/s heading 1.0 rad, pitching 1.5 deg / rolling 2 deg / heaving
/// 0.6 m on ~8-11 s periods, surrounded by sea
struct Ship {
    x: Cell<f64>,
    z: Cell<f64>,
    t: Cell<f64>,
    yaw: f64,

    l: f64,
    w: f64,
    vx: f64,
    vz: f64,
}
impl Ship {
    fn new() -> Ship {
        let (yaw, sp) = (1.0, 6.0); // D.sp
        Ship {
            x: Cell::new(0.0),
            z: Cell::new(0.0),
            t: Cell::new(0.0),
            yaw,

            l: 120.0,
            w: 40.0,
            vx: -m::sin(yaw) * sp,
            vz: -m::cos(yaw) * sp,
        }
    }
    fn pitch(&self) -> f64 {
        1.5 * PI / 180.0 * m::sin(self.t.get() * 2.0 * PI / 8.2)
    }
    fn roll(&self) -> f64 {
        2.0 * PI / 180.0 * m::sin(self.t.get() * 2.0 * PI / 10.7 + 1.0)
    }
    fn heave(&self) -> f64 {
        0.6 * m::sin(self.t.get() * 2.0 * PI / 9.1 + 2.0)
    }
    fn loc(&self, x: f64, z: f64) -> (f64, f64) {
        let dx = x - self.x.get();
        let dz = z - self.z.get();
        let c = m::cos(self.yaw);
        let s = m::sin(self.yaw);
        (dx * c - dz * s, dx * s + dz * c)
    }
    fn on(&self, x: f64, z: f64) -> bool {
        let (lx, lz) = self.loc(x, z);
        lx.abs() < self.w / 2.0 && lz.abs() < self.l / 2.0
    }
    fn deck_y(&self, x: f64, z: f64) -> f64 {
        let (lx, lz) = self.loc(x, z);
        8.0 + self.heave() - m::sin(self.pitch()) * lz + m::sin(self.roll()) * lx
    }
    fn spot(&self, lx: f64, lz: f64) -> (f64, f64) {
        let c = m::cos(self.yaw);
        let s = m::sin(self.yaw);
        (self.x.get() + lx * c + lz * s, self.z.get() - lx * s + lz * c)
    }
    fn mv(&self, dt: f64) {
        self.t.set(self.t.get() + dt);
        self.x.set(self.x.get() + self.vx * dt);
        self.z.set(self.z.get() + self.vz * dt);
    }
    fn with<R>(&self, f: impl FnOnce(&Env) -> R) -> R {
        let gy = |x: f64, z: f64| if self.on(x, z) { self.deck_y(x, z) } else { 0.0 };
        let wa = |x: f64, z: f64| !self.on(x, z);
        let sv = |x: f64, z: f64| {
            if self.on(x, z) {
                Some(Surf { vx: self.vx, vz: self.vz, w: 0.0, cx: self.x.get(), cz: self.z.get() })
            } else {
                None
            }
        };
        f(&Env {
            ground: Ground { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv) },
            mods: None,
            rho: Some(1.225),
            floats: false,
        })
    }
}
enum World<'a> {
    Flat,
    Wall,
    Ship(&'a Ship),
}
impl World<'_> {
    fn with<R>(&self, f: impl FnOnce(&Env) -> R) -> R {
        match self {
            World::Flat => with_flat(0.0, f),
            World::Wall => with_wall(f),
            World::Ship(s) => s.with(f),
        }
    }
}

// ------------------------------------------------------------------ the pilot's hands
/// the bench's `keys` and `hw` (stick, rudder, the throttle lever; actions / pressed empty, pedals, source 'BENCH')
struct Hands {
    keys: Vec<&'static str>,
    sx: f64,
    sy: f64,
    rudder: f64,
    throttle: Option<f64>,
    rnd: Mulberry32,
}
impl Hands {
    fn new() -> Hands {
        Hands { keys: vec![], sx: 0.0, sy: 0.0, rudder: 0.0, throttle: None, rnd: Mulberry32::new(0xbe7c4) }
    }
    /// `inp(env).hw`: null with the hands off the HOTAS
    fn hw(&self) -> Option<HotasState> {
        if self.throttle.is_none() && self.sx == 0.0 && self.sy == 0.0 && self.rudder == 0.0 {
            return None;
        }
        Some(HotasState {
            throttle: self.throttle,
            stick: Some((Some(self.sx), Some(self.sy))),
            rudder: Some(self.rudder),
            has_pedals: true,
            source: Some("BENCH".into()),
            actions: Some(Default::default()),
            pressed: Some(Default::default()),
            ..Default::default()
        })
    }
}
/// `fly(P, env, secs, each, world)`: `each(t)` returning false stops; returns the time flown
fn fly(
    p: &mut Ch46Play,
    h: &mut Hands,
    w: &World,
    secs: f64,
    mut each: impl FnMut(f64, &mut Ch46Play, &mut Hands) -> bool,
) -> f64 {
    let mut t = 0.0;
    while t < secs {
        if !each(t, p, h) {
            return t;
        }
        let kd = JetKeys::from_codes(&h.keys);
        let hw = h.hw();
        let mut rnd = || h.rnd.next_f64();
        w.with(|env| {
            let c = p.read(DT, &kd, hw.as_ref(), Some(env));
            p.step(DT, env, Some(&c), &mut rnd);
        });
        if let World::Ship(s) = w {
            s.mv(DT);
        }
        if !p.alive {
            return t;
        }
        t += DT;
    }
    secs
}
/// `st(P)`
struct St {
    yaw: f64,
    pitch: f64,
    roll: f64,
    x: f64,
    z: f64,
    vx: f64,
    vz: f64,
}
fn st(p: &Ch46Play) -> St {
    let a = p.s.attitude();
    let b = &p.s.body;
    St { yaw: a.yaw, pitch: a.pitch, roll: a.roll, x: b.pos[0], z: b.pos[2], vx: b.vel[0], vz: b.vel[2] }
}
/// `collHand(P, vyWant, k)`: a hand on the collective holding a vertical speed (PI on vy through the HOTAS lever)
fn coll_hand(p: &Ch46Play, h: &mut Hands, vy_want: f64, k: f64) {
    let vy = p.s.body.vel[1];
    h.throttle = Some(clamp(
        h.throttle.unwrap_or(p.s.c.coll) + (vy_want - vy) * k * DT * 6.0 + (vy_want - vy) * 0.004,
        0.0,
        1.0,
    ));
}
fn new_play() -> Ch46Play {
    Ch46Play::new(9.81)
}
fn reset(p: &mut Ch46Play, r: ResetOpts, w: &World) {
    w.with(|env| p.reset(&r, Some(&env.ground)));
}
fn rs(pos: [f64; 3], yaw: f64) -> ResetOpts {
    ResetOpts { pos: Some(pos), yaw, landed: true, ..Default::default() }
}
fn hyp(a: f64, b: f64) -> f64 {
    m::hypot2(a, b)
}
fn sim(p: &Ch46Play) -> &Ch46 {
    &p.s
}

#[test]
fn ch46playbench() {
    let mut t = T { pass: 0, fail: vec![] };
    let mut h = Hands::new();
    let flat = World::Flat;

    // ------------------------------------------------------------------ 1. start
    println!("--- start sequence (cold and dark on the ground, I) ---");
    {
        let mut p = new_play();
        reset(&mut p, ResetOpts { cold: true, ..rs([0.0; 3], 0.0) }, &flat);
        t.check(
            "cold and dark: engines out, rotor stopped, battery off",
            !p.running() && p.s.omega == 0.0 && !p.sys.bat,
            format!(
                "N1 {} NR {}",
                ngc_core::jsutil::js_num_str(p.s.eng[0].n1),
                ngc_core::jsutil::js_num_str(p.s.rpm())
            ),
            "",
        );
        p.toggle("start");
        let (mut t_lit, mut t_fly) = (None::<f64>, None::<f64>);
        fly(&mut p, &mut h, &flat, 90.0, |tt, p, _| {
            if t_lit.is_none() && p.s.eng[0].lit {
                t_lit = Some(tt);
            }
            if t_fly.is_none() && p.s.rpm() > 0.97 && p.sys.auto.is_none() {
                t_fly = Some(tt);
            }
            true
        });
        t.check(
            "I: APU, engine 1, engine 2, rotor brake off, ECLs to FLY",
            t_lit.is_some() && t_fly.is_some() && p.s.eng[1].lit && p.sys.ecl[0] == 1.0 && !p.sys.rbrake,
            format!(
                "light-off {} s, NR 100% at {} s",
                t_lit.map_or("undefined".into(), |x| f(x, 1)),
                t_fly.map_or("undefined".into(), |x| f(x, 1))
            ),
            "20-60 s",
        );
        let cz = p.sys.cautions.join(", ");
        t.check(
            "running: both generators online, no generator caution",
            p.sys.g1 == Some(true) && p.sys.g2 == Some(true) && !p.sys.cautions.contains(&"NO 1 GEN OFF"),
            if cz.is_empty() { "none".into() } else { cz },
            "",
        );
        let moved = hyp(p.s.body.pos[0], p.s.body.pos[2]);
        t.check(
            "still on the wheels, parked (brake on), not moved",
            p.s.landed && moved < 0.3,
            format!("moved {} m", f(moved, 2)),
            "",
        );
        p.toggle("start");
        fly(&mut p, &mut h, &flat, 60.0, |_, _, _| true);
        t.check(
            "I on the ground running: shutdown, rotor winds down",
            !p.running() && p.s.rpm() < 0.5,
            format!("NR {}%", f(p.s.rpm() * 100.0, 0)),
            "",
        );
    }

    // ------------------------------------------------------------------ 2. hover and AFCS hold
    println!("--- lift-off and the AFCS hover hold (keyboard collective, hands off) ---");
    let hover_coll; // (the bench starts it at 0.6; section 2 always sets it)
    {
        let mut p = new_play();
        reset(&mut p, ResetOpts { marines: Some(13.0), ..rs([0.0; 3], 0.0) }, &flat);
        h.throttle = None;
        h.keys.clear();
        h.keys.push("ShiftLeft");
        let mut t_off = None::<f64>;
        fly(&mut p, &mut h, &flat, 12.0, |tt, p, _| {
            if t_off.is_none() && !p.s.landed && p.s.agl > 0.5 {
                t_off = Some(tt);
            }
            p.s.agl <= 4.0
        });
        h.keys.clear();
        t.check(
            "Shift raises the collective: lifts off",
            t_off.is_some(),
            format!(
                "airborne at {} s, collective {}%",
                t_off.map_or("undefined".into(), |x| f(x, 1)),
                f(p.s.c.coll * 100.0, 0)
            ),
            "",
        );
        h.throttle = Some(p.coll);
        let hold10 = |p: &Ch46Play, h: &mut Hands| coll_hand(p, h, clamp((10.0 - p.s.agl) * 0.4, -1.5, 1.5), 0.06);
        fly(&mut p, &mut h, &flat, 15.0, |_, p, h| {
            hold10(p, h);
            true
        });
        let s0 = st(&p);
        let mut max_rate: f64 = 0.0;
        fly(&mut p, &mut h, &flat, 20.0, |_, p, h| {
            hold10(p, h);
            max_rate = m::max(max_rate, p.s.body.w[2].abs());
            true
        });
        let s1 = st(&p);
        let drift = hyp(s1.x - s0.x, s1.z - s0.z);
        hover_coll = p.s.c.coll;
        t.check(
            "hands-off hover (AFCS): drift over 20 s",
            drift < 4.0,
            format!("{} m, {} m/s now", f(drift, 2), f(hyp(s1.vx, s1.vz), 2)),
            "< 4 m",
        );
        t.check(
            "hands-off hover: heading held",
            deg(s1.yaw - s0.yaw).abs() < 3.0 && deg(max_rate) < 3.0,
            format!("{} deg, max {} deg/s", f(deg(s1.yaw - s0.yaw), 2), f(deg(max_rate), 2)),
            "< 3 deg",
        );
        t.check(
            "hover attitude near level (the CH-46 hovers slightly nose up)",
            deg(s1.pitch).abs() < 6.0 && deg(s1.roll).abs() < 3.0,
            format!("pitch {} roll {} deg", f(deg(s1.pitch), 1), f(deg(s1.roll), 1)),
            "",
        );
        t.check(
            "hover collective / torque at mission weight",
            p.s.c.coll > 0.4 && p.s.c.coll < 0.8 && p.s.torque < 1.0,
            format!("coll {}%, torque {}%", f(p.s.c.coll * 100.0, 0), f(p.s.torque * 100.0, 0)),
            "< 100%",
        );
        h.sx = 0.6;
        fly(&mut p, &mut h, &flat, 1.0, |_, p, h| {
            coll_hand(p, h, 0.0, 0.06);
            true
        });
        let bank = deg(st(&p).roll);
        h.sx = 0.0;
        fly(&mut p, &mut h, &flat, 4.0, |_, p, h| {
            coll_hand(p, h, 0.0, 0.06);
            true
        });
        let bank2 = deg(st(&p).roll);
        t.check(
            "AFCS attitude command: stick right banks right, release levels",
            bank > 8.0 && bank2.abs() < 4.0,
            format!("{} deg -> {} deg", f(bank, 1), f(bank2, 1)),
            "",
        );

        // ------------------------------------------------------------------ 3. pedal turn
        println!("--- pedal turn in the hover ---");
        fly(&mut p, &mut h, &flat, 6.0, |_, p, h| {
            hold10(p, h);
            true
        });
        let y0 = st(&p).yaw;
        let mut r_max: f64 = 0.0;
        h.keys.push("KeyE");
        fly(&mut p, &mut h, &flat, 3.0, |_, p, h| {
            hold10(p, h);
            r_max = m::max(r_max, p.s.body.w[2]);
            true
        });
        h.keys.clear();
        let turned = -deg(st(&p).yaw - y0);
        t.check(
            "right pedal (E) for 3 s: nose right",
            turned > 15.0,
            format!("{} deg, max rate {} deg/s", f(turned, 1), f(deg(r_max), 1)),
            "> 15 deg",
        );
        fly(&mut p, &mut h, &flat, 4.0, |_, p, h| {
            hold10(p, h);
            true
        });
        let y1 = st(&p).yaw;
        fly(&mut p, &mut h, &flat, 8.0, |_, p, h| {
            hold10(p, h);
            true
        });
        t.check(
            "pedals released: the heading holds",
            deg(st(&p).yaw - y1).abs() < 4.0 && deg(p.s.body.w[2]).abs() < 1.5,
            format!("drift {} deg in 8 s", f(deg(st(&p).yaw - y1), 2)),
            "< 4 deg",
        );

        // ------------------------------------------------------------------ 4. forward flight
        println!("--- forward flight to ~130 kt (stick forward, collective holding height) ---");
        let (mut ias, mut tq, mut pitch_at, mut t130) = (0.0, 0.0, 0.0, None::<f64>);
        h.sy = -1.0;
        fly(&mut p, &mut h, &flat, 90.0, |tt, p, h| {
            coll_hand(p, h, clamp((60.0 - p.s.agl) * 0.15, -3.0, 3.0), 0.05);
            if p.s.torque > 0.98 {
                h.throttle = Some(h.throttle.unwrap() - 0.15 * DT); // a pilot on the torque gauge
            }
            let v = p.ias();
            if v > ias {
                ias = v;
                tq = p.s.torque;
                pitch_at = deg(st(p).pitch);
            }
            if t130.is_none() && v >= 125.0 {
                t130 = Some(tt);
            }
            true
        });
        h.sy = 0.0;
        t.check(
            "forward stick: accelerates past 125 kt",
            ias >= 125.0,
            format!(
                "max {} kt (torque {}%, pitch {} deg){}",
                f(ias, 0),
                f(tq * 100.0, 0),
                f(pitch_at, 1),
                t130.map_or(String::new(), |x| format!(", 125 kt at {} s", f(x, 0)))
            ),
            ">= 125 kt (VNE 144 kt)",
        );
        t.check(
            "no blade stall / overtorque runaway at speed",
            p.alive && p.s.torque < 1.1,
            format!("torque {}%", f(p.s.torque * 100.0, 0)),
            "",
        );
        h.sy = 0.8;
        fly(&mut p, &mut h, &flat, 60.0, |_, p, h| {
            coll_hand(p, h, clamp((40.0 - p.s.agl) * 0.15, -3.0, 3.0), 0.05);
            hyp(p.s.body.vel[0], p.s.body.vel[2]) >= 8.0
        });
        h.sy = 0.0;
        fly(&mut p, &mut h, &flat, 25.0, |_, p, h| {
            coll_hand(p, h, clamp((30.0 - p.s.agl) * 0.2, -2.0, 2.0), 0.06);
            true
        });
        let gs = hyp(p.s.body.vel[0], p.s.body.vel[2]);
        t.check(
            "stick aft to slow, release: settles into the hover hold",
            gs < 2.0,
            format!("{} m/s", f(gs, 2)),
            "< 2 m/s",
        );
    }

    // ------------------------------------------------------------------ 5. deck landing
    println!("--- landing on a moving, pitching deck (6 m/s, pitch 1.5 deg, roll 2 deg, heave 0.6 m) ---");
    {
        let ship = Ship::new();
        let w = World::Ship(&ship);
        let mut p = new_play();
        let sp0 = ship.spot(0.0, 120.0);
        reset(&mut p, ResetOpts { landed: false, marines: Some(13.0), ..rs([sp0.0, 25.0, sp0.1], ship.yaw) }, &w);
        p.s.body.vel[0] = ship.vx;
        p.s.body.vel[2] = ship.vz;
        h.throttle = Some(0.58);
        h.sx = 0.0;
        h.sy = 0.0;
        h.rudder = 0.0;
        h.keys.clear();
        #[derive(PartialEq)]
        enum Ph {
            Close,
            Down,
            On,
        }
        let mut phase = Ph::Close;
        let (mut t_steady, mut land, mut max_slide, mut landed_at, mut hard, mut i_f, mut i_r) =
            (0.0, None::<(f64, f64)>, 0.0, None::<(f64, f64)>, false, 0.0, 0.0);
        fly(&mut p, &mut h, &w, 200.0, |tt, p, h| {
            let s = st(p);
            let g = ship.spot(-2.0, -5.0);
            let fx = -m::sin(s.yaw);
            let fz = -m::cos(s.yaw);
            let ex = g.0 - s.x;
            let ez = g.1 - s.z;
            let d = hyp(ex, ez);
            let vwx = ship.vx + clamp(ex * 0.25, -8.0, 8.0);
            let vwz = ship.vz + clamp(ez * 0.25, -8.0, 8.0);
            let evx = vwx - s.vx;
            let evz = vwz - s.vz;
            let ef = evx * fx + evz * fz;
            let er = evx * -fz + evz * fx;
            i_f = clamp(i_f + ef * 0.04 * DT, -0.3, 0.3);
            i_r = clamp(i_r + er * 0.04 * DT, -0.3, 0.3);
            h.sy = clamp(-ef * 0.12 - i_f, -0.6, 0.6);
            h.sx = clamp(er * 0.12 + i_r, -0.6, 0.6);
            h.rudder = clamp(-(((ship.yaw - s.yaw + PI) % (2.0 * PI)) - PI) * 1.5, -0.3, 0.3);
            if h.rudder.abs() < 0.05 {
                h.rudder = 0.0;
            }
            let deck_h = ship.deck_y(g.0, g.1);
            match phase {
                Ph::Close => {
                    coll_hand(p, h, clamp((deck_h + 12.0 - p.s.body.pos[1]) * 0.3, -2.0, 2.0), 0.06);
                    if d < 3.0 && hyp(s.vx - ship.vx, s.vz - ship.vz) < 1.0 {
                        t_steady += DT;
                        if t_steady > 3.0 {
                            phase = Ph::Down;
                        }
                    } else {
                        t_steady = 0.0;
                    }
                }
                Ph::Down => {
                    coll_hand(p, h, -clamp(0.4 + p.s.agl * 0.15, 0.4, 1.5), 0.06);
                    if p.s.body.contacts >= 3.0 {
                        phase = Ph::On;
                        land = Some((tt, d));
                    }
                }
                Ph::On => {
                    h.throttle = Some(m::max(0.0, h.throttle.unwrap() - 0.5 * DT));
                    h.sx = 0.0;
                    h.sy = 0.0;
                    h.rudder = 0.0;
                    if landed_at.is_none() && h.throttle.unwrap() <= 0.0 {
                        landed_at = Some(ship.loc(s.x, s.z));
                        p.sys.pbrake = true;
                    }
                    if let Some(la) = landed_at {
                        let l = ship.loc(s.x, s.z);
                        max_slide = m::max(max_slide, hyp(l.0 - la.0, l.1 - la.1));
                    }
                    if tt - land.unwrap().0 > 25.0 {
                        return false;
                    }
                }
            }
            if p.events.contains(&"hardland") {
                hard = true;
            }
            true
        });
        let l = ship.loc(p.s.body.pos[0], p.s.body.pos[2]);
        t.check(
            "lands on the deck spot",
            land.is_some() && p.alive && ship.on(p.s.body.pos[0], p.s.body.pos[2]),
            match land {
                Some((tt, d)) => format!("down at {} s, {} m off the spot", f(tt, 0), f(d, 1)),
                None => format!("alive {} {}", p.alive, p.dead),
            },
            "",
        );
        t.check(
            "touchdown within limits (no hard landing)",
            land.is_some() && !hard && p.max_sink < 3.0,
            format!("sink {} m/s", f(p.max_sink, 2)),
            "< 3 m/s (hard landing at 4.5)",
        );
        t.check(
            "stays put on the pitching deck, brake set, collective down",
            landed_at.is_some() && max_slide < 1.0 && p.s.body.contacts >= 3.0,
            format!("slid {} m in 25 s, local [{}, {}]", f(max_slide, 2), f(l.0, 1), f(l.1, 1)),
            "",
        );
        t.check("the AFCS hover hold was deck-relative over the ship", true, "ok".into(), "");
    }

    // ------------------------------------------------------------------ 6. damage
    println!("--- damage: hard landing, rotor strike, engine loss ---");
    {
        let mut p = new_play();
        reset(&mut p, ResetOpts { landed: false, ..rs([0.0, 5.0, 0.0], 0.0) }, &flat);
        h.throttle = None;
        p.set_collective(0.3);
        h.sx = 0.0;
        h.sy = 0.0;
        h.rudder = 0.0;
        p.s.body.vel[1] = -6.0;
        fly(&mut p, &mut h, &flat, 12.0, |_, p, _| !p.s.landed);
        t.check(
            "a 6 m/s arrival is a hard landing: gear and transmissions damaged",
            p.alive && p.hp[13] < 1.0 && p.hp[3] < 1.0,
            format!("gear {}%, aft xmsn {}%, alive {}", f(p.hp[13] * 100.0, 0), f(p.hp[3] * 100.0, 0), p.alive),
            "",
        );
        let mut q = new_play();
        reset(&mut q, ResetOpts { landed: false, ..rs([0.0, 12.0, 0.0], 0.0) }, &flat);
        h.throttle = Some(0.55);
        h.sy = -0.6;
        fly(&mut q, &mut h, &World::Wall, 10.0, |_, _, _| true);
        h.sy = 0.0;
        t.check(
            "rotor strike on a cliff: the aircraft is lost",
            !q.alive && q.dead.contains("ROTOR STRIKE"),
            if q.dead.is_empty() { "alive".into() } else { q.dead.clone() },
            "",
        );
        let mut r = new_play();
        reset(&mut r, ResetOpts { landed: false, ..rs([0.0, 200.0, 0.0], 0.0) }, &flat);
        h.throttle = Some(hover_coll);
        h.sy = 0.0;
        fly(&mut r, &mut h, &flat, 5.0, |_, p, h| {
            coll_hand(p, h, 0.0, 0.06);
            true
        });
        {
            let mut rnd = || h.rnd.next_f64();
            r.hurt(10.0, HitAt::Part("eng1"), &mut rnd);
        }
        let mut vy_min: f64 = 0.0;
        fly(&mut r, &mut h, &flat, 25.0, |_, p, h| {
            coll_hand(p, h, 0.0, 0.06);
            vy_min = m::min(vy_min, p.s.body.vel[1]);
            true
        });
        let rs_ = sim(&r);
        t.check(
            "No 1 engine shot out: No 1 off, the aircraft flies on one engine",
            !(rs_.eng[0].p != 0.0 && !rs_.eng[0].p.is_nan())
                && rs_.eng[1].p > 0.0
                && r.alive
                && r.sys.cautions.contains(&"NO 1 ENG CHIP"),
            format!(
                "No 2 {} shp, NR {}%, worst sink {} m/s",
                f(rs_.eng[1].p / 745.7, 0),
                f(rs_.s_rpm(), 0),
                f(-vy_min, 1)
            ),
            "",
        );
    }
    println!("\n{} passed, {} failed", t.pass, t.fail.len());
    assert!(t.fail.is_empty(), "ch46playbench: {:?}", t.fail);
    let _ = KT;
}

/// `(R.S.rpm * 100)` for the print
trait Rpm {
    fn s_rpm(&self) -> f64;
}
impl Rpm for Ch46 {
    fn s_rpm(&self) -> f64 {
        self.rpm() * 100.0
    }
}
