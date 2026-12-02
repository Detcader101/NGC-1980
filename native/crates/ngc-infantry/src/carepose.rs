//! game/js/units/infantry/carepose.js: scalar target arrays; no three/glam dependency.
use ngc_core::jsmath as m;

#[derive(Clone, Debug, PartialEq)]
pub struct Hands {
    pub left: [f64; 3],
    pub right: [f64; 3],
    pub spine: Option<[f64; 3]>,
    pub chest: Option<[f64; 3]>,
    pub dy: Option<f64>,
    pub stand: Option<bool>,
}
impl Hands {
    fn new(left: [f64; 3], right: [f64; 3]) -> Self {
        Self { left, right, spine: None, chest: None, dy: None, stand: None }
    }
    fn trunk(mut self, spine: [f64; 3], chest: Option<[f64; 3]>) -> Self {
        self.spine = Some(spine);
        self.chest = chest;
        self
    }
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn ss(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn cl(t: f64) -> f64 {
    m::min(1.0, m::max(0.0, t))
}
pub fn care_hands(kind: &str, t: f64, ph: f64) -> Option<Hands> {
    Some(match kind {
        "drag" => {
            let b = m::max(0.0, m::sin(ph)) * 0.05;
            Hands::new([-0.19, 0.42 + b, -0.52 + b * 0.6], [0.19, 0.42 + b, -0.52 + b * 0.6])
                .trunk([0.1 + b, 0.0, 0.0], Some([0.05, 0.0, 0.0]))
        }
        "carry" => {
            let b = m::sin(ph * 2.0) * 0.012;
            let mut h = Hands::new([-0.24, 1.5 + b, 0.06], [0.13, 1.27 + b, -0.24])
                .trunk([-0.17, 0.0, 0.05], Some([-0.06, 0.0, 0.03]));
            h.dy = Some(-0.04);
            h.stand = Some(true);
            h
        }
        "treat" => {
            let w = m::sin(t * 2.2) * 0.05;
            Hands::new([-0.1 + w, 0.2, -0.56], [0.12 - w, 0.22 + w.abs(), -0.54])
                .trunk([-0.22, 0.0, 0.0], Some([-0.12, 0.0, 0.0]))
        }
        _ => return None,
    })
}
const SIDE: [f64; 3] = [0.2, 1.0, -0.05];
const POUCH: [f64; 3] = [0.16, 1.02, -0.14];
const CHEST: [f64; 3] = [0.06, 1.3, -0.32];
const RING: [f64; 3] = [0.0, 1.32, -0.33];
const PULLED: [f64; 3] = [-0.3, 1.25, -0.36];
const COCKED: [f64; 3] = [0.3, 1.7, 0.2];
const POINT: [f64; 3] = [-0.18, 1.45, -0.55];
const OVER: [f64; 3] = [0.2, 1.92, -0.15];
const OUT: [f64; 3] = [0.08, 1.45, -0.66];
const FOLLOW: [f64; 3] = [-0.12, 1.05, -0.38];
const LOW_BACK: [f64; 3] = [0.24, 0.85, 0.2];
const LOW_OUT: [f64; 3] = [0.06, 1.15, -0.6];
pub fn throw_hands(phase: &str, p: f64, under: bool) -> Option<Hands> {
    let s = ss(cl(p));
    let mut h = match phase {
        "draw" => Hands::new(
            [CHEST[0] + -0.12, CHEST[1] + -0.02, CHEST[2] + 0.02],
            if s < 0.5 { lerp3(SIDE, POUCH, s * 2.0) } else { lerp3(POUCH, CHEST, s * 2.0 - 1.0) },
        )
        .trunk([-0.04 * s, 0.0, 0.0], None),
        "pin" => Hands::new(
            if s < 0.55 { lerp3([-0.12, 1.28, -0.3], RING, s / 0.55) } else { lerp3(RING, PULLED, (s - 0.55) / 0.45) },
            CHEST,
        )
        .trunk([-0.04, 0.0, 0.0], Some([0.0, -0.1 * s, 0.0])),
        "ready" | "cook" => {
            let k = if phase == "cook" { 1.0 } else { ss(cl(p * 3.0)) };
            let kl = if phase == "cook" { 1.0 } else { ss(cl(p * 2.0)) };
            Hands::new(lerp3(PULLED, POINT, kl), lerp3(CHEST, if under { LOW_BACK } else { COCKED }, k)).trunk(
                if under { [-0.3 * k, -0.2 * k, 0.0] } else { [0.1 * k, -0.42 * k, 0.06 * k] },
                Some([0.0, if under { -0.1 * k } else { -0.18 * k }, 0.0]),
            )
        }
        "throw" => {
            let b = ss(cl(p * 1.4));
            if under {
                Hands::new(POINT, lerp3(LOW_BACK, LOW_OUT, s))
                    .trunk([lerp(-0.3, -0.1, b), lerp(-0.2, 0.15, b), 0.0], Some([0.0, lerp(-0.1, 0.1, b), 0.0]))
            } else {
                let mut h = Hands::new(
                    lerp3(POINT, [-0.24, 1.08, -0.18], s),
                    if s < 0.45 {
                        lerp3(COCKED, OVER, s / 0.45)
                    } else if s < 0.7 {
                        lerp3(OVER, OUT, (s - 0.45) / 0.25)
                    } else {
                        lerp3(OUT, FOLLOW, (s - 0.7) / 0.3)
                    },
                )
                .trunk(
                    [lerp(0.1, -0.32, b), lerp(-0.42, 0.38, b), lerp(0.06, -0.04, b)],
                    Some([0.0, lerp(-0.18, 0.2, b), 0.0]),
                );
                h.dy = Some(-0.05 * m::sin(std::f64::consts::PI * s));
                h
            }
        }
        _ => return None,
    };
    h.stand = Some(true);
    Some(h)
}
pub fn climb_hands(y: f64) -> Hands {
    let h = |off: f64| {
        let f = y / 0.6 + off;
        let u = f - f.floor();
        if u < 0.6 { 1.72 - u * 0.6 } else { 1.72 - 0.36 + ss((u - 0.6) / 0.4) * 0.36 }
    };
    let mut out = Hands::new([-0.2, h(0.0), -0.32], [0.2, h(0.5), -0.32]).trunk([-0.04, 0.0, 0.0], None);
    out.stand = Some(false);
    out
}
pub fn swim_hands(ph: f64, mv: f64) -> Hands {
    if mv < 0.2 {
        let a = ph * std::f64::consts::PI * 2.0 * 1.6;
        return Hands::new(
            [-0.32 - 0.06 * m::cos(a), 1.25, -0.35 + 0.06 * m::sin(a)],
            [0.32 + 0.06 * m::cos(a), 1.25, -0.35 - 0.06 * m::sin(a)],
        );
    }
    let (x, y, z) = if ph < 0.35 {
        let t = ss(ph / 0.35);
        (lerp(0.1, 0.06, t), lerp(1.35, 1.4, t), lerp(-0.3, -0.75, t))
    } else if ph < 0.7 {
        let t = ss((ph - 0.35) / 0.35);
        (lerp(0.06, 0.5, t), lerp(1.4, 1.3, t), lerp(-0.75, -0.35, t))
    } else {
        let t = ss((ph - 0.7) / 0.3);
        (lerp(0.5, 0.1, t), 1.3 + 0.05 * t, lerp(-0.35, -0.3, t))
    };
    Hands::new([-x, y, z], [x, y, z])
}
pub fn self_aid_hands(region: &str, t: f64) -> Hands {
    let w = m::sin(t * 5.5) * 0.02;
    let at = match region {
        "legL" => [-0.12, 0.42, -0.3],
        "legR" => [0.12, 0.42, -0.3],
        "armL" => [-0.24, 0.85, -0.18],
        "armR" => [0.24, 0.85, -0.18],
        "stomach" => [0.0, 0.72, -0.2],
        "head" => [0.02, 1.15, -0.15],
        _ => [0.03, 0.92, -0.2],
    };
    let one = region == "armL" || region == "armR";
    let mut h = Hands::new(
        [at[0] - if one { 0.0 } else { 0.07 } + w, at[1] + w, at[2]],
        [at[0] + if one { 0.0 } else { 0.07 } - w, at[1] - w, at[2]],
    )
    .trunk([if region.starts_with("leg") { -0.25 } else { -0.08 }, 0.0, 0.0], Some([-0.06, 0.0, 0.0]));
    if region == "armL" {
        h.left = [-0.3, 0.8, -0.25];
    }
    if region == "armR" {
        h.right = [0.3, 0.8, -0.25];
    }
    h
}

pub const AI_DRILL: [(&str, f64); 6] =
    [("draw", 0.45), ("pin", 0.55), ("ready", 0.35), ("cook", 1.0), ("throw", 0.5), ("recover", 0.4)];
pub const AI_RELEASE: f64 = 0.55;
pub fn ai_drill_s() -> f64 {
    AI_DRILL.iter().fold(0.0, |s, d| s + d.1)
}
pub fn ai_release_t() -> f64 {
    AI_DRILL[..4].iter().fold(0.0, |s, d| s + d.1) + AI_DRILL[4].1 * AI_RELEASE
}
pub fn drill_at(mut t: f64) -> Option<(&'static str, f64)> {
    for (phase, d) in AI_DRILL {
        if t < d {
            return Some((phase, if phase == "ready" || phase == "cook" { t } else { t / d }));
        }
        t -= d;
    }
    None
}
