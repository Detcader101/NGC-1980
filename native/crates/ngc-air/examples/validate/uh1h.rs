//! UH-1H rows. Sources (native/tools/flightdata/SOURCES.md):
//! - TM: TM 55-1520-210-10, Operator's Manual UH-1H/V, 15 Feb 1988 with Change 19 (charts derived from YUH-1H flight
//!   test ASTA-TDR 66-04). Chart values marked "read" are read off the scan by pixel (the method is in the findings
//!   file; checked against the chart's own printed example to 0.25 psi).
//! - H: Heffley et al., NASA CR-3144 (1979), Table V-3 (UH-1H trims and derivatives, 3629 kg, sea level, mid CG,
//!   from Bell's math model, not flight measurement), Fig. V-2 (control travel).
//! - AEFA: USAAEFA Project 78-?? "Fuel Conservation Evaluation of US Army Helicopters, Part 3: UH-1H Flight Testing"
//!   (DTIC ADA125667), para 14 and Figure A.
use crate::hueypilot::{self as hp, Pilot};
use crate::{Model, Row, Tol};
use ngc_air::huey::{Air as HAir, Ctl, Env, HueySim, Tune, uh1h as U};
use ngc_core::three::{Quaternion, Vector3};

const LB: f64 = 2.20462;
const KT: f64 = 1.0 / 1.94384;
const FT: f64 = 0.3048;
const RPM_314: f64 = 314.0 / 324.0;

/// The test condition: pressure altitude (ft) and free air temperature (deg C). The exact port flies everything in
/// ISA sea-level air whatever is asked (hueyfm.js `const RHO = 1.225`).
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub pa_ft: f64,
    pub oat_c: f64,
}
pub const SL: Air = Air { pa_ft: 0.0, oat_c: 15.0 };

/// The option set the bench validates (and the program should pass), in the condition's air. FIT selects a
/// candidate from the environment for the fits documented in the findings file.
pub fn native(air: Air) -> Tune {
    let mut t = Tune::native(HAir::isa(air.pa_ft, air.oat_c));
    if let Ok(v) = std::env::var("FIT") {
        for kv in v.split(',') {
            let mut it = kv.split('=');
            let (k, x) = (it.next().unwrap_or(""), it.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(f64::NAN));
            match k {
                "d1" => t.d1 = x,
                "mk" => t.mach_k = x,
                "mdd" => t.mach_dd = x,
                "pw" => {
                    t.power = x;
                    t.lapse = true;
                }
                "lt" => t.lapse_theta = x,
                "ff" => t.t53_fuel = x > 0.0,
                // heli-edge1 (findings/native-heli-edge.md)
                "d3" => t.d3_fwd = x,
                "prof" => t.prof_mu = x,
                _ => {}
            }
        }
    }
    t
}

/// A helicopter in the air at a gross weight (lb), height above the ground below it (m), forward speed (m/s).
fn sim(model: Model, air: Air, gw_lb: f64, y: f64, speed: f64) -> HueySim {
    let mut h = HueySim::new(hp::G);
    if model == Model::Native {
        h.tune = native(air);
    }
    h.reset(Vector3::new(0.0, y, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -speed);
    h.fuel_kg = gw_lb / LB - U::MASS_OP;
    h.c.coll = 0.42;
    h
}

/// What a trimmed point averages over its last seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pt {
    pub coll: f64,
    pub ped: f64,
    pub pitch: f64,
    pub roll: f64,
    pub psi: f64,
    pub shp: f64,
    pub ff_lbh: f64,
    pub vz: f64,
    pub u: f64,
    pub rpm: f64,
    pub n1: f64,
    pub stall: f64,
}

/// Fly with the bench autopilot (tools/hueypilot.mjs's, ported in tests/hueypilot): ground speed `kt`, heading 0, no
/// drift, height held at `hold_y` (m) through the vertical-speed target, rotor rpm `rpm` through the governor beep.
/// `rpm_coll`: the collective holds the rotor rpm instead (autorotation), with the throttle cut.
fn fly_trim(h: &mut HueySim, env: &Env, kt: f64, hold_y: Option<f64>, rpm: f64, rpm_coll: bool, secs: f64) -> Pt {
    let mut p: Pilot = hp::pilot(hp::PO { v: kt * KT, ..Default::default() });
    p.ctl.beep = rpm - 1.0;
    let mut ic = 0.1;
    let avg = 8.0;
    let mut acc = Pt::default();
    let mut n = 0.0;
    let mut t = 0.0;
    while t < secs {
        if let Some(y) = hold_y {
            p.vz = hp::clamp((y - h.pos.y) * 0.5, -2.0, 2.0);
        }
        let mut c = p.step(h, hp::DT);
        if rpm_coll {
            c.throttle = 0.0;
            ic = hp::clamp(ic + (h.rpm() - rpm) * 1.5 * hp::DT, 0.0, 1.0);
            c.coll = hp::clamp(ic + (h.rpm() - rpm) * 2.0, 0.0, 1.0);
        }
        h.step(hp::DT, &c, env);
        if h.dead.is_some() {
            return Pt { psi: f64::NAN, ..acc };
        }
        if t > secs - avg {
            let s = hp::state(h);
            n += 1.0;
            acc.coll += hp::root_deg(h.c.coll);
            acc.ped += hp::tail_deg(h.c.ped);
            acc.pitch += hp::deg(s.pitch);
            acc.roll += hp::deg(s.roll);
            acc.psi += h.torque;
            acc.shp += h.q_eng * h.omega / 745.7;
            acc.ff_lbh += h.fuel_flow * 3600.0 * LB;
            acc.vz += h.vel.y;
            acc.u += s.u;
            acc.rpm += h.rpm();
            acc.n1 += h.n1;
            acc.stall += h.stall;
        }
        t += hp::DT;
    }
    for x in [
        &mut acc.coll,
        &mut acc.ped,
        &mut acc.pitch,
        &mut acc.roll,
        &mut acc.psi,
        &mut acc.shp,
        &mut acc.ff_lbh,
        &mut acc.vz,
        &mut acc.u,
        &mut acc.rpm,
        &mut acc.n1,
        &mut acc.stall,
    ] {
        *x /= n;
    }
    acc
}

/// Level flight out of ground effect (over the bench's sea, 500 m below).
fn level(model: Model, air: Air, gw: f64, kt: f64, rpm: f64) -> Pt {
    let mut h = sim(model, air, gw, 0.0, kt * KT);
    fly_trim(&mut h, &hp::sea(), kt, Some(0.0), rpm, false, 45.0)
}
/// Hover with the skids `skid_ft` above flat dry ground.
fn hover_ige(model: Model, air: Air, gw: f64, skid_ft: f64) -> Pt {
    let y = U::SKID_Z + skid_ft * FT;
    let mut h = sim(model, air, gw, y, 0.0);
    fly_trim(&mut h, &hp::land(), 0.0, Some(y), 1.0, false, 45.0)
}

/// The most torque the engine gives at the condition: hover IGE, collective raised until the gas producer is at its
/// stop (or the rotor droops), read the torque at the stop. Flown: the collective is ramped up slowly from the trim
/// in 2 ft hover while the airframe is held (the torque, not the climb, is wanted).
fn torque_available(model: Model, air: Air) -> f64 {
    let gw = 8000.0;
    let y = U::SKID_Z + 2.0 * FT;
    let mut h = sim(model, air, gw, y, 0.0);
    let env = hp::land();
    let _ = fly_trim(&mut h, &env, 0.0, Some(y), 1.0, false, 20.0);
    let mut best: f64 = 0.0;
    let mut c = Ctl { coll: h.c.coll, pedal: h.c.ped, ..hp::ctl0() };
    let mut t = 0.0;
    while t < 20.0 {
        let (pos, vel, q, w) = (h.pos, h.vel, h.q, h.w);
        c.coll = (c.coll + 0.05 * hp::DT).min(1.0);
        h.step(hp::DT, &c, &env);
        (h.pos, h.vel, h.q, h.w) = (pos, vel, q, w);
        if h.rpm() > 0.985 {
            best = best.max(h.torque);
        }
        t += hp::DT;
    }
    best
}

// ------------------------------------------------------------------ small-perturbation derivatives (held airframe)
/// Body rates FRD from the sim's three-body `w` (x pitch up, y yaw left, z roll left).
fn pqr(h: &HueySim) -> [f64; 3] {
    [-h.w.z, h.w.x, -h.w.y]
}
fn body_vel(h: &HueySim) -> Vector3 {
    ngc_air::to_f(h.vel.apply_quaternion(h.q.invert()))
}
fn set_body_vel(h: &mut HueySim, vf: Vector3) {
    h.vel = ngc_air::from_f(vf).apply_quaternion(h.q);
}
/// Hold the airframe still (position, attitude, velocity, rates and the stabilizer bar, as Heffley's bar-off
/// derivatives) for `secs` while the rotor, inflow and engine settle to the perturbed condition.
fn hold(h: &mut HueySim, c: &Ctl, env: &Env, secs: f64) {
    let dt = 1.0 / 240.0;
    let mut t = 0.0;
    while t < secs {
        let (pos, vel, q, w, bx, by): (Vector3, Vector3, Quaternion, Vector3, f64, f64) =
            (h.pos, h.vel, h.q, h.w, h.bx, h.by);
        h.step(dt, c, env);
        (h.pos, h.vel, h.q, h.w, h.bx, h.by) = (pos, vel, q, w, bx, by);
        t += dt;
    }
}
/// The airframe's accelerations over one 1/240 s substep: [u' v' w' p' q' r'] in FRD body axes.
fn accel(h: &HueySim, c: &Ctl, env: &Env) -> [f64; 6] {
    let dt = 1.0 / 240.0;
    let mut g = h.clone();
    let v0 = body_vel(&g);
    let w0 = pqr(&g);
    g.step(dt, c, env);
    let v1 = ngc_air::to_f(g.vel.apply_quaternion(h.q.invert()));
    let w1 = pqr(&g);
    [
        (v1.x - v0.x) / dt,
        (v1.y - v0.y) / dt,
        (v1.z - v0.z) / dt,
        (w1[0] - w0[0]) / dt,
        (w1[1] - w0[1]) / dt,
        (w1[2] - w0[2]) / dt,
    ]
}
#[derive(Clone, Copy)]
#[allow(dead_code)]
enum Pert {
    U,
    V,
    W,
    P,
    Q,
    R,
    /// collective (cm), longitudinal cyclic (cm, + forward), lateral (cm, + right), pedal (cm, + left)
    Coll,
    Lon,
    Lat,
    Ped,
}
/// d(axis)/d(pert) by central difference about a trimmed state, the rotor settled at each side on a held airframe.
fn deriv(trimmed: &HueySim, ctl: &Ctl, env: &Env, pert: Pert, axis: usize) -> f64 {
    let d = match pert {
        Pert::U | Pert::V | Pert::W => 0.5,
        Pert::P | Pert::Q | Pert::R => 0.05,
        _ => 0.6,
    };
    let side = |s: f64| {
        let mut h = trimmed.clone();
        let mut c = *ctl;
        let mut vf = body_vel(&h);
        match pert {
            Pert::U => vf.x += s * d,
            Pert::V => vf.y += s * d,
            Pert::W => vf.z += s * d,
            Pert::P => h.w.z -= s * d,
            Pert::Q => h.w.x += s * d,
            Pert::R => h.w.y -= s * d,
            Pert::Coll => c.coll += s * d / 27.2,
            Pert::Lon => c.cy -= s * d / 16.5,
            Pert::Lat => c.cx += s * d / 16.5,
            Pert::Ped => c.pedal -= s * d / 8.25,
        }
        if matches!(pert, Pert::U | Pert::V | Pert::W) {
            set_body_vel(&mut h, vf);
        }
        hold(&mut h, &c, env, 0.6);
        accel(&h, &c, env)[axis]
    };
    (side(1.0) - side(-1.0)) / (2.0 * d)
}
/// A trimmed state for the derivatives: Heffley's mass (3629 kg), level flight at `kt` out of ground effect.
fn trimmed(model: Model, kt: f64) -> (HueySim, Ctl) {
    let mut h = sim(model, SL, 8000.0, 0.0, kt * KT);
    let env = hp::sea();
    let mut p: Pilot = hp::pilot(hp::PO { v: kt * KT, ..Default::default() });
    let mut t = 0.0;
    let mut c = p.ctl;
    while t < 40.0 {
        p.vz = hp::clamp(-h.pos.y * 0.5, -2.0, 2.0);
        c = p.step(&h, hp::DT);
        h.step(hp::DT, &c, &env);
        t += hp::DT;
    }
    // freeze at the trimmed controls: the servos' outputs, the pilot's last command
    (h, c)
}

pub fn rows(model: Model) -> Vec<Row> {
    use Tol::*;
    let mut v = Vec::new();
    let m = model;

    // ---------------------------------------------------------------- trims (Heffley Table V-3, 3629 kg, SL, mid CG)
    // case: (kt, theta deg, collective root deg (BMR), tail rotor pitch deg (BTR), phi deg)
    let cases: [(&str, f64, f64, f64, f64, f64); 7] = [
        ("122", 0.0, 4.04, 14.51, 6.44, -1.07),
        ("124", 20.0, 3.70, 13.57, 4.59, -0.86),
        ("125", 40.0, 4.15, 12.76, 2.71, -0.68),
        ("126", 60.0, 3.91, 12.58, 2.10, -0.65),
        ("127", 80.0, 3.56, 12.81, 2.07, -0.73),
        ("128", 100.0, 3.02, 13.42, 2.41, -0.94),
        ("129", 120.0, 2.22, 14.46, 3.03, -1.29),
    ];
    let srcs: [&str; 7] = [
        "H CR-3144 Tab V-3 case 122",
        "H CR-3144 Tab V-3 case 124",
        "H CR-3144 Tab V-3 case 125",
        "H CR-3144 Tab V-3 case 126",
        "H CR-3144 Tab V-3 case 127",
        "H CR-3144 Tab V-3 case 128",
        "H CR-3144 Tab V-3 case 129",
    ];
    for (i, &(_case, kt, th, bmr, btr, phi)) in cases.iter().enumerate() {
        let p = level(m, SL, 8000.0, kt, 1.0);
        let at = if kt == 0.0 { "hover OGE".to_string() } else { format!("{kt:.0} kt level") };
        let ids: [&'static str; 4] = match i {
            0 => ["trim.h.pitch", "trim.h.coll", "trim.h.tr", "trim.h.roll"],
            1 => ["trim.20.pitch", "trim.20.coll", "trim.20.tr", "trim.20.roll"],
            2 => ["trim.40.pitch", "trim.40.coll", "trim.40.tr", "trim.40.roll"],
            3 => ["trim.60.pitch", "trim.60.coll", "trim.60.tr", "trim.60.roll"],
            4 => ["trim.80.pitch", "trim.80.coll", "trim.80.tr", "trim.80.roll"],
            5 => ["trim.100.pitch", "trim.100.coll", "trim.100.tr", "trim.100.roll"],
            _ => ["trim.120.pitch", "trim.120.coll", "trim.120.tr", "trim.120.roll"],
        };
        let g = "trim (8000 lb, SL)";
        v.push(Row::new(ids[0], g, format!("{at}: pitch attitude"), th, "deg", Abs(1.5), srcs[i], Some(p.pitch)));
        v.push(Row::new(
            ids[1],
            g,
            format!("{at}: collective, root pitch"),
            bmr,
            "deg",
            Abs(1.0),
            srcs[i],
            Some(p.coll),
        ));
        v.push(Row::new(ids[2], g, format!("{at}: tail rotor pitch"), btr, "deg", Abs(1.5), srcs[i], Some(p.ped)));
        if kt == 0.0 || kt == 100.0 {
            v.push(Row::new(
                ids[3],
                g,
                format!("{at}: roll attitude (+ right)"),
                phi,
                "deg",
                Abs(1.5),
                srcs[i],
                Some(p.roll),
            ));
        }
    }

    // ---------------------------------------------------------------- hover power (TM Fig 7-3 sheet 2, SL 15 C)
    const F73: &str = "TM Fig 7-3 sh 2 (read)";
    let g = "hover torque (SL 15 C)";
    for &(id, gw, ft, publ) in &[
        ("hov.oge.7000", 7000.0, 0.0, 31.3),
        ("hov.oge.8000", 8000.0, 0.0, 36.9),
        ("hov.oge.9000", 9000.0, 0.0, 42.9),
        ("hov.oge.9500", 9500.0, 0.0, 46.0),
        ("hov.ige2.7000", 7000.0, 2.0, 25.8),
        ("hov.ige2.8000", 8000.0, 2.0, 29.9),
        ("hov.ige2.9000", 9000.0, 2.0, 34.3),
        ("hov.ige2.9500", 9500.0, 2.0, 36.5),
    ] {
        let p = if ft == 0.0 { level(m, SL, gw, 0.0, 1.0) } else { hover_ige(m, SL, gw, ft) };
        let at = if ft == 0.0 { "OGE".to_string() } else { format!("IGE {ft:.0} ft skid height") };
        v.push(Row::new(id, g, format!("hover {at}, {gw:.0} lb: torque"), publ, "psi", Rel(0.05), F73, Some(p.psi)));
    }
    // ground effect at 8000 lb: 9000 lb row of the chart, 5 / 10 ft
    for &(id, ft, publ) in &[("hov.ige5.9000", 5.0, 36.9), ("hov.ige10.9000", 10.0, 39.7)] {
        let p = hover_ige(m, SL, 9000.0, ft);
        v.push(Row::new(
            id,
            g,
            format!("hover IGE {ft:.0} ft skid height, 9000 lb: torque"),
            publ,
            "psi",
            Rel(0.05),
            F73,
            Some(p.psi),
        ));
    }

    // ---------------------------------------------------------------- level flight (TM Fig 7-6 sheet 13, SL 15 C, 314 rpm)
    const F76: &str = "TM Fig 7-6 sh 13 (read)";
    let g = "level flight (SL 15 C, 314 rpm)";
    let mut bucket: Vec<(f64, f64)> = Vec::new();
    for &(id, gw, kt, publ) in &[
        ("lvl.60.8000", 8000.0, 60.0, 19.9),
        ("lvl.90.8000", 8000.0, 90.0, 25.5),
        ("lvl.100.8000", 8000.0, 100.0, 29.7),
        ("lvl.110.8000", 8000.0, 110.0, 35.0),
        ("lvl.60.9500", 9500.0, 60.0, 23.5),
        ("lvl.90.9500", 9500.0, 90.0, 28.8),
        ("lvl.100.9500", 9500.0, 100.0, 32.8),
        ("lvl.110.9500", 9500.0, 110.0, 38.5),
    ] {
        let p = level(m, SL, gw, kt, RPM_314);
        v.push(Row::new(id, g, format!("{kt:.0} KTAS, {gw:.0} lb: torque"), publ, "psi", Rel(0.07), F76, Some(p.psi)));
    }
    for kt in [40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0] {
        bucket.push((kt, level(m, SL, 8000.0, kt, RPM_314).psi));
    }
    let vbe = bucket.iter().cloned().fold((0.0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a }).0;
    v.push(Row::new(
        "lvl.vbe.8000",
        g,
        "speed for least power (max R/C, max endurance), 8000 lb",
        57.0,
        "KTAS",
        Abs(8.0),
        "TM Fig 7-6 sh 13 MAX R/C line (read)",
        Some(vbe),
    ));
    // USAAEFA: W/sigma 7400 lb, 324 rpm, -11.4 to -6.0 C: flown at 7400 lb in air of sigma 1 at -8.7 C (2340 ft)
    let p = level(m, Air { pa_ft: 2340.0, oat_c: -8.7 }, 7400.0, 123.0, 1.0);
    v.push(Row::new(
        "lvl.vmax.shp",
        g,
        "123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: shaft power",
        1140.0,
        "shp",
        Rel(0.08),
        "AEFA ADA125667 para 14",
        Some(p.shp),
    ));
    v.push(Row::new(
        "lvl.vmax.ff",
        g,
        "123 KTAS, W/sigma 7400 lb, -8.7 C, 324 rpm: fuel flow",
        714.0,
        "lb/hr",
        Rel(0.08),
        "AEFA ADA125667 para 14",
        Some(p.ff_lbh),
    ));

    // ---------------------------------------------------------------- engine fuel flow vs the T53's calibration (AEFA Fig A)
    // SFC = 0.4933 + 2791 / SHP^1.4 lb/shp/hr at SL standard (the report's fit to the T53-L-13 calibration, 6600 rpm)
    let g = "T53 fuel flow";
    let sfc = |shp: f64| (0.4933 + 2791.0 / shp.powf(1.4)) * shp;
    let hov = level(m, SL, 8000.0, 0.0, 1.0);
    let cru = level(m, SL, 8000.0, 90.0, 1.0);
    v.push(Row::new(
        "ff.hover.8000",
        g,
        format!("at the model's hover OGE power, 8000 lb ({:.0} shp)", hov.shp),
        sfc(hov.shp),
        "lb/hr",
        Rel(0.06),
        "AEFA ADA125667 Fig A fit",
        Some(hov.ff_lbh),
    ));
    v.push(Row::new(
        "ff.cruise.8000",
        g,
        format!("at the model's 90 KTAS power, 8000 lb ({:.0} shp)", cru.shp),
        sfc(cru.shp),
        "lb/hr",
        Rel(0.06),
        "AEFA ADA125667 Fig A fit",
        Some(cru.ff_lbh),
    ));

    // on the ground at 11,000 ft, 0 C: flat pitch at 324 rpm, and engine idle (TM Fig 7-9 example)
    for &(id, idle, publ) in &[("ff.flat.11000", false, 265.0), ("ff.idle.11000", true, 223.0)] {
        let air = Air { pa_ft: 11000.0, oat_c: 0.0 };
        let mut h = sim(m, air, 8000.0, 0.0, 0.0);
        h.reset(Vector3::new(0.0, U::SKID_Z, 0.0), 0.0, true, 1.0);
        let env = hp::land();
        let c = Ctl { coll: 0.0, throttle: if idle { 0.18 } else { 1.0 }, ..hp::ctl0() };
        let (mut acc, mut n, mut t) = (0.0, 0.0, 0.0);
        while t < 30.0 {
            h.step(hp::DT, &c, &env);
            if t > 22.0 {
                acc += h.fuel_flow * 3600.0 * LB;
                n += 1.0;
            }
            t += hp::DT;
        }
        let what = if idle { "engine idle" } else { "flat pitch, 324 rpm" };
        v.push(Row::new(
            id,
            g,
            format!("on the ground, 11,000 ft, 0 C, {what}: fuel flow"),
            publ,
            "lb/hr",
            Rel(0.10),
            "TM Fig 7-9 example",
            Some(acc / n),
        ));
    }

    // ---------------------------------------------------------------- climb (TM Fig 7-8 example) and autorotation (Fig 9-2.1)
    let g = "climb, autorotation";
    {
        // 1200 fpm at the same airspeed and weight needs 12.5 psi more than level flight (the chart's example: 6000 lb;
        // the model's lightest is 6812 lb: flown at 7000 lb, the chart's excess-power line scales with weight)
        let gw = 7000.0;
        let kt = 60.0;
        let lv = level(m, SL, gw, kt, RPM_314);
        let mut h = sim(m, SL, gw, 0.0, kt * KT);
        let mut p: Pilot = hp::pilot(hp::PO { v: kt * KT, ..Default::default() });
        p.ctl.beep = RPM_314 - 1.0;
        p.vz = 1200.0 / ngc_air::huey::FPM;
        let env = hp::sea();
        let mut acc = 0.0;
        let mut n = 0.0;
        let mut t = 0.0;
        while t < 40.0 {
            let c = p.step(&h, hp::DT);
            h.step(hp::DT, &c, &env);
            if t > 32.0 {
                acc += h.torque;
                n += 1.0;
            }
            t += hp::DT;
        }
        let publ = 12.5 * gw / 6000.0;
        v.push(Row::new(
            "climb.1200",
            g,
            "1200 fpm climb at 60 KTAS, 7000 lb: torque above level flight",
            publ,
            "psi",
            Rel(0.15),
            "TM Fig 7-8 example (6000 lb: 12.5 psi), x W",
            Some(acc / n - lv.psi),
        ));
    }
    {
        let mut h = sim(m, SL, 8000.0, 300.0, 80.0 * KT);
        let p = fly_trim(&mut h, &hp::sea(), 80.0, None, RPM_314, true, 30.0);
        let rod = -p.vz * ngc_air::huey::FPM;
        v.push(Row::new(
            "auto.80.rod",
            g,
            "autorotation 80 KIAS, 314 rotor rpm: rate of descent",
            1725.0,
            "fpm",
            Rel(0.10),
            "TM Fig 9-2.1 example",
            Some(rod),
        ));
        v.push(Row::new(
            "auto.80.glide",
            g,
            "autorotation 80 KIAS, 314 rotor rpm: glide ratio",
            4.5,
            ":1",
            Rel(0.10),
            "TM Fig 9-2.1 example",
            Some(p.u / -p.vz),
        ));
    }

    // ---------------------------------------------------------------- derivatives (Heffley Table V-3, bar off, SI)
    let g = "derivatives (held airframe, bar held)";
    let env = hp::sea();
    for &(kt, case) in &[(0.0, "122"), (60.0, "126"), (100.0, "128")] {
        let (h, c) = trimmed(m, kt);
        let at = if kt == 0.0 {
            "hover"
        } else if kt == 60.0 {
            "60 kt"
        } else {
            "100 kt"
        };
        let src: &'static str = match case {
            "122" => "H CR-3144 Tab V-3 case 122",
            "126" => "H CR-3144 Tab V-3 case 126",
            _ => "H CR-3144 Tab V-3 case 128",
        };
        let (zw, mq, lp, nr) = match case {
            "122" => (-0.3850, -0.1900, -0.5720, -0.7094),
            "126" => (-0.8757, -0.5230, -1.1266, -1.2827),
            _ => (-0.9963, -0.7012, -1.0889, -1.7052),
        };
        let ids: [&'static str; 4] = match case {
            "122" => ["der.h.Zw", "der.h.Mq", "der.h.Lp", "der.h.Nr"],
            "126" => ["der.60.Zw", "der.60.Mq", "der.60.Lp", "der.60.Nr"],
            _ => ["der.100.Zw", "der.100.Mq", "der.100.Lp", "der.100.Nr"],
        };
        v.push(Row::new(
            ids[0],
            g,
            format!("{at}: Zw heave damping"),
            zw,
            "1/s",
            Rel(0.30),
            src,
            Some(deriv(&h, &c, &env, Pert::W, 2)),
        ));
        v.push(Row::new(
            ids[1],
            g,
            format!("{at}: Mq pitch damping"),
            mq,
            "1/s",
            Rel(0.30),
            src,
            Some(deriv(&h, &c, &env, Pert::Q, 4)),
        ));
        v.push(Row::new(
            ids[2],
            g,
            format!("{at}: L'p roll damping"),
            lp,
            "1/s",
            Rel(0.30),
            src,
            Some(deriv(&h, &c, &env, Pert::P, 3)),
        ));
        v.push(Row::new(
            ids[3],
            g,
            format!("{at}: N'r yaw damping"),
            nr,
            "1/s",
            Rel(0.30),
            src,
            Some(deriv(&h, &c, &env, Pert::R, 5)),
        ));
        if kt == 0.0 {
            // control power per cm of cockpit travel (Fig V-2: collective 27.2 cm, cyclic 33.0 cm, pedals 16.5 cm)
            let cases: [(&'static str, &str, f64, Pert, usize); 4] = [
                ("der.h.Zdc", "Z per cm collective", -1.1729, Pert::Coll, 2),
                ("der.h.Mdb", "M per cm cyclic forward", -0.0666, Pert::Lon, 4),
                ("der.h.Lda", "L' per cm cyclic right", 0.2217, Pert::Lat, 3),
                ("der.h.Ndp", "N' per cm pedal (+ left)", -0.4712, Pert::Ped, 5),
            ];
            for (id, what, publ, pert, ax) in cases {
                v.push(Row::new(
                    id,
                    g,
                    format!("hover: {what}"),
                    publ,
                    "/s2/cm",
                    Rel(0.30),
                    src,
                    Some(deriv(&h, &c, &env, pert, ax)),
                ));
            }
        }
    }

    // ---------------------------------------------------------------- altitude and temperature (the TM's printed examples)
    let g = "density altitude (TM examples)";
    let p = hover_ige(m, Air { pa_ft: 2000.0, oat_c: -40.0 }, 8500.0, 2.0);
    v.push(Row::new(
        "alt.hov.2000",
        g,
        "hover IGE 2 ft, 8500 lb, 2000 ft, -40 C: torque required (chart 31.5 + cold correction 2.2)",
        33.7,
        "psi",
        Rel(0.05),
        "TM Fig 7-3 sh 2 example",
        Some(p.psi),
    ));
    // hover OGE at altitude, 8000 lb (TM Fig 7-3 sh 2 read by the same construction as the SL rows)
    for &(id, pa, oat, publ) in &[("alt.hov.6000", 6000.0, 15.0, 39.6), ("alt.hov.10000", 10000.0, 0.0, 34.75)] {
        let gw = if pa > 8000.0 { 7000.0 } else { 8000.0 };
        let p = level(m, Air { pa_ft: pa, oat_c: oat }, gw, 0.0, 1.0);
        v.push(Row::new(
            id,
            g,
            format!("hover OGE, {gw:.0} lb, {pa:.0} ft, {oat:.0} C: torque"),
            publ,
            "psi",
            Rel(0.05),
            "TM Fig 7-3 sh 2 (read)",
            Some(p.psi),
        ));
    }
    let a10 = Air { pa_ft: 10000.0, oat_c: 15.0 };
    v.push(Row::new(
        "alt.tqa.10000",
        g,
        "max torque available (30 min), 10,000 ft, 15 C",
        36.0,
        "psi",
        Rel(0.06),
        "TM Fig 7-2 example",
        Some(torque_available(m, a10)),
    ));
    let a106 = Air { pa_ft: 10600.0, oat_c: 10.0 };
    let need = hover_ige(m, a106, 8500.0, 2.0).psi;
    v.push(Row::new(
        "alt.ceil.10600",
        g,
        "hover ceiling: 8500 lb at 2 ft, 10,600 ft, 10 C: torque available - required",
        0.0,
        "psi",
        Abs(2.5),
        "TM Fig 7-3 sh 1 example",
        Some(torque_available(m, a106) - need),
    ));
    for &(id, pa, publ, ffp) in &[("alt.cru.4000", 4000.0, 41.2, 582.0), ("alt.cru.6000", 6000.0, 40.2, 558.0)] {
        let air = Air { pa_ft: pa, oat_c: -30.0 };
        let p = level(m, air, 9000.0, 100.0, RPM_314);
        v.push(Row::new(
            id,
            g,
            format!("100 KTAS, 9000 lb, {pa:.0} ft, -30 C: torque"),
            publ,
            "psi",
            Rel(0.07),
            "TM Fig 7-6 example",
            Some(p.psi),
        ));
        let idf: &'static str = if pa == 4000.0 { "alt.ff.4000" } else { "alt.ff.6000" };
        v.push(Row::new(
            idf,
            g,
            format!("100 KTAS, 9000 lb, {pa:.0} ft, -30 C: fuel flow"),
            ffp,
            "lb/hr",
            Rel(0.07),
            "TM Fig 7-6 example",
            Some(p.ff_lbh),
        ));
    }
    v
}
