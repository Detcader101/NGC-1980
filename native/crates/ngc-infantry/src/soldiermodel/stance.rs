//! Source stancePose in the default FIG / continuous-person path.
use ngc_core::jsmath as m;
use serde_json::Value;
pub const POSE_BONES: [&str; 15] = [
    "pelvis",
    "spine",
    "chest",
    "neck",
    "head",
    "thighL",
    "shinL",
    "footL",
    "thighR",
    "shinR",
    "footR",
    "upperArmL",
    "forearmL",
    "upperArmR",
    "forearmR",
];
#[derive(Clone, Debug)]
pub struct StancePose {
    pub e: Vec<(String, [f64; 3])>,
    pub pos: [f64; 3],
}
impl std::ops::Index<&str> for StancePose {
    type Output = [f64; 3];
    fn index(&self, n: &str) -> &Self::Output {
        &self.e.iter().find(|(name, _)| name == n).unwrap().1
    }
}
impl std::ops::IndexMut<&str> for StancePose {
    fn index_mut(&mut self, n: &str) -> &mut Self::Output {
        &mut self.e.iter_mut().find(|(name, _)| name == n).unwrap().1
    }
}
fn clamp(x: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, x))
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn plant(e: &mut StancePose, side: &str, hip_y: f64, forward: f64, ankle_y: f64) {
    let (a, b) = (0.44, 0.42);
    let down = hip_y - ankle_y;
    let d = clamp(m::hypot2(down, forward), 0.12, a + b - 0.001);
    let knee = -m::acos(clamp((d * d - a * a - b * b) / (2.0 * a * b), -1.0, 1.0));
    let hip = m::atan2(forward, down) + m::acos(clamp((a * a + d * d - b * b) / (2.0 * a * d), -1.0, 1.0));
    e[&format!("thigh{side}")][0] = hip;
    e[&format!("shin{side}")][0] = knee;
    e[&format!("foot{side}")][0] = -hip - knee;
}
pub fn stance_pose(st: &str, p: &Value, time: f64) -> StancePose {
    let ph = n(p, "gaitPhase");
    let sp = n(p, "speed");
    let dir_f = if p["moveF"].as_f64().unwrap_or(sp) >= -0.05 { 1.0 } else { -1.0 };
    let side = clamp(n(p, "moveR") / m::max(0.3, sp), -1.0, 1.0);
    let mut e = StancePose { e: POSE_BONES.map(|n| (n.into(), [0.0; 3])).into(), pos: [0.0, 0.98, 0.0] };
    let s = m::sin(ph) * dir_f;
    let c = m::cos(ph) * dir_f;
    match st {
        "stand" => {
            let mv = clamp(sp / 0.8, 0.0, 1.0);
            let run = clamp((sp - 1.6) / 1.8, 0.0, 1.0);
            let spr = if p["gait"] == "sprint" { 1.0 } else { 0.0 };
            let step = crate::locomotion::step_length(sp, "stand");
            let stride = m::min(0.43, step * 0.5) * mv * (1.0 - 0.65 * side.abs());
            e.pos[1] = 0.986 - mv * (0.021 + 0.060 * m::cos(ph).abs()) - 0.025 * run;
            for sd in ["L", "R"] {
                let q = ((ph + if sd == "R" { std::f64::consts::PI } else { 0.0 }) % (std::f64::consts::PI * 2.0)
                    + std::f64::consts::PI * 2.0)
                    % (std::f64::consts::PI * 2.0);
                let u = q / std::f64::consts::PI;
                let swing = u < 1.0;
                let f = if swing { -1.0 + 2.0 * smooth(u) } else { 3.0 - 2.0 * u } * stride * dir_f;
                let lift = if swing { m::pow(m::sin(q), 1.35) * (0.075 + 0.08 * run) * mv } else { 0.0 };
                let hip = e.pos[1] - 0.06;
                plant(&mut e, sd, hip, f, 0.071 + lift);
                let th = format!("thigh{sd}");
                e[&th][2] = if sd == "L" { -0.018 } else { 0.018 } - m::sin(q) * side * 0.22 * mv;
                e[&format!("foot{sd}")][2] = -e[&th][2];
            }
            e["spine"][0] = -0.045 * mv - 0.075 * run - 0.11 * spr;
            e["chest"][0] = 0.025 * run;
            e["pelvis"][1] = -0.045 * m::sin(ph) * mv;
            e["spine"][1] = 0.055 * m::sin(ph) * mv;
            e["pelvis"][2] = 0.012 * m::sin(ph) * mv + 0.005 * m::sin(time * 0.7) * (1.0 - mv);
            e["neck"][1] = 0.014 * m::sin(time * 0.43) * (1.0 - mv) * (1.0 - n(p, "ads"));
            if n(p, "limp") > 0.3 {
                e["thighL"][0] *= 0.75;
                e["shinL"][0] *= 0.85;
                e.pos[1] -= 0.014 * m::max(0.0, m::sin(ph));
            }
        }
        "crouch" => {
            let mv = clamp(sp / 0.5, 0.0, 1.0);
            let kneel = 1.0 - mv;
            e["thighR"][0] = -0.1 * kneel + mv * (0.75 - s * 0.35);
            e["shinR"][0] = -1.5 * kneel + mv * (-1.25 - 0.4 * m::max(0.0, -s));
            e["footR"][0] = 0.75 * kneel + mv * 0.45;
            e["thighL"][0] = 1.45 * kneel + mv * (0.75 + s * 0.35);
            e["shinL"][0] = -1.45 * kneel + mv * (-1.25 - 0.4 * m::max(0.0, s));
            e["footL"][0] = 0.0 * kneel + mv * 0.45;
            e["thighL"][2] = -0.12 * kneel;
            e["thighR"][2] = 0.05 * kneel;
            e.pos[1] = 0.55 * kneel + 0.68 * mv - 0.02 * mv * c.abs();
            e.pos[2] = 0.02 * kneel;
            e["spine"][0] = -0.12 - 0.12 * mv;
            e["chest"][0] = 0.04;
            let w = smooth(mv);
            e.pos[1] = 0.46 * (1.0 - w) + (0.68 - 0.012 * c.abs()) * w;
            e.pos[2] = 0.1 * (1.0 - w);
            let mut kn =
                StancePose { e: ["thighL", "shinL", "footL"].map(|n| (n.into(), [0.0; 3])).into(), pos: [0.0; 3] };
            plant(&mut kn, "L", 0.46 - 0.06, 0.43, 0.071);
            for bone in ["thighL", "shinL", "footL"] {
                e[bone][0] = kn[bone][0] * (1.0 - w) + e[bone][0] * w;
            }
            e["thighR"][0] = 0.79 * (1.0 - w) + e["thighR"][0] * w;
            e["shinR"][0] = -2.58 * (1.0 - w) + e["shinR"][0] * w;
            e["footR"][0] = 0.69 * (1.0 - w) + e["footR"][0] * w;
            e["thighL"][2] = -0.16 * (1.0 - w);
            e["thighR"][2] = 0.06 * (1.0 - w);
            e["spine"][0] = -0.05 * (1.0 - w) + e["spine"][0] * w;
            e["chest"][0] = 0.02 * (1.0 - w) + e["chest"][0] * w;
            if w > 0.001 {
                for sd in ["L", "R"] {
                    let q = ((ph + if sd == "R" { std::f64::consts::PI } else { 0.0 }) % (std::f64::consts::PI * 2.0)
                        + std::f64::consts::PI * 2.0)
                        % (std::f64::consts::PI * 2.0);
                    let u = q / std::f64::consts::PI;
                    let swing = u < 1.0;
                    let f = if swing { -1.0 + 2.0 * smooth(u) } else { 3.0 - 2.0 * u } * 0.17 * dir_f;
                    let lift = if swing { 0.045 * m::sin(q) } else { 0.0 };
                    let names = [format!("thigh{sd}"), format!("shin{sd}"), format!("foot{sd}")];
                    let old = names.clone().map(|n| e[&n][0]);
                    let hip = e.pos[1] - 0.06;
                    plant(&mut e, sd, hip, f, 0.071 + lift);
                    for (i, name) in names.iter().enumerate() {
                        e[name][0] = old[i] * (1.0 - w) + e[name][0] * w;
                    }
                }
            }
        }
        "prone" => {
            let mv = clamp(sp / 0.2, 0.0, 1.0);
            e["pelvis"][0] = -std::f64::consts::PI / 2.0 + 0.04;
            e.pos[1] = 0.23;
            e.pos[2] = 0.68;
            e["spine"][0] = 0.14;
            e["chest"][0] = 0.3;
            e["neck"][0] = 0.45;
            let pull_l = mv * (0.5 + 0.5 * s);
            let pull_r = mv * (0.5 - 0.5 * s);
            e["thighL"][2] = -0.16 - 0.75 * pull_l;
            e["thighR"][2] = 0.16 + 0.75 * pull_r;
            e["shinL"][2] = 1.2 * pull_l;
            e["shinR"][2] = -1.2 * pull_r;
            for side in ["L", "R"] {
                e[&format!("thigh{side}")][0] = 0.24;
                e[&format!("shin{side}")][0] = -0.28;
                e[&format!("foot{side}")][0] = std::f64::consts::PI / 2.0;
            }
            e["spine"][1] = 0.1 * mv * s;
            e.pos[0] = 0.03 * mv * s;
        }
        "down" => {
            e["pelvis"][0] = std::f64::consts::PI / 2.0 - 0.05;
            e.pos[1] = 0.13;
            e.pos[2] = -0.6;
            e["chest"][0] = 0.1;
            e["head"][0] = -0.3;
            e["head"][1] = 0.6;
            e["thighL"][2] = -0.15;
            e["thighR"][0] = 0.4;
            e["shinR"][0] = -0.8;
            e["thighR"][2] = 0.1;
            e["footL"][0] = -0.6;
        }
        "sit" => {
            for sd in ["L", "R"] {
                e[&format!("thigh{sd}")][0] = 1.64;
                e[&format!("shin{sd}")][0] = -1.64;
                e[&format!("foot{sd}")][0] = 0.0;
            }
            e["thighL"][2] = -0.14;
            e["thighR"][2] = 0.14;
            e["thighL"][1] = 0.12;
            e["thighR"][1] = -0.12;
            e.pos[1] = 0.52;
            e.pos[2] = 0.06;
            e["spine"][0] = -0.12;
            e["chest"][0] = -0.04;
            e["neck"][0] = 0.08;
        }
        "climb" => {
            let c = n(p, "climb") / 0.6 * std::f64::consts::PI * 2.0;
            let a = m::sin(c);
            e["thighL"][0] = 0.45 + 0.4 * a;
            e["thighR"][0] = 0.45 - 0.4 * a;
            e["shinL"][0] = -0.7 - 0.5 * a;
            e["shinR"][0] = -0.7 + 0.5 * a;
            e["footL"][0] = 0.25;
            e["footR"][0] = 0.25;
            e.pos[1] = 0.9;
            e.pos[2] = 0.08;
            e["spine"][0] = -0.06;
            e["neck"][0] = 0.15;
        }
        "swim" => {
            let sw = &p["swim"];
            let mv = clamp(n(sw, "speed") / 0.6, 0.0, 1.0);
            let ph = n(sw, "ph") * std::f64::consts::PI * 2.0;
            let kick = m::max(0.0, m::sin(ph + 2.2));
            e["pelvis"][0] = -(0.35 + 0.75 * mv);
            e.pos[1] = 1.0 + 0.2 * mv;
            e.pos[2] = 0.35 * mv;
            e["neck"][0] = 0.35 + 0.5 * mv;
            e["head"][0] = 0.15 * mv;
            for sd in ["L", "R"] {
                e[&format!("thigh{sd}")][0] = 0.15 + (0.25 + 0.5 * mv) * kick;
                e[&format!("shin{sd}")][0] = -0.3 - 1.3 * kick;
                e[&format!("foot{sd}")][0] = 0.6;
            }
            e["thighL"][2] = -0.12 - 0.35 * kick * mv;
            e["thighR"][2] = 0.12 + 0.35 * kick * mv;
        }
        _ => {}
    }
    let lean = n(p, "lean");
    if st == "prone" {
        e["pelvis"][2] -= lean * 0.18;
    } else {
        e["spine"][2] -= lean * 0.16;
        e["chest"][2] -= lean * 0.14;
        e.pos[0] += lean * 0.06;
    }
    let breath = n(p, "breath");
    e["chest"][0] += breath * 0.018;
    if st == "stand" || st == "crouch" {
        e["spine"][2] += breath * 0.007;
        e["neck"][0] -= breath * 0.010;
        e["neck"][2] -= breath * 0.005;
        e.pos[1] += breath * 0.0025;
    }
    e
}
