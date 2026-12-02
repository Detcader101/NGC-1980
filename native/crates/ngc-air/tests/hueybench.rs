//! tools/hueybench.mjs ported unchanged: the UH-1H model against published data (control signs, Heffley trims, the
//! power bucket, climb, VNE and retreating blade stall, vortex ring, autorotation, tail rotor loss, pedal steps, rotor
//! droop, engine start, ground effect, skids on a moving deck), flown by tools/hueypilot.mjs's autopilot (ported
//! below). Every check and its limits are the bench's own. `cargo test -p ngc-air --test hueybench -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::huey::{Ctl, Dead, Env, EventKind, FPM, HueySim, KT, Mods};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::Cell;

mod hueypilot;
use hueypilot::*;

/// hueypilot `autoLand(H, fa, k, ca)`: glide at 100% NR, flare below fa m, cushion with the collective below ca m
struct Td {
    e: Option<EventKind>,
    vy: f64,
    hs: f64,
    t: f64,
}
fn auto_land(h: &mut HueySim, fa: f64, k: f64, ca: f64) -> Td {
    let mut pl = pilot(PO { v: 36.0, ..PO::default() });
    trim_p(h, &mut pl, 3.0, 1.0, &land());
    let mut a2 = pilot(PO { v: 36.0, rpm_hold: true, c0: Some(0.12), ..PO::default() });
    a2.i.lon = pl.i.lon;
    a2.i.lat = pl.i.lat;
    a2.i.ped = pl.i.ped;
    a2.i.th = pl.i.th;
    a2.i.ph = pl.i.ph;
    a2.ctl.fuel = false;
    let mut phase = 0; // glide, flare, cushion
    let mut td: Option<Td> = None;
    let res = fly(
        h,
        70.0,
        |h, _| {
            let s = state(h);
            let agl = h.agl;
            if phase == 0 && agl < fa {
                phase = 1;
            }
            if phase == 1 && agl < ca {
                phase = 2;
            }
            if phase == 0 {
                return a2.step(h, DT);
            }
            let c = &mut a2.ctl;
            c.fuel = false;
            let th_t =
                if phase == 2 { clamp(0.02 + agl * 0.025, 0.02, 0.18) } else { clamp(0.05 + k * s.u, 0.05, 0.4) };
            a2.i.lon = clamp(a2.i.lon + (th_t - s.pitch) * 0.8 * DT, -1.0, 1.0);
            c.cy = clamp(a2.i.lon + (th_t - s.pitch) * 2.5 - s.q * 1.5, -1.0, 1.0);
            if phase == 1 {
                c.coll = clamp(
                    c.coll + m::max(0.0, h.rpm() - 1.04) * 3.0 * DT - (if h.rpm() < 0.93 { 0.3 * DT } else { 0.0 }),
                    0.0,
                    1.0,
                );
            } else {
                let tgt = -m::max(0.4, agl * 0.6);
                c.coll = clamp(c.coll + (tgt - s.vz) * 5.0 * DT, 0.0, 1.0);
            }
            c.cx = clamp(a2.i.lat + (-s.roll) * 3.0 - s.p * 0.8, -1.0, 1.0);
            c.pedal = clamp(a2.i.ped - s.r * 1.5, -1.0, 1.0);
            *c
        },
        &land(),
        |h, t, e| {
            if e.is_some() && td.is_none() {
                td = Some(Td { e, vy: h.vel.y, hs: m::hypot2(h.vel.x, h.vel.z), t });
            }
        },
    );
    td.unwrap_or(Td {
        e: res.map(|d| match d {
            Dead::Water => EventKind::Water,
            Dead::Crash => EventKind::Crash,
            Dead::Rotor => EventKind::Rotor,
        }),
        vy: 0.0,
        hs: 0.0,
        t: 0.0,
    })
}

struct Bench {
    pass: usize,
    fail: Vec<String>,
}
impl Bench {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        println!(
            "{}  {:<50} {}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
        if ok { self.pass += 1 } else { self.fail.push(name.to_string()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}

fn base() -> (HueySim, Pilot) {
    let mut h = nominal(300.0, 0.0);
    let mut p = pilot(PO::default());
    trim_p(&mut h, &mut p, 25.0, 2.0, &sea());
    (h, p)
}

#[test]
fn control_signs() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let resp = |m: &dyn Fn(&mut Ctl)| {
        let (mut h, p) = base();
        let mut c = p.ctl;
        m(&mut c);
        let s0 = state(&h);
        fly(&mut h, 0.6, |_, _| c, &sea(), none);
        (s0, state(&h))
    };
    let (s0, s1) = resp(&|c| c.cy -= 0.4);
    b.check("forward cyclic: nose down", s1.q < -0.03 && s1.pitch < s0.pitch, format!("q {:.1}°/s", deg(s1.q)), "");
    let (s0, s1) = resp(&|c| c.cx += 0.4);
    b.check("right cyclic: roll right", s1.p > 0.05 && s1.roll > s0.roll, format!("p {:.1}°/s", deg(s1.p)), "");
    let (_, s1) = resp(&|c| c.pedal += 0.4);
    b.check("right pedal: nose right", s1.r > 0.05, format!("r {:.1}°/s", deg(s1.r)), "");
    let (_, s1) = resp(&|c| c.coll += 0.1);
    b.check("collective up: climbs", s1.vz > 0.5, format!("vz {:.2} m/s", s1.vz), "");
    b.done();
}

const HEF_V: [f64; 7] = [0.51, 10.29, 20.58, 30.87, 41.16, 51.44, 61.73];
const HEF_COLL: [f64; 7] = [14.51, 13.57, 12.76, 12.58, 12.81, 13.42, 14.46];
const HEF_PITCH: [f64; 7] = [4.04, 3.7, 4.15, 3.91, 3.56, 3.02, 2.22];
const HEF_TAIL: [f64; 7] = [6.44, 4.59, 2.71, 2.1, 2.07, 2.41, 3.03];

fn heffley_trims() -> Vec<Trim> {
    HEF_V
        .iter()
        .map(|&v| {
            let mut h = nominal(300.0, v);
            trim_p(&mut h, &mut pilot(PO { v, ..PO::default() }), 40.0, 6.0, &sea())
        })
        .collect()
}

#[test]
fn trims_and_performance() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let trims = heffley_trims();
    for (i, r) in trims.iter().enumerate() {
        println!(
            "  {:>4.0} KIAS coll {:5.1} ({})  pitch {:5.1} ({})  roll {:5.1}  tail {:5.1} ({})  psi {:5.1}",
            HEF_V[i] * KT,
            root_deg(r.coll),
            HEF_COLL[i],
            deg(r.pitch),
            HEF_PITCH[i],
            deg(r.roll),
            tail_deg(r.ped),
            HEF_TAIL[i],
            r.psi
        );
    }
    let h = trims[0];
    b.check("hover OGE torque", h.psi > 32.0 && h.psi < 42.0, format!("{:.1} psi", h.psi), "32-40 psi");
    b.check(
        "hover collective (root)",
        (root_deg(h.coll) - 14.51).abs() < 1.2,
        format!("{:.1}°", root_deg(h.coll)),
        "14.5°",
    );
    b.check(
        "hover pitch attitude nose up",
        (deg(h.pitch) - 4.04).abs() < 1.2,
        format!("{:.1}°", deg(h.pitch)),
        "+4.0°",
    );
    b.check(
        "hover roll: left skid low",
        deg(h.roll) < -0.3 && deg(h.roll) > -2.5,
        format!("{:.1}°", deg(h.roll)),
        "-1.1°",
    );
    b.check(
        "hover pedal: left, 1/4-1/3 travel",
        h.ped < -0.15 && h.ped > -0.4,
        format!("{:.0}% left", -h.ped * 100.0),
        "",
    );
    b.check("hover lateral cyclic left of centre", h.lat < 0.0, format!("{:.0}%", h.lat * 100.0), "left");
    let max_err = |k: &str| {
        trims
            .iter()
            .enumerate()
            .map(|(i, r)| match k {
                "coll" => (root_deg(r.coll) - HEF_COLL[i]).abs(),
                "tail" => (tail_deg(r.ped) - HEF_TAIL[i]).abs(),
                _ => (deg(r.pitch) - HEF_PITCH[i]).abs(),
            })
            .fold(f64::NEG_INFINITY, m::max)
    };
    b.check(
        "collective vs speed within 1.2° of Heffley",
        max_err("coll") < 1.2,
        format!("max err {:.2}°", max_err("coll")),
        "",
    );
    b.check(
        "pitch attitude vs speed within 2.2° of Heffley",
        max_err("pitch") < 2.2,
        format!("max err {:.2}°", max_err("pitch")),
        "",
    );
    b.check(
        "tail rotor pitch vs speed within 1.5° of Heffley",
        max_err("tail") < 1.5,
        format!("max err {:.2}°", max_err("tail")),
        "",
    );
    let mi = (0..trims.len()).fold(0, |b, i| if trims[i].psi < trims[b].psi { i } else { b });
    b.check(
        "power bucket: minimum torque near 60 kt (Vy)",
        HEF_V[mi] * KT > 45.0 && HEF_V[mi] * KT < 85.0,
        format!("min {:.1} psi at {:.0} kt", trims[mi].psi, HEF_V[mi] * KT),
        "55-65 kt",
    );

    // ground effect: hover with the skids 1 m up vs. out of ground effect
    let mut hg = nominal(2.84, 0.0);
    let r = trim_p(&mut hg, &mut pilot(PO::default()), 25.0, 5.0, &land());
    b.check(
        "ground effect: IGE (1 m skid height) torque < OGE",
        r.psi < trims[0].psi - 2.5,
        format!("{:.1} vs {:.1} psi OGE", r.psi, trims[0].psi),
        "~10-20% less",
    );
    // climbs at 50 psi
    let climb = |v: f64| {
        let mut h = nominal(300.0, v);
        let mut p = pilot(PO { v, ..PO::default() });
        let mut c = 0.45;
        trim(
            &mut h,
            |h, dt| {
                let mut k = p.step(h, dt);
                c = clamp(c + (50.0 - h.torque) * 0.004 * dt, 0.0, 1.0);
                k.coll = c;
                p.ctl.coll = c; // the JS returns P.ctl itself: k aliases it
                k
            },
            40.0,
            8.0,
            &sea(),
        )
    };
    let (c0, c60) = (climb(0.0), climb(30.9));
    b.check(
        "climb at 50 psi, vertical",
        c0.vz > 5.0 && c0.vz < 14.0,
        format!("{:.1} m/s = {:.0} fpm", c0.vz, c0.vz * FPM),
        "11.1 m/s",
    );
    b.check(
        "climb at 50 psi, 60 kt",
        c60.vz > 9.0 && c60.vz < 16.0,
        format!("{:.1} m/s = {:.0} fpm", c60.vz, c60.vz * FPM),
        "12.4 m/s",
    );
    // VNE / retreating blade stall
    let (mut onset, mut max_v) = (0.0, 0.0);
    for kt in [110.0, 115.0, 120.0, 124.0, 128.0, 132.0, 136.0, 140.0, 145.0] {
        let v = kt / KT;
        let mut h = nominal(300.0, v);
        let r = trim_p(&mut h, &mut pilot(PO { v, ..PO::default() }), 30.0, 5.0, &sea());
        if onset == 0.0 && r.stall > 0.15 {
            onset = kt;
        }
        if r.psi < 54.0 && (r.u - v).abs() < 1.5 {
            max_v = kt;
        }
    }
    b.check(
        "retreating blade stall onset near VNE (124 kt)",
        (118.0..=140.0).contains(&onset),
        format!("{onset} kt"),
        "~120-130 kt",
    );
    b.check("level flight reaches VNE within ~54 psi", max_v >= 124.0, format!("{max_v} kt"), ">= 124 kt");
    b.done();
}

#[test]
fn vortex_ring_state() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let mut h = nominal(300.0, 0.0);
    let mut p = pilot(PO::default());
    trim_p(&mut h, &mut p, 20.0, 2.0, &sea());
    let mut c = p.ctl;
    c.coll -= 0.1;
    let (mut vmax, mut vrs) = (0.0f64, 0.0f64);
    fly(
        &mut h,
        12.0,
        |h, _| {
            let mut k = p.step(h, DT);
            k.coll = c.coll;
            p.ctl.coll = c.coll;
            k
        },
        &sea(),
        |h, _, _| {
            vmax = m::max(vmax, -h.vel.y);
            vrs = m::max(vrs, h.vrs);
        },
    );
    b.check(
        "collective -10% from an OGE hover: settles fast in the ring",
        vmax > 7.0 && vrs > 0.5,
        format!("max descent {vmax:.1} m/s, ring {vrs:.2}"),
        ">500 fpm runs to ~2000 fpm",
    );
    let mut p2 = pilot(PO { v: 15.0, ..PO::default() });
    p2.i.c = c.coll;
    let mut t15 = 0.0;
    fly(
        &mut h,
        12.0,
        |h, _| p2.step(h, DT),
        &sea(),
        |h, t, _| {
            if t15 == 0.0 && h.vrs < 0.1 && state(h).u > 6.0 {
                t15 = t;
            }
        },
    );
    b.check("recovery: forward speed flies out of the ring", t15 > 0.0 && t15 < 10.0, format!("{t15:.1} s"), "");
    b.done();
}

#[test]
fn autorotation() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let mut h = nominal(300.0, 36.0);
    let mut p = pilot(PO { v: 36.0, ..PO::default() });
    trim_p(&mut h, &mut p, 25.0, 2.0, &sea());
    let mut a = pilot(PO { v: 36.0, rpm_hold: true, c0: Some(0.1), ..PO::default() });
    a.i = PI { c: a.i.c, ..p.i };
    a.ctl.fuel = false;
    let r = trim_p(&mut h, &mut a, 45.0, 10.0, &sea());
    b.check(
        "engine out: freewheel splits the needles (N2 < NR)",
        h.n2 < h.rpm() - 0.2,
        format!("N2 {:.0}% NR {:.0}%", h.n2 * 100.0, h.rpm() * 100.0),
        "",
    );
    b.check(
        "autorotation 70 kt, NR held at 100%: descent",
        -r.vz > 7.0 && -r.vz < 11.0,
        format!("{:.1} m/s = {:.0} fpm, coll {:.0}%", -r.vz, -r.vz * FPM, r.coll * 100.0),
        "1500-2000 fpm",
    );
    b.check(
        "autorotation pitch attitude",
        deg(r.pitch) > -2.0 && deg(r.pitch) < 7.0,
        format!("{:.1}°", deg(r.pitch)),
        "+3.1° at 60 kt",
    );
    b.check(
        "autorotation: right pedal (no torque to cancel)",
        r.ped > -0.05,
        format!("pedal {:.0}%", r.ped * 100.0),
        "tail ~0°",
    );
    // full down collective rpm at 70 kt
    let mut d = nominal(300.0, 36.0);
    let mut q = pilot(PO { v: 36.0, coll: Some(0.0), ..PO::default() });
    trim_p(&mut d, &mut pilot(PO { v: 36.0, ..PO::default() }), 20.0, 2.0, &sea());
    q.ctl.fuel = false;
    q.i.th = 0.03;
    let rd = trim_p(&mut d, &mut q, 40.0, 8.0, &sea());
    b.check(
        "full-down collective rotor rpm at 70 kt",
        rd.rpm * 324.0 > 315.0 && rd.rpm * 324.0 < 345.0,
        format!("{:.0} rpm", rd.rpm * 324.0),
        "320-340 rpm",
    );
    // engine failure in cruise
    let mut e = nominal(300.0, 46.0);
    let mut pe = pilot(PO { v: 46.0, ..PO::default() });
    trim_p(&mut e, &mut pe, 25.0, 2.0, &sea());
    let mut min_r = 2.0f64;
    fly(
        &mut e,
        2.0,
        |h, _| {
            let mut k = pe.step(h, DT);
            k.fuel = false;
            pe.ctl.fuel = false;
            k
        },
        &sea(),
        |h, _, _| min_r = m::min(min_r, h.rpm()),
    );
    b.check(
        "engine failure at 90 kt: rpm after 2 s without collective",
        min_r * 324.0 > 250.0 && min_r * 324.0 < 310.0,
        format!("{:.0} rpm", min_r * 324.0),
        "decays toward ~280",
    );
    // power off at 500 ft / 70 kt, glide, flare, cushion
    let mut l = nominal(152.0, 36.0);
    let td = auto_land(&mut l, 25.0, 0.016, 8.0);
    b.check(
        "autorotation 500 ft / 70 kt -> flare -> cushioned landing",
        matches!(td.e, Some(EventKind::Land | EventKind::Hardland)) && td.vy > -4.5,
        format!(
            "{:?}: sink {:.1} m/s, ground speed {:.1} m/s ({:.0} kt) after {:.0} s",
            td.e,
            -td.vy,
            td.hs,
            td.hs * KT,
            td.t
        ),
        "skids intact, < 900 fpm",
    );
    b.done();
}

#[test]
fn yaw_and_tail_rotor() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let step = |dp: f64| {
        let (mut h, mut p) = base();
        let mut c = p.ctl;
        c.pedal += dp;
        let mut out = vec![];
        fly(
            &mut h,
            4.01,
            |h, _| {
                let mut k = p.step(h, DT);
                k.pedal = c.pedal;
                p.ctl.pedal = c.pedal;
                k
            },
            &sea(),
            |h, tt, _| {
                for ts in [0.5, 2.0, 4.0] {
                    if (tt - ts).abs() < DT / 2.0 {
                        out.push(deg(state(h).r));
                    }
                }
            },
        );
        out
    };
    let (r, l) = (step(0.1), step(-0.1));
    println!("   +10% pedal: r {r:.1?} °/s at 0.5/2/4 s;  -10%: {l:.1?}");
    b.check(
        "pedal steps ±10%: same order both ways, settle",
        r[2].abs() < 2.0 * l[2].abs()
            && l[2].abs() < 2.0 * r[2].abs()
            && r[2].abs() < 1.35 * r[1].abs()
            && l[2].abs() < 1.35 * l[1].abs()
            && r[2] > 2.0
            && l[2] < -2.0,
        format!("{:.1} / {:.1} °/s at 4 s", r[2], l[2]),
        "within 2x, no runaway",
    );
    // tail rotor shot away in a hover
    let tail0 = Mods { tail: 0.0, ..Mods::NONE };
    let mut h = nominal(300.0, 0.0);
    let mut p = pilot(PO::default());
    trim_p(&mut h, &mut p, 20.0, 2.0, &sea());
    let env = with_mods(sea(), tail0);
    let mut r25 = 0.0;
    fly(&mut h, 2.5, |h, _| p.step(h, DT), &env, |h, _, _| r25 = state(h).r);
    b.check(
        "tail rotor lost in a hover: nose-right spin",
        r25 > 0.8,
        format!("{:.0}°/s after 2.5 s", deg(r25)),
        "violent spin to the right",
    );
    let mut a = pilot(PO { rpm_hold: true, c0: Some(0.2), ..PO::default() });
    a.i = p.i;
    a.rpm_hold = true;
    a.ctl.fuel = false;
    let mut r3 = 0.0;
    fly(
        &mut h,
        4.0,
        |h, _| {
            let mut k = a.step(h, DT);
            k.pedal = 0.0;
            a.ctl.pedal = 0.0;
            k
        },
        &env,
        |h, _, _| r3 = state(h).r,
    );
    b.check(
        "...engine cut: spin dies away in autorotation",
        r3.abs() < 0.5 * r25.abs() || r3.abs() < 0.6,
        format!("{:.0}°/s 4 s later", deg(r3)),
        "",
    );
    // tail rotor lost at 100 kt: lower the collective, hold the attitude wings level: the fin holds it
    let mut f = nominal(300.0, 51.0);
    let mut pf = pilot(PO { v: 51.0, ..PO::default() });
    let tr = trim_p(&mut f, &mut pf, 20.0, 3.0, &sea());
    let (mut rs, mut ns, mut beta, mut vv) = (0.0, 0.0, 0.0, 0.0);
    let mut c = pf.ctl;
    fly(
        &mut f,
        12.0,
        |h, _| {
            let s = state(h);
            c.coll = tr.coll - 0.08;
            c.cy = clamp(tr.lon + (tr.pitch - s.pitch) * 3.0 - s.q * 1.2, -1.0, 1.0);
            c.cx = clamp(tr.lat - s.roll * 3.0 - s.p * 0.8, -1.0, 1.0);
            c
        },
        &env,
        |h, t, _| {
            let s = state(h);
            beta = m::atan2(s.v, s.u);
            vv = m::hypot2(h.vel.x, h.vel.z);
            if t > 7.0 {
                rs += s.r.abs();
                ns += 1.0;
            }
        },
    );
    b.check(
        "tail rotor lost at 100 kt, power reduced: fin holds it",
        rs / ns < 0.07,
        format!("mean |yaw rate| {:.1}°/s, sideslip {:.0}°, {:.0} kt", deg(rs / ns), deg(beta), vv * KT),
        "flyable with sideslip",
    );
    let mut f2 = nominal(300.0, 15.0);
    let mut pf2 = pilot(PO { v: 15.0, ..PO::default() });
    let tr2 = trim_p(&mut f2, &mut pf2, 20.0, 3.0, &sea());
    let mut r15 = 0.0;
    let mut c = pf2.ctl;
    fly(
        &mut f2,
        4.0,
        |h, _| {
            let s = state(h);
            c.coll = tr2.coll;
            c.cy = clamp(tr2.lon + (tr2.pitch - s.pitch) * 3.0 - s.q * 1.2, -1.0, 1.0);
            c.cx = clamp(tr2.lat - s.roll * 3.0 - s.p * 0.8, -1.0, 1.0);
            c
        },
        &env,
        |h, _, _| r15 = state(h).r,
    );
    b.check("tail rotor lost at 30 kt: it spins", r15 > 0.5, format!("{:.0}°/s after 4 s", deg(r15)), "");
    b.done();
}

#[test]
fn rotor_speed_and_engine() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let mut h = nominal(300.0, 0.0);
    let mut p = pilot(PO::default());
    trim_p(&mut h, &mut p, 20.0, 2.0, &sea());
    let mut min_r = 2.0f64;
    fly(
        &mut h,
        6.0,
        |h, _| {
            let mut k = p.step(h, DT);
            k.coll = p.i.c + 0.12;
            p.ctl.coll = k.coll;
            k
        },
        &sea(),
        |h, _, _| min_r = m::min(min_r, h.rpm()),
    );
    b.check(
        "collective +12% from hover: governor droop",
        min_r * 324.0 > 312.0 && min_r * 324.0 < 322.0,
        format!("{:.1} rpm sag", 324.0 - min_r * 324.0),
        "3-5 rpm",
    );
    // cold start
    let mut s = HueySim::new(G);
    s.reset(Vector3::new(0.0, 1.84, 0.0), 0.0, true, -1.0);
    let mut c = Ctl { coll: 0.0, pedal: 0.0, throttle: 0.15, starter: false, ..ctl0() };
    let (mut t, mut lit, mut idle, mut gov, mut peak) = (0.0, -1.0, -1.0, -1.0, 0.0f64);
    let land = land();
    while t < 90.0 {
        c.starter = s.n1 < 0.4 && t > 1.0;
        if idle > 0.0 && t > idle + 3.0 {
            c.throttle = 1.0;
        }
        s.step(DT, &c, &land);
        peak = m::max(peak, s.egt);
        if lit < 0.0 && s.run {
            lit = t;
        }
        if idle < 0.0 && s.n1 > 0.68 {
            idle = t;
        }
        if gov < 0.0 && s.rpm() > 0.985 && c.throttle == 1.0 {
            gov = t;
        }
        t += DT;
    }
    b.check(
        "cold start: light-off ~15% N1, idle, governed",
        lit > 0.0 && idle > lit && gov > idle && peak < 760.0,
        format!(
            "light-off {lit:.1} s, idle {idle:.1} s, 6600 rpm {gov:.1} s, EGT peak {peak:.0}°C, still on skids {}",
            s.landed
        ),
        "",
    );
    let mut hs = HueySim::new(G);
    hs.reset(Vector3::new(0.0, 1.84, 0.0), 0.0, true, -1.0);
    let mut hung = false;
    let mut t = 0.0;
    while t < 40.0 {
        let k = Ctl { coll: 0.0, pedal: 0.0, throttle: 0.15, starter: t < 6.0, ..ctl0() };
        hs.step(DT, &k, &land);
        if hs.hung {
            hung = true;
        }
        t += DT;
    }
    let mut ro = HueySim::new(G);
    ro.reset(Vector3::ZERO, 0.0, true, 0.0);
    let (mut grip, mut mx) = (0.18f64, 0.0f64);
    let mut t = 0.0;
    while t < 15.0 {
        grip = m::min(1.0, grip + 0.4 * DT);
        ro.step(DT, &Ctl { coll: 0.0, pedal: 0.0, throttle: grip, ..ctl0() }, &land);
        mx = m::max(mx, ro.rpm());
        t += DT;
    }
    b.check(
        "throttle roll-on from flight idle: governed, no overspeed",
        mx < 1.02 && ro.rpm() > 0.985,
        format!("peak NR {:.1}%, then {:.1}%", mx * 100.0, ro.rpm() * 100.0),
        "no overspeed past 339 rpm",
    );
    b.check(
        "starter released early: hung start",
        hung && hs.n1 < 0.45,
        format!("N1 {:.0}% EGT {:.0}°C", hs.n1 * 100.0, hs.egt),
        "",
    );
    b.done();
}

#[test]
fn skids() {
    let mut b = Bench { pass: 0, fail: vec![] };
    let land = land();
    let mut h = HueySim::new(G);
    h.reset(Vector3::new(3.0, 0.0, 4.0), 0.5, true, 0.0);
    h.step(DT, &Ctl { coll: 0.0, pedal: 0.0, ..ctl0() }, &land);
    let p0 = h.pos;
    fly(&mut h, 15.0, |_, _| Ctl { coll: 0.0, pedal: 0.0, throttle: 1.0, ..ctl0() }, &land, none);
    b.check(
        "parked at flight rpm, collective down: holds still",
        h.landed && h.pos.distance_to(p0) < 0.12,
        format!("drift {:.3} m, NR {:.0}%", h.pos.distance_to(p0), h.rpm() * 100.0),
        "",
    );
    // a moving, turning deck
    let deck = Cell::new((0.0f64, 0.0f64, 0.0f64)); // x, z, yaw
    let (sp, w) = (9.0, 0.02);
    let gy = |x: f64, z: f64| {
        let (dx, dz, _) = deck.get();
        if m::hypot2(x - dx, z - dz) < 40.0 { 8.0 } else { -500.0 }
    };
    let sv = |_: f64, _: f64| {
        let (dx, dz, yaw) = deck.get();
        Some(SurfVel { vx: -m::sin(yaw) * sp, vy: 0.0, vz: -m::cos(yaw) * sp, w, cx: dx, cz: dz })
    };
    let env = Env { ground_y: &gy, water: &|_, _| false, surf_vel: Some(&sv), mods: None, fuel: None, ext: None };
    let mut d = HueySim::new(G);
    d.reset(Vector3::new(5.0, 8.0 + 1.84, 6.0), 0.0, true, 1.0);
    let rel0 = [d.pos.x - 0.0, d.pos.z - 0.0];
    let mut t = 0.0;
    while t < 20.0 {
        d.step(DT, &Ctl { coll: 0.0, pedal: 0.0, ..ctl0() }, &env);
        let (mut x, mut z, mut yaw) = deck.get();
        x += -m::sin(yaw) * sp * DT;
        z += -m::cos(yaw) * sp * DT;
        yaw += w * DT;
        deck.set((x, z, yaw));
        t += DT;
    }
    let (x, z, yaw) = deck.get();
    let (co, si) = (m::cos(yaw), m::sin(yaw));
    let lx = (d.pos.x - x) * co - (d.pos.z - z) * si;
    let lz = (d.pos.x - x) * si + (d.pos.z - z) * co;
    let slid = m::hypot2(lx - rel0[0], lz - rel0[1]);
    b.check("rides a moving, turning deck", slid < 0.4 && d.landed, format!("slid {slid:.2} m in 20 s"), "");
    // lift off with the collective
    let mut l = HueySim::new(G);
    l.reset(Vector3::ZERO, 0.0, true, 1.0);
    let mut off = -1.0;
    fly(
        &mut l,
        8.0,
        |_, t| Ctl { coll: m::min(0.48, t * 0.12), pedal: -0.22, ..ctl0() },
        &land,
        |h, t, _| {
            if off < 0.0 && !h.landed && h.agl > 0.3 {
                off = t;
            }
        },
    );
    b.check("lift-off with the collective", off > 0.0, format!("airborne at {off:.1} s, {:.1} m", l.agl), "");
    b.done();
}

#[test]
fn hover_derivatives() {
    let mut b = Bench { pass: 0, fail: vec![] };
    // der(ax, d): rate step, controls frozen, 0.25 s
    let rd = |ax: usize, key: &str, d: f64| {
        let (mut h, p) = base();
        let c = p.ctl;
        match ax {
            0 => h.w.x += d,
            1 => h.w.y += d,
            _ => h.w.z += d,
        }
        let s1 = state(&h);
        for _ in 0..15 {
            h.step(DT, &c, &sea());
        }
        let s2 = state(&h);
        let k = |s: &St| match key {
            "r" => s.r,
            "p" => s.p,
            _ => s.q,
        };
        (k(&s2) - k(&s1)) / 0.25 / (k(&s1) - 0.0)
    };
    let (nr, lp, mq) = (rd(1, "r", -0.1), rd(2, "p", -0.1), rd(0, "q", 0.1));
    println!("   decay rates (1/s): Nr {nr:.2} (H -0.71)  Lp {lp:.2} (H -0.57)  Mq {mq:.2} (H -0.19)");
    b.check("yaw damping Nr in the hover", nr < -0.3 && nr > -2.5, format!("{nr:.2} /s"), "-0.71 (H, bar on)");
    b.done();
}
