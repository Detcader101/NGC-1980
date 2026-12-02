//! tools/rotarymission.mjs ported unchanged: the AI transports fly their whole missions physically (flight model + AI
//! pilot + mission AI) in the dev world (tests/devworld: devworld.js rebuilt): the CH-46 from the moving ALBATROSS to
//! the island's LZ and back, the same with the zone fouled on the first approach (a wave-off), the MV-22 from the
//! KRAKEN converting to airplane mode and back. Touchdown sink rates, landing accuracy, terrain clearance, limits,
//! timings. `cargo test -p ngc-air --test rotarymission -- --nocapture`

mod devworld;

use devworld::{DevWorld, PAD};
use ngc_air::rotary::ch46::{Ch46, Ctl as CCtl, Env as CEnv, ch46 as CH46};
use ngc_air::rotary::ch46ai::{CH46_AI, fly_ch46};
use ngc_air::rotary::mv22::{Ctl as MCtl, Env as MEnv, MV22_PILOT, Mv22, spec as MV22};
use ngc_air::rotary::mv22ai::{MV22_AI, fly_mv22};
use ngc_air::rotary::pilot::{CH46_PILOT, Pilot, State, state_of};
use ngc_air::rotary::tiltpilot::TiltPilot;
use ngc_air::rotary::transportai::{Phase, SimView, Target, TransportAi, TransportHooks};
use ngc_core::jsmath as m;

const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}

struct Table {
    pass: usize,
    fail: Vec<String>,
}
impl Table {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        let w = if want.is_empty() { String::new() } else { format!("   (want {want})") };
        println!("{}  {name:<56} {got}{w}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}

/// The mission's hooks: the LZ, home (a deck spot, live), unload (8 s, noting how far off the mark it landed), parked,
/// fouled (the wave-off mission).
struct Hooks<'a> {
    w: &'a DevWorld,
    lz: Target,
    kraken: bool,
    pos: [f64; 3],
    unload_t: &'a mut f64,
    lz_off: &'a mut Option<f64>,
    parked: &'a mut bool,
    fouled: Option<bool>,
}
impl TransportHooks for Hooks<'_> {
    fn lz(&mut self) -> Option<Target> {
        Some(self.lz)
    }
    fn home(&mut self) -> Option<Target> {
        Some(if self.kraken { self.w.kraken_spot(-1.0, -36.0) } else { self.w.spot(-2.0, -2.0) })
    }
    fn unload(&mut self, _ai: &TransportAi, dt: f64) -> bool {
        if *self.unload_t == 0.0 {
            *self.lz_off = Some(m::hypot2(self.pos[0] - self.lz.x, self.pos[2] - self.lz.z));
        }
        *self.unload_t += dt;
        *self.unload_t > 8.0
    }
    fn parked(&mut self, _ai: &TransportAi) {
        *self.parked = true;
    }
    fn fouled(&mut self) -> bool {
        self.fouled.unwrap_or(false)
    }
}

enum Craft {
    Ch46 { s: Box<Ch46>, p: Pilot, c_max: Option<f64> },
    Mv22 { s: Box<Mv22>, p: TiltPilot, c_max: Option<f64> },
}
struct Result {
    min_nac: f64,
    max_nac_speed: f64,
    corridor_out: f64,
    ai: TransportAi,
}

fn mission(t: &mut Table, name: &str, mv22: bool, fouled_first: bool) -> Result {
    let mut w = DevWorld::new();
    let (mut craft, lz, o) = if !mv22 {
        let mut s = Ch46::new(9.81);
        let sp = w.spot(-2.0, -2.0);
        w.with_ground(|g| s.reset([sp.x, sp.y + CH46::CG_H + 0.05, sp.z], sp.hdg.unwrap(), true, Some(g)));
        let mut p = Pilot::new(CH46_PILOT);
        p.reset(0.0);
        (Craft::Ch46 { s: Box::new(s), p, c_max: None }, w.lz(18.0), CH46_AI)
    } else {
        let mut s = Mv22::new(9.81);
        let sp = w.kraken_spot(-1.0, -36.0);
        w.with_ground(|g| s.reset([sp.x, sp.y + MV22::CG_H + 0.05, sp.z], sp.hdg.unwrap(), true, Some(g), 90.0));
        let mut p = TiltPilot::new(MV22_PILOT);
        p.reset(&s, 0.0);
        let lz = Target { x: PAD.0 - 18.0, hdg: Some(std::f64::consts::PI / 2.0), ..w.lz(18.0) };
        (Craft::Mv22 { s: Box::new(s), p, c_max: None }, lz, MV22_AI)
    };
    let mut ai = TransportAi::new(o);
    let (mut parked, mut min_clear, mut max_bank, mut max_tq) = (false, 1e9f64, 0.0f64, 0.0f64);
    let mut sinks: Vec<(&'static str, f64, Phase, f64)> = Vec::new();
    let (mut lz_off, mut unload_t) = (None, 0.0);
    let (mut corridor_out, mut max_nac_speed, mut min_nac) = (0.0, 0.0f64, 99.0f64);
    let mut min_at = String::new();
    let mut tq_at = String::new();
    let mut tt = 0.0;
    loop {
        let dead = match &craft {
            Craft::Ch46 { s, .. } => s.dead,
            Craft::Mv22 { s, .. } => s.dead,
        };
        if !(tt < 420.0 && !parked && dead.is_none()) {
            break;
        }
        let (body, sim) = match &craft {
            Craft::Ch46 { s, .. } => {
                (&s.body, SimView { agl: s.agl, landed: s.landed, contacts: s.body.contacts, coll: Some(s.c.coll) })
            }
            Craft::Mv22 { s, .. } => {
                (&s.body, SimView { agl: s.agl, landed: s.landed, contacts: s.body.contacts, coll: Some(s.c.tcl) })
            }
        };
        let st: State = state_of(body);
        let pos = body.pos;
        let fouled = if fouled_first { Some(ai.waveoffs.is_none_or(|x| x == 0.0)) } else { None };
        let mut hooks = Hooks {
            w: &w,
            lz,
            kraken: mv22,
            pos,
            unload_t: &mut unload_t,
            lz_off: &mut lz_off,
            parked: &mut parked,
            fouled,
        };
        let cmd = ai.step(&st, &sim, DT, &w, &mut hooks);
        let e = match &mut craft {
            Craft::Ch46 { s, p, c_max } => {
                let c = fly_ch46(s, p, c_max, &st, &cmd, DT);
                let ctl = CCtl {
                    coll: Some(c.coll),
                    lon: Some(c.lon),
                    lat: Some(c.lat),
                    ped: Some(c.ped),
                    ..CCtl::default()
                };
                w.with_ground(|g| {
                    s.step(DT, &ctl, &CEnv { ground: Ground2::g(g), mods: None, rho: None, floats: false })
                })
            }
            Craft::Mv22 { s, p, c_max } => {
                let agl = s.agl;
                let c = fly_mv22(s, p, c_max, &st, &cmd, DT, agl, false);
                let ctl = MCtl {
                    tcl: Some(c.tcl),
                    lon: Some(c.lon),
                    lat: Some(c.lat),
                    ped: Some(c.ped),
                    nac: Some(c.nac),
                    gear: Some(c.gear),
                    flap: Some(c.flap),
                    ..MCtl::default()
                };
                w.with_ground(|g| {
                    s.step(DT, &ctl, &MEnv { ground: Ground2::g(g), mods: None, rho: None, floats: false })
                })
            }
        };
        w.move_decks(DT);
        let (body, agl, torque) = match &mut craft {
            Craft::Ch46 { s, .. } => (&mut s.body, s.agl, s.torque),
            Craft::Mv22 { s, .. } => {
                let live = s.live.map(|l| l * 6150.0 * 745.7).filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(1.0);
                (&mut s.body, s.agl, s.power / live)
            }
        };
        if e == Some("land") || e == Some("hardland") {
            sinks.push((e.unwrap(), body.max_sink, ai.phase, tt));
        }
        body.max_sink = 0.0;
        if matches!(ai.phase, Phase::Transit | Phase::Rtb) && ai.cmd.dist.is_some_and(|d| d > 140.0) && ai.t > 6.0 {
            if agl < min_clear {
                min_clear = agl;
                min_at = format!("{},{:.1},{:.0}", ai.phase.as_str(), tt, ai.cmd.dist.unwrap());
            }
            max_bank = m::max(max_bank, st.roll.abs());
        }
        if torque > max_tq {
            max_tq = torque;
            tq_at = format!("{},{:.1}", ai.phase.as_str(), tt);
        }
        if let Craft::Mv22 { s, .. } = &craft {
            let n = deg(s.nac);
            let cor = s.corridor(n);
            if !s.landed && (s.ias < cor.min - 10.0 || s.ias > cor.max + 10.0) {
                corridor_out += DT;
            }
            min_nac = m::min(min_nac, n);
            max_nac_speed = m::max(max_nac_speed, s.ias);
        }
        tt += DT;
    }
    let dead = match &craft {
        Craft::Ch46 { s, .. } => s.dead,
        Craft::Mv22 { s, .. } => s.dead,
    };
    let log: Vec<String> = ai.log.iter().map(|(t, p)| format!("[{t},\"{}\"]", p.as_str())).collect();
    println!(
        "   phases [{}] {}",
        log.join(","),
        ai.waveoffs.map_or(String::new(), |n| format!("wave-offs: {n} {:?}", ai.wo_log))
    );
    let lz_land = sinks.iter().find(|s| matches!(s.2, Phase::Ground | Phase::Descend));
    let deck_land = sinks.iter().find(|s| matches!(s.2, Phase::Parked | Phase::Descend2));
    t.check(
        &format!("{name}: flew the whole mission and parked on the deck"),
        parked && dead.is_none(),
        format!("{} {} after {:.0} s", if parked { "parked" } else { "not parked" }, dead.unwrap_or(""), ai.t_all),
        "",
    );
    t.check(
        &format!("{name}: soft touchdown at the LZ"),
        lz_land.is_some_and(|s| s.1 < 1.5),
        lz_land.map_or("none".into(), |s| format!("{:.2} m/s sink", s.1)),
        "< 1.5 m/s",
    );
    t.check(
        &format!("{name}: landed on the LZ mark"),
        lz_off.is_some_and(|o| o < 2.5),
        format!("{:.2} m off", lz_off.unwrap_or(f64::NAN)),
        "< 2.5 m",
    );
    t.check(
        &format!("{name}: soft touchdown on the moving deck"),
        deck_land.is_some_and(|s| s.1 < 1.8),
        deck_land.map_or("none".into(), |s| format!("{:.2} m/s sink", s.1)),
        "< 1.8 m/s",
    );
    t.check(
        &format!("{name}: terrain clearance en route, bank, torque"),
        min_clear > 15.0 && max_bank < 0.75 && max_tq < 1.08,
        format!(
            "min AGL {min_clear:.0} m ({min_at}), max bank {:.0} deg, max torque {:.0}% ({tq_at})",
            deg(max_bank),
            max_tq * 100.0
        ),
        "",
    );
    Result { min_nac, max_nac_speed, corridor_out, ai }
}

/// The rotary sims take the ground by value (a `Ground` of references); rebuild one from a borrowed one.
struct Ground2;
impl Ground2 {
    fn g<'a>(g: &ngc_air::rotary::rb::Ground<'a>) -> ngc_air::rotary::rb::Ground<'a> {
        ngc_air::rotary::rb::Ground { ground_y: g.ground_y, water: g.water, surf_vel: g.surf_vel }
    }
}

#[test]
fn rotarymission() {
    let mut t = Table { pass: 0, fail: vec![] };
    println!("--- CH-46E: ALBATROSS deck -> island LZ (Marines out) -> deck ---");
    mission(&mut t, "CH-46", false, false);
    println!(
        "--- CH-46E wave-off: the LZ is fouled on the first approach -> power on, climb away, come round again ---"
    );
    let r = mission(&mut t, "CH-46 wave-off", false, true);
    t.check(
        "CH-46 wave-off: waved off once (fouled), then landed",
        r.ai.waveoffs == Some(1.0) && r.ai.why == Some("fouled"),
        format!("{} wave-off(s), {}", r.ai.waveoffs.unwrap_or(0.0), r.ai.why.unwrap_or("undefined")),
        "",
    );
    println!(
        "--- MV-22B: KRAKEN deck -> conversion -> airplane -> conversion -> island LZ (troopers out) -> KRAKEN ---"
    );
    let r = mission(&mut t, "MV-22", true, false);
    t.check(
        "MV-22: converted to airplane mode on the long leg",
        r.min_nac < 5.0 && r.max_nac_speed > 200.0,
        format!("min nacelle {:.0} deg, max {:.0} KIAS", r.min_nac, r.max_nac_speed),
        "",
    );
    t.check(
        "MV-22: stayed inside the conversion corridor",
        r.corridor_out < 1.0,
        format!("{:.1} s outside (10 kt margin)", r.corridor_out),
        "",
    );
    println!("\n{} passed, {} failed", t.pass, t.fail.len());
    assert!(t.fail.is_empty(), "failed: {:?}", t.fail);
}
