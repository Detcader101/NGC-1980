//! Goals 1-2 of the models-audit-air brief: each aircraft's silhouette against its traced drawing, per view, with
//! the stations compared as the JS fits compared them (tools/blueprint/<type>/fitall.mjs: the same bands). Shared by
//! `examples/fit.rs` (prints, writes overlays) and `tests/fit.rs` (pins the numbers).
#![allow(dead_code)]

use ngc_geo::Model;
use ngc_models_air::measure::{Fit, Mask, Soup, Tri, View, front_spans, mask_for, side_spans, top_spans};
use ngc_models_air::*;

/// Pixels per metre of the masks (the drawings were traced at 74-111 px/m; 100 keeps the comparison at their grain).
pub const S: f64 = 100.0;

pub struct Aircraft {
    pub name: &'static str,
    /// the overall length the gaps are given as a share of
    pub length: f64,
    /// the trace frame -> the model frame: z + dz, y + dy
    pub dz: f64,
    pub dy: f64,
    pub side: &'static [(f64, Option<f64>, Option<f64>)],
    pub top: &'static [(f64, Option<f64>)],
    pub front: &'static [(f64, Option<f64>, Option<f64>)],
    /// mesh paths left out of the body masks (rotors, gear, stores, crew, effects)
    pub exclude: &'static [&'static str],
    pub keep_side: fn(f64) -> bool,
    pub keep_top: fn(f64) -> bool,
    pub keep_front: fn(f64) -> bool,
    /// a clip on the body's triangles (parts merged into one mesh with the body: skids, pylons)
    pub clip: fn(&Tri) -> bool,
    /// compare by the run through the traced span (side, top, front), else by the extreme outline
    pub runs: [bool; 3],
    /// the front view compares by run only above this y (fit.mjs --front-runs-above)
    pub runs_above: f64,
    /// the models to fit: (variant name, build for the side / front views, build for the top view)
    pub builds: fn() -> Vec<(&'static str, Model, Model)>,
}

fn all(_: f64) -> bool {
    true
}
fn none(_: f64) -> bool {
    false
}

fn rnd() -> impl FnMut() -> f64 {
    let mut seed = 0.5f64;
    move || {
        seed = (seed * 9301.0 + 49297.0) % 233280.0 / 233280.0;
        seed
    }
}

fn huey() -> Vec<(&'static str, Model, Model)> {
    let a = hueyhifi::build_huey_hifi(&hueymodel::HUEY).model;
    let mut v = vec![("port", a.clone(), a)];
    v.extend(crate_native_huey());
    v
}
fn hornet() -> Vec<(&'static str, Model, Model)> {
    let a = jetmodel::build_jet_mesh(1, None).model;
    let mut v = vec![("port", a.clone(), a)];
    v.extend(crate_native_hornet());
    v
}
fn tomcat() -> Vec<(&'static str, Model, Model)> {
    let a = tomcatmodel::build_tomcat_model(201);
    let mut b = tomcatmodel::build_tomcat_model(201);
    b.animate(&tomcatmodel::TomcatLook { sweep: 68.0, ..Default::default() }, 0.0, 0.0, false);
    vec![("port", a.model, b.model)]
}
fn ch46() -> Vec<(&'static str, Model, Model)> {
    let a = ch46model::build_ch46_mesh(&Default::default(), &mut rnd()).model;
    vec![("port", a.clone(), a)]
}
fn c130() -> Vec<(&'static str, Model, Model)> {
    let a = c130model::build_c130_mesh(&c130model::CREW_HEADS).model;
    vec![("port", a.clone(), a)]
}
fn sr71() -> Vec<(&'static str, Model, Model)> {
    let mut s = sr71model::build_sr71_model("17964");
    s.animate(&sr71model::Sr71Look { gear: 0.0, ..Default::default() }, 0.0, 0.0, false);
    vec![("port", s.model.clone(), s.model)]
}

fn ah1t() -> Vec<(&'static str, Model, Model)> {
    let a = ah1tmodel::build_ah1t().model;
    vec![("native", a.clone(), a)]
}

fn ch53d() -> Vec<(&'static str, Model, Model)> {
    let a = ch53dmodel::build_ch53d().model;
    vec![("native", a.clone(), a)]
}

/// The native refits (goal 3), when they exist.
fn crate_native_huey() -> Vec<(&'static str, Model, Model)> {
    let a = hueyrefit::build_huey_hifi_native(&hueymodel::HUEY).model;
    vec![("native", a.clone(), a)]
}
fn crate_native_hornet() -> Vec<(&'static str, Model, Model)> {
    vec![]
}

const COMMON: &[&str] = &["pitot", "Glow", "glow", "Flame", "flame", "shockDiamond", "muzzleFlash", "trDisc", "Disc"];

pub const AIRCRAFT: &[Aircraft] = &[
    Aircraft {
        name: "uh1h",
        length: 12.624,
        dz: 0.0,
        dy: 0.0,
        side: &uh1trace::SIDE,
        top: &uh1trace::TOP,
        front: &uh1trace::FRONT,
        exclude: &[
            "mast",
            "rotorHub",
            "tailRotor",
            "doorGun",
            "rocket",
            "pilot",
            "gunner",
            "crewChief",
            "elevator",
            "exhaust",
            "cargoDoor",
        ],
        keep_side: |z| z < 6.9,
        keep_top: |z| z < 7.7,
        keep_front: |y| y > -1.4,
        runs: [true, true, true],
        runs_above: f64::NEG_INFINITY,
        clip: |t| t.p.iter().all(|p| p.y > -1.45 && p.x.abs() < 1.32),
        builds: huey,
    },
    Aircraft {
        name: "fa18a",
        length: 17.07,
        dz: 0.0,
        dy: 0.0,
        side: &fa18trace::SIDE,
        top: &fa18trace::TOP,
        front: &fa18trace::FRONT,
        exclude: &["Gear", "gear", "aim", "AIM", "mk82", "Mk82", "pylon", "Pylon", "store", "tank"],
        keep_side: |z| z <= 6.0,
        keep_top: |z| !(2.20..=2.29).contains(&z),
        keep_front: |y| (0.48..=1.36).contains(&y) || (-0.72..=-0.25).contains(&y),
        runs: [false, true, true],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: hornet,
    },
    Aircraft {
        name: "f14a",
        length: 18.821,
        dz: 0.0,
        dy: 0.0,
        side: &f14trace::SIDE,
        top: &f14trace::TOP,
        front: &f14trace::FRONT,
        exclude: &[
            "Gear",
            "gear",
            "phoenix",
            "sidewinder",
            "sparrow",
            "Pallet",
            "Rail",
            "rail",
            "Pylon",
            "pylon",
            "strobe",
            "skinLOD2",
        ],
        keep_side: all,
        keep_top: |z| z <= 6.5,
        keep_front: |y| (0.15..=0.89).contains(&y) || (-1.45..=-1.0).contains(&y),
        runs: [false, false, true],
        runs_above: 0.1,
        clip: |_| true,
        builds: tomcat,
    },
    Aircraft {
        name: "ch46e",
        length: 13.92,
        dz: 0.0,
        dy: 0.0,
        side: &ch46trace::SIDE,
        top: &ch46trace::TOP,
        front: &[],
        exclude: &["rotor", "Rotor", "doorGun", "gunner", "nav", "beacon"],
        keep_side: all,
        keep_top: |z| z <= 6.15 && !(-5.6..=-4.6).contains(&z) && !(4.4..=5.6).contains(&z),
        keep_front: none,
        runs: [false, true, false],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: ch46,
    },
    Aircraft {
        name: "c130",
        length: 29.79,
        dz: 0.0,
        dy: 0.0,
        side: &c130trace::SIDE,
        top: &c130trace::TOP,
        front: &[],
        exclude: &[
            "prop", "Prop", "gear", "Gear", "antenna", "wing", "Wing", "tail", "Tail", "stab", "Stab", "nacelle",
            "Nacelle",
        ],
        keep_side: all,
        keep_top: all,
        keep_front: none,
        runs: [false, true, false],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: c130,
    },
    Aircraft {
        name: "sr71",
        length: 32.74,
        dz: -sr71geo::G::X_CG,
        dy: -sr71geo::G::Y_CG,
        side: &sr71trace::SIDE,
        top: &sr71trace::TOP,
        front: &sr71trace::FRONT,
        exclude: &["gear", "Gear", "burner", "pitot"],
        keep_side: all,
        keep_top: |z| !(16.9 - sr71geo::G::X_CG..=18.95 - sr71geo::G::X_CG).contains(&z),
        keep_front: |y| (1.8 - sr71geo::G::Y_CG..=2.95 - sr71geo::G::Y_CG).contains(&y),
        runs: [false, false, true],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: sr71,
    },
    Aircraft {
        // the roster's AH-1T (a native unit): NAVAIR 01-H1AAB-1 fig. 1-2; length = the nose to the fin's tip cut
        name: "ah1t",
        length: 13.83,
        dz: 0.0,
        dy: 0.0,
        side: &ah1ttrace::SIDE,
        top: &ah1ttrace::TOP,
        front: &ah1ttrace::FRONT,
        exclude: &[
            "mast",
            "rotorHub",
            "rotorDisc",
            "tailRotor",
            "trDisc",
            "skids",
            "tailSkid",
            "store",
            "wing",
            "elevator",
            "beacon",
            "nav",
            "decal",
            "turret",
        ],
        keep_side: |z| z > -4.79,
        keep_top: |z| z > -4.79,
        keep_front: |y| y > -1.0 && y < 1.0 && !(-0.62..=-0.08).contains(&y),
        runs: [true, true, false],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: ah1t,
    },
    // the roster's CH-53D (native unit, roster-air2): the Commons CC BY three-view, checked against SER 651195 and
    // NASA TM-81238. The pylon (built to TM-81238's tail rotor hub, 0.53 m lower than drawn) and the tail bumper are
    // left out of the side view; the top view's sponsons and engines are masked in the trace; the front view is
    // compared between the wheels and the upper fairing's shoulder (above: the rotor head and the pylon behind it).
    Aircraft {
        name: "ch53d",
        length: 20.40,
        dz: 0.0,
        dy: 0.0,
        side: &ch53dtrace::SIDE,
        top: &ch53dtrace::TOP,
        front: &ch53dtrace::FRONT,
        exclude: &[
            "mast",
            "rotorHub",
            "rotorDisc",
            "tailRotor",
            "trDisc",
            "trGearbox",
            "gear",
            "decal",
            "beacon",
            "nav",
            "stabilizer",
            "antenna",
            "interior",
            "troopSeats",
            "cockpit",
            "pylon",
        ],
        keep_side: |z| z > -6.1 && z < 11.0,
        keep_top: |z| z > -6.1 && z < 11.8,
        keep_front: |y| y > 0.62 && y < 3.45,
        runs: [true, true, false],
        runs_above: f64::NEG_INFINITY,
        clip: |_| true,
        builds: ch53d,
    },
];

pub struct ViewFit {
    pub view: &'static str,
    pub fit: Fit,
    pub mask: Mask,
    pub spans: Vec<(f64, f64, f64)>,
}

fn body(model: &mut Model, exclude: &[&str]) -> Soup {
    Soup::of(model, &|p: &str| !exclude.iter().chain(COMMON.iter()).any(|x| p.contains(x)))
}

/// Every variant's fits: (variant, [side, top, front]); writes `<dir>/<aircraft>-<variant>-<view>.png` overlays.
pub fn fit_aircraft(ac: &Aircraft, png: Option<&str>) -> Vec<(&'static str, Vec<ViewFit>)> {
    let shift = |s: Vec<(f64, f64, f64)>, du: f64, dv: f64| -> Vec<(f64, f64, f64)> {
        s.into_iter().map(|(u, a, b)| (u + du, a + dv, b + dv)).collect()
    };
    let side = shift(side_spans(ac.side), ac.dz, ac.dy);
    let top = shift(top_spans(ac.top), ac.dz, 0.0);
    let front: Vec<(f64, f64, f64)> = front_spans(ac.front).into_iter().map(|(y, a, b)| (y + ac.dy, a, b)).collect();
    let mut out = vec![];
    for (variant, mut m, mut mt) in (ac.builds)() {
        let s1 = body(&mut m, ac.exclude).retain(&ac.clip);
        let s2 = body(&mut mt, ac.exclude).retain(&ac.clip);
        let mut views = vec![];
        for (name, view, spans, soup, keep, runs) in [
            ("side", View::Side, &side, &s1, ac.keep_side, ac.runs[0]),
            ("top", View::Top, &top, &s2, ac.keep_top, ac.runs[1]),
            ("front", View::FrontRows, &front, &s1, ac.keep_front, ac.runs[2]),
        ] {
            if spans.is_empty() {
                continue;
            }
            let mask = mask_for(soup, view, spans, S, 0.5);
            let fit = if name == "front" && runs && ac.runs_above.is_finite() {
                let hi = mask.fit(spans, &|u| keep(u) && u > ac.runs_above, true);
                let lo = mask.fit(spans, &|u| keep(u) && u <= ac.runs_above, false);
                merge(hi, lo)
            } else {
                mask.fit(spans, &keep, runs)
            };
            if let Some(dir) = png {
                let _ =
                    std::fs::write(format!("{dir}/{}-{variant}-{name}.png", ac.name), mask.overlay_spans_png(spans));
            }
            views.push(ViewFit { view: name, fit, mask, spans: spans.clone() });
        }
        out.push((variant, views));
    }
    out
}

/// Two fits over disjoint stations as one (the IoU weighted by the stations compared: an approximation, said so).
fn merge(a: Fit, b: Fit) -> Fit {
    let n = a.n + b.n;
    let w = |x: f64, y: f64| if n == 0 { 0.0 } else { (x * a.n as f64 + y * b.n as f64) / n as f64 };
    let (iou, mean_gap) = (w(a.iou, b.iou), w(a.mean_gap, b.mean_gap));
    let top = if a.max_gap >= b.max_gap { &a } else { &b };
    let mut worst: Vec<_> = a.worst.iter().chain(b.worst.iter()).copied().collect();
    worst.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap());
    worst.truncate(5);
    Fit { n, iou, max_gap: top.max_gap, at: top.at, edge: top.edge, worst, mean_gap }
}
