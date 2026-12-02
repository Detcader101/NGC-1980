//! The pose measured against the survey's targets (brief soldier4, `docs/ngc1980/findings/native-soldier4.md`): the
//! postures (eye, head, trunk, blade, feet, knees, elbows, the rifle, the fingers round grip and handguard), the
//! gaits (cadence, stride, the knee at heel strike, mid-stance and in the swing, the pelvis's rise and fall, the
//! rifle's own bob), and the joint speeds by group. The same program measured the first pass (before any change of
//! this job) and this one: the tables of the findings put the two side by side.
//!
//! `cargo run --release -p ngc-soldier --example posemeasure -- [postures|gaits|all]`
use ngc_core::three::{Quaternion as Q, Vector3 as V};
use ngc_soldier::data::HZ;
use ngc_soldier::input::{Buttons, Input};
use ngc_soldier::pose::{Poser, assets};
use ngc_soldier::world::BoxWorld;
use ngc_soldier::{Soldier, View};

const DT: f64 = 1.0 / HZ as f64;
const FWD: V = V::new(0.0, 0.0, -1.0);
const UP: V = V::new(0.0, 1.0, 0.0);

fn j(n: &str) -> usize {
    assets().0.i(n)
}
fn deg(r: f64) -> f64 {
    r.to_degrees()
}
fn rot(q: Q, v: V) -> V {
    v.apply_quaternion(q)
}

/// A joint's turn from its rest in the model frame applied to a rest-frame direction.
fn dir(p: &Poser, k: usize, rest_dir: V) -> V {
    let s = &assets().0;
    let (mr, _) = p.model();
    rot(mr[k].multiply(s.rest_world_r[k].conjugate()), rest_dir)
}

/// The flexion (rad) at the middle joint of a chain a-b-c (0 = straight).
fn flex(a: V, b: V, c: V) -> f64 {
    let u = (b - a).normalize();
    let w = (c - b).normalize();
    u.dot(w).clamp(-1.0, 1.0).acos()
}

/// A fingertip (the last phalanx's end) in the model frame.
fn tip(p: &Poser, k: usize) -> V {
    let (mr, mp) = p.model();
    mp[k] + rot(mr[k], V::new(0.0, 0.022, 0.0))
}

struct Sim {
    w: BoxWorld,
    s: Soldier,
    p: Poser,
    t: f64,
}

impl Sim {
    fn new() -> Sim {
        Sim { w: BoxWorld::flat(), s: Soldier::new([0.0, 0.0, 0.0], 0.0, "M16A1", 7), p: Poser::new(), t: 0.0 }
    }
    fn tick(&mut self, i: &Input) -> View {
        self.s.step(i, &mut self.w);
        let v = self.s.view();
        self.p.step(&v, &mut self.w);
        self.t += DT;
        v
    }
}

fn press_at(t: f64, at: f64, b: Buttons) -> Buttons {
    if (at..at + DT).contains(&t) { b } else { Buttons::NONE }
}

/// One still posture after `secs` of its script, measured.
fn posture(name: &str, f: &dyn Fn(f64) -> Input, secs: f64) {
    let mut sim = Sim::new();
    let mut v = sim.s.view();
    while sim.t < secs {
        let i = f(sim.t);
        v = sim.tick(&i);
    }
    let p = &sim.p;
    let s = &assets().0;
    let (mr, mp) = p.model();
    let ground = 0.0;
    let at = V::new(v.pos[0], v.pos[1], v.pos[2]);
    let eye_w = p.eyes().0;
    let ctrl = V::new(v.eye[0], v.eye[1], v.eye[2]);
    let d = eye_w - ctrl;
    // the body frame: yaw 0 here (no turn in these scripts): +X right, -Z forward
    let head_f = dir(p, j("head"), FWD);
    let head_up = dir(p, j("head"), UP);
    let head_pitch = deg(head_f.y.asin());
    let head_roll = deg((-head_up.x).atan2(head_up.y));
    let pel = mp[j("pelvis")];
    let neck = mp[j("neck_01")];
    let trunk = neck - pel;
    let trunk_lean = deg((-trunk.z).atan2(trunk.y));
    let trunk_side = deg(trunk.x.atan2(trunk.y));
    let sh = mp[j("upperarm_r")] - mp[j("upperarm_l")];
    let blade_sh = deg(sh.z.atan2(sh.x));
    let hp = mp[j("thigh_r")] - mp[j("thigh_l")];
    let blade_hip = deg(hp.z.atan2(hp.x));
    let (bl, br) = (mp[j("ball_l")], mp[j("ball_r")]);
    let ft = br - bl;
    let feet_line = deg(ft.z.atan2(ft.x));
    let kl = deg(flex(mp[j("thigh_l")], mp[j("calf_l")], mp[j("foot_l")]));
    let kr = deg(flex(mp[j("thigh_r")], mp[j("calf_r")], mp[j("foot_r")]));
    let hipfl = |sd: &str| {
        let th = mp[j(&format!("calf_{sd}"))] - mp[j(&format!("thigh_{sd}"))];
        deg((-th.z).atan2(-th.y))
    };
    let el_r = mp[j("lowerarm_r")] - mp[j("upperarm_r")];
    let el_r_ang = deg(el_r.y.atan2(m_h(el_r)));
    let (wq, wo) = p.weapon();
    let bore = rot(wq, FWD);
    let wcl = |x: V| rot(wq.conjugate(), x - (wo - at));
    // the left elbow against the rifle's vertical plane (in the weapon frame: x right of the bore)
    let el_l = wcl(mp[j("lowerarm_l")]);
    let eye_r = p.eyes().1 - at;
    let relief = (wo - at - eye_r).length();
    // the shoulder pocket (as the first pass defines it) and the butt
    let c = j("clavicle_r");
    let pocket = mp[c]
        + rot(
            mr[c].multiply(s.rest_world_r[c].conjugate()),
            s.rest_world_p[j("upperarm_r")] + s.pocket - s.rest_world_p[c],
        );
    let butt = wo - at + rot(wq, s.m16.butt);
    // fingers: the angle round the handguard's axis (weapon frame, the axis at y -0.066 along z; 0 = his right side,
    // 90 = on top, 180 = left, 270 = below) and the distance from it; the right fingers round the grip
    let around = |x: V, yc: f64| -> (f64, f64) {
        let l = wcl(x);
        let a = deg((l.y - yc).atan2(l.x));
        (if a < 0.0 { a + 360.0 } else { a }, (V::new(l.x, l.y - yc, 0.0)).length())
    };
    let (lm_a, lm_r) = around(tip(p, j("middle_03_l")), -0.066);
    let (lt_a, lt_r) = around(tip(p, j("thumb_03_l")), -0.066);
    let gr = wcl(tip(p, j("middle_03_r")));
    let gt = wcl(tip(p, j("thumb_03_r")));
    let kneel = mp[j("calf_r")].y.min(mp[j("calf_l")].y) - ground;
    let shoulder_lvl = (mp[j("upperarm_r")].y - mp[j("upperarm_l")].y) * 1000.0;
    println!("{name}:");
    println!(
        "  eye {:.3} m over the feet (controller {:.3}); drawn eye - controller eye: right {:+.0} up {:+.0} fwd {:+.0} mm",
        eye_w.y - at.y,
        ctrl.y - at.y,
        d.x * 1000.0,
        d.y * 1000.0,
        -d.z * 1000.0
    );
    println!(
        "  head pitch {head_pitch:+.1} roll {head_roll:+.1} deg; trunk (pelvis->neck) forward {trunk_lean:+.1} side {trunk_side:+.1} deg; \
         blade: shoulders {blade_sh:+.1} hips {blade_hip:+.1} feet {feet_line:+.1} deg (0 square, + right side back)"
    );
    println!(
        "  feet: balls {:.0} mm apart across, left {:+.0} mm ahead; knees flexed L {kl:.0} R {kr:.0} deg; hips flexed L {:.0} R {:.0}; \
         lowest knee {:.0} mm over the ground; pelvis {:.0} mm",
        ft.x.abs() * 1000.0,
        (br.z - bl.z) * 1000.0,
        hipfl("l"),
        hipfl("r"),
        kneel * 1000.0,
        pel.y * 1000.0
    );
    println!(
        "  right elbow {el_r_ang:+.0} deg from the shoulder's horizontal; shoulders level: right {shoulder_lvl:+.0} mm; \
         left elbow {:+.0} mm right of the bore's plane, {:.0} mm under the bore",
        el_l.x * 1000.0,
        -el_l.y * 1000.0
    );
    println!(
        "  rifle: bore pitch {:+.1} yaw {:+.1} deg; rear sight {:.0} mm from the right eye; butt {:.0} mm from the pocket",
        deg(bore.y.asin()),
        deg((-bore.x).atan2(-bore.z)),
        relief * 1000.0,
        (butt - pocket).length() * 1000.0
    );
    println!(
        "  left hand round the handguard: middle tip at {lm_a:.0} deg, {:.0} mm from the axis; thumb tip at {lt_a:.0} deg, {:.0} mm; \
         right hand: middle tip x {:+.0} mm (left of the grip -), thumb tip x {:+.0} y {:+.0} z {:+.0} mm (weapon frame)",
        lm_r * 1000.0,
        lt_r * 1000.0,
        gr.x * 1000.0,
        gt.x * 1000.0,
        gt.y * 1000.0,
        gt.z * 1000.0
    );
    // the prone body's lay
    if v.stance == ngc_soldier::Stance::Prone {
        let ax = neck - pel;
        let lay = deg((-ax.x).atan2(-ax.z));
        let th = |sd: &str| mp[j(&format!("calf_{sd}"))] - mp[j(&format!("thigh_{sd}"))];
        let (a, b) = (th("l"), th("r"));
        let spread = deg((a.x * b.z - a.z * b.x).atan2(a.x * b.x + a.z * b.z)).abs();
        let foot_down = |sd: &str| {
            let toe = dir(p, j(&format!("foot_{sd}")), FWD);
            deg(toe.y.asin())
        };
        let heel = |sd: &str| mp[j(&format!("foot_{sd}"))].y * 1000.0;
        println!(
            "  prone: body axis {lay:+.0} deg from the line of fire; thighs spread {spread:.0} deg; head {:.0} mm, chest (spine_03) {:.0} mm \
             over the ground; elbows L {:.0} R {:.0} mm; toes pitched L {:+.0} R {:+.0} deg; ankles L {:.0} R {:.0} mm up",
            mp[j("head")].y * 1000.0,
            mp[j("spine_03")].y * 1000.0,
            mp[j("lowerarm_l")].y * 1000.0,
            mp[j("lowerarm_r")].y * 1000.0,
            foot_down("l"),
            foot_down("r"),
            heel("l"),
            heel("r")
        );
    }
    let _ = (UP, head_up);
}

fn m_h(v: V) -> f64 {
    (v.x * v.x + v.z * v.z).sqrt()
}

/// One tick of a gait: time, ankles from the pelvis, knees, locks, pelvis y, eye y, the rifle against the chest, the
/// rifle's y, the controller's eye y.
type GaitRec = (f64, [V; 2], [f64; 2], [bool; 2], f64, f64, V, f64, f64);

/// A gait held for a while, measured over its last seconds.
fn gait(name: &str, f: &dyn Fn(f64) -> Input, secs: f64, from: f64) {
    let mut sim = Sim::new();
    let s = &assets().0;
    let mut rec: Vec<GaitRec> = vec![];
    let mut vel = 0.0;
    while sim.t < secs {
        let i = f(sim.t);
        let v = sim.tick(&i);
        if sim.t < from {
            continue;
        }
        let p = &sim.p;
        let (_, mp) = p.model();
        // ankles relative to the pelvis in the body frame (+fwd)
        let mut ank = [V::default(); 2];
        let mut kn = [0.0; 2];
        for (sd, n) in ["l", "r"].iter().enumerate() {
            let a = mp[j(&format!("foot_{n}"))] - mp[j("pelvis")];
            ank[sd] = V::new(a.x, a.y, -a.z);
            kn[sd] = deg(flex(mp[j(&format!("thigh_{n}"))], mp[j(&format!("calf_{n}"))], mp[j(&format!("foot_{n}"))]));
        }
        let (_, locked) = p.balls();
        let (_, wo) = p.weapon();
        let (_, c3) = p.world(j("spine_03"));
        vel = (v.vel[0] * v.vel[0] + v.vel[2] * v.vel[2]).sqrt();
        rec.push((sim.t, ank, kn, locked, p.world(j("pelvis")).1.y, p.eyes().0.y, wo - c3, wo.y, v.eye[1]));
    }
    let _ = s;
    // cadence: foot plants a second
    let mut plants = 0;
    for k in 1..rec.len() {
        for sd in 0..2 {
            if rec[k].3[sd] && !rec[k - 1].3[sd] {
                plants += 1;
            }
        }
    }
    let dur = rec.last().unwrap().0 - rec[0].0;
    let cad = plants as f64 / dur * 60.0;
    // knee at heel strike: at each foot's most forward ankle in the cycle (the swing's end); mid-stance: a planted
    // ankle passing under the pelvis; the swing's largest flexion
    let mut hs = vec![];
    let mut ms = vec![];
    let mut sw = [0.0f64; 2];
    for sd in 0..2 {
        for k in 1..rec.len() - 1 {
            let (a, b, c) = (rec[k - 1].1[sd].z, rec[k].1[sd].z, rec[k + 1].1[sd].z);
            if b >= a && b > c {
                hs.push(rec[k].2[sd]);
            }
            if rec[k].3[sd] && a > 0.0 && b <= 0.0 {
                ms.push(rec[k].2[sd]);
            }
            sw[sd] = sw[sd].max(rec[k].2[sd]);
        }
    }
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    let ex = |sel: &dyn Fn(&GaitRec) -> f64| {
        let lo = rec.iter().map(sel).fold(f64::INFINITY, f64::min);
        let hi = rec.iter().map(sel).fold(f64::NEG_INFINITY, f64::max);
        (hi - lo) * 1000.0
    };
    let pel = ex(&|r| r.4);
    let eye = ex(&|r| r.5);
    let ceye = ex(&|r| r.8);
    let rifle_rel = {
        let lo = rec
            .iter()
            .map(|r| r.6)
            .fold(V::new(9.0, 9.0, 9.0), |a, b| V::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
        let hi = rec
            .iter()
            .map(|r| r.6)
            .fold(V::new(-9.0, -9.0, -9.0), |a, b| V::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)));
        (hi - lo) * 1000.0
    };
    let rifle_y = ex(&|r| r.7);
    let stride = if cad > 0.0 { vel * 120.0 / cad } else { 0.0 };
    println!(
        "{name}: {vel:.2} m/s, {cad:.0} steps/min, stride (two steps) {stride:.2} m; knee at heel strike {:.0} deg (n {}), \
         mid-stance {:.0} (n {}), swing peak L {:.0} R {:.0}; pelvis rises and falls {pel:.0} mm, drawn eye {eye:.0} mm \
         (controller's eye {ceye:.0}); rifle up-down {rifle_y:.0} mm in the world, against the chest x {:.0} y {:.0} z {:.0} mm",
        mean(&hs),
        hs.len(),
        mean(&ms),
        ms.len(),
        sw[0],
        sw[1],
        rifle_rel.x,
        rifle_rel.y,
        rifle_rel.z
    );
}

/// A script's frames (60 Hz) between two times: the stance's eye height, the fastest joint by group in that frame,
/// the hands' distance from their grips, the drawn eye's departure from the controller's (mm).
fn trace(name: &str, t0: f64, t1: f64) {
    let f: fn(f64, f64) -> Input = match name {
        "drill" => ngc_soldier::script::drill,
        "lean" => ngc_soldier::script::lean,
        "walk" => ngc_soldier::script::walk_line,
        _ => ngc_soldier::script::tour,
    };
    let s = &assets().0;
    let mut sim = Sim::new();
    let mut prev: Vec<Q> = sim.p.local().0.to_vec();
    let mut prev_dep = V::default();
    let mut worst: Vec<(f64, usize)> = vec![(0.0, 0); 4];
    while sim.t < t1 {
        let i = f(sim.t, DT);
        let v = sim.tick(&i);
        let l = sim.p.local().0;
        for k in 0..s.len() {
            let n = &s.names[k];
            let g = if ["thigh", "calf", "foot", "ball", "pelvis"].iter().any(|x| n.starts_with(x)) {
                0
            } else if ["upperarm", "lowerarm", "hand"].iter().any(|x| n.starts_with(x)) {
                1
            } else if ["spine", "neck", "head", "clavicle"].iter().any(|x| n.starts_with(x)) {
                2
            } else {
                3
            };
            let r = l[k].angle_to(prev[k]) / DT;
            if r > worst[g].0 {
                worst[g] = (r, k);
            }
        }
        prev.copy_from_slice(l);
        let k = (sim.t * HZ as f64).round() as u64;
        if k.is_multiple_of(6) {
            let dep = sim.p.eyes().0 - V::new(v.eye[0], v.eye[1], v.eye[2]);
            if sim.t >= t0 {
                let pg = sim.p.palms();
                let gg = sim.p.grips();
                println!(
                    "{:6.3} eye_h {:.3} legs {:5.1} {:<8} arms {:5.1} {:<12} trunk {:4.1} {:<10} hands L {:4.0} R {:4.0} mm  eye step {:4.1} mm  jumps {}",
                    sim.t,
                    v.eye_h,
                    worst[0].0,
                    s.names[worst[0].1],
                    worst[1].0,
                    s.names[worst[1].1],
                    worst[2].0,
                    s.names[worst[2].1],
                    (pg[0] - gg[0]).length() * 1000.0,
                    (pg[1] - gg[1]).length() * 1000.0,
                    (dep - prev_dep).length() * 1000.0,
                    sim.p.jumps
                );
            }
            prev_dep = dep;
            worst = vec![(0.0, 0); 4];
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "lean") {
        // the lean (aimed, standing; script::lean): the drawn eye's and the controller's sideways travel, the head's
        // roll against the camera's, the feet's drift, at full left and full right
        let mut sim = Sim::new();
        let mut base: Option<(V, V, [V; 2])> = None;
        while sim.t < 4.0 {
            let i = ngc_soldier::script::lean(sim.t, DT);
            let v = sim.tick(&i);
            let k = (sim.t * HZ as f64).round() as u64;
            let eye = sim.p.eyes().0;
            let ce = V::new(v.eye[0], v.eye[1], v.eye[2]);
            let (b, _) = sim.p.balls();
            if k == 324 {
                base = Some((eye, ce, b));
            }
            if let (true, Some((e0, c0, b0))) = (k == 756 || k == 1332, base) {
                let (q, _) = sim.p.world(j("head"));
                let up = rot(q.multiply(assets().0.rest_world_r[j("head")].conjugate()), UP);
                println!(
                    "lean {}: drawn eye moves {:+.0} mm sideways, {:+.0} mm down; the controller's eye {:+.0} / {:+.0} mm; \
                     head roll {:+.1} deg, camera roll {:+.1} deg; feet drift L {:.1} R {:.1} mm",
                    if k == 756 { "left " } else { "right" },
                    (eye.x - e0.x) * 1000.0,
                    (e0.y - eye.y) * 1000.0,
                    (ce.x - c0.x) * 1000.0,
                    (c0.y - ce.y) * 1000.0,
                    deg((-up.x).atan2(up.y)),
                    deg(v.cam_roll),
                    (b[0] - b0[0]).length() * 1000.0,
                    (b[1] - b0[1]).length() * 1000.0
                );
            }
        }
        return;
    }
    if a.first().is_some_and(|x| x == "slope") {
        fn up(_x: f64, z: f64) -> f64 {
            (-z).max(0.0) * 0.364
        }
        let mut sim = Sim::new();
        sim.w = BoxWorld { ground: up, ..BoxWorld::flat() };
        while sim.t < 4.0 {
            let mut i = Input { move_y: 1.0, ..Default::default() };
            if (0.05..0.05 + DT).contains(&sim.t) {
                i.pressed = Buttons::WALK;
            }
            let v = sim.tick(&i);
            let k = (sim.t * HZ as f64).round() as u64;
            if sim.t > std::env::var("T0").ok().and_then(|x| x.parse().ok()).unwrap_or(2.0) && k.is_multiple_of(12) {
                let (b, l) = sim.p.balls();
                let g = |p: V| up(p.x, p.z) + 0.031;
                let (_, mp) = sim.p.model();
                println!(
                    "{:.3} pos y {:.3} balls above ground L {:+.0} R {:+.0} mm locked {:?} knees {:.0} {:.0} pelvis {:.3} need/drop {:.3?}",
                    sim.t,
                    v.pos[1],
                    (b[0].y - g(b[0])) * 1000.0,
                    (b[1].y - g(b[1])) * 1000.0,
                    l,
                    deg(flex(mp[j("thigh_l")], mp[j("calf_l")], mp[j("foot_l")])),
                    deg(flex(mp[j("thigh_r")], mp[j("calf_r")], mp[j("foot_r")])),
                    mp[j("pelvis")].y,
                    sim.p.dbg
                );
            }
        }
        return;
    }
    if a.first().is_some_and(|x| x == "joint") {
        // per tick: one joint's turn rate, the feet's locks and the clips' contact, the inertialization
        let k = j(&a[1]);
        let (t0, t1): (f64, f64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
        let mut sim = Sim::new();
        let mut prev = Q::IDENTITY;
        while sim.t < t1 {
            let i = ngc_soldier::script::tour(sim.t, DT);
            sim.tick(&i);
            let q = sim.p.local().0[k];
            if sim.t >= t0 {
                let (_, l) = sim.p.balls();
                let (b, _) = sim.p.balls();
                let (_, mp) = sim.p.model();
                let kf = deg(flex(mp[j("thigh_r")], mp[j("calf_r")], mp[j("foot_r")]));
                println!(
                    "{:.4} {:6.1} rad/s locked {:?} contact {:.2?} jumps {} ball_r {:.3?} knee_r {:.0} pelvis y {:.3}",
                    sim.t,
                    q.angle_to(prev) / DT,
                    l,
                    sim.p.contact(),
                    sim.p.jumps,
                    [b[1].x, b[1].y, b[1].z],
                    kf,
                    mp[j("pelvis")].y
                );
            }
            prev = q;
        }
        return;
    }
    if a.first().is_some_and(|x| x == "trace") {
        let num = |i: usize, d: f64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
        return trace(a.get(1).map(|s| s.as_str()).unwrap_or("tour"), num(2, 0.0), num(3, 30.0));
    }
    let want = |n: &str| a.is_empty() || a.iter().any(|x| x == n || x == "all");
    if want("postures") {
        posture("stand_ready", &|_| Input::default(), 2.0);
        posture("stand_aim", &|_| Input { held: Buttons::AIM, ..Default::default() }, 2.0);
        posture("crouch", &|t| Input { pressed: press_at(t, 0.1, Buttons::CROUCH), ..Default::default() }, 2.0);
        posture(
            "crouch_aim",
            &|t| Input { pressed: press_at(t, 0.1, Buttons::CROUCH), held: Buttons::AIM, ..Default::default() },
            2.0,
        );
        posture(
            "prone_aim",
            &|t| Input { pressed: press_at(t, 0.1, Buttons::PRONE), held: Buttons::AIM, ..Default::default() },
            3.0,
        );
        posture("prone", &|t| Input { pressed: press_at(t, 0.1, Buttons::PRONE), ..Default::default() }, 3.0);
        posture("sprint", &|_| Input { held: Buttons::SPRINT, move_y: 1.0, ..Default::default() }, 3.0);
    }
    if want("gaits") {
        let walk = |t: f64| Input { move_y: 1.0, pressed: press_at(t, 0.05, Buttons::WALK), ..Default::default() };
        gait("walk", &walk, 8.0, 3.0);
        gait("run", &|_| Input { move_y: 1.0, ..Default::default() }, 8.0, 3.0);
        gait("sprint", &|_| Input { move_y: 1.0, held: Buttons::SPRINT, ..Default::default() }, 6.0, 3.0);
        gait(
            "crouch_walk",
            &|t| Input { move_y: 1.0, pressed: press_at(t, 0.05, Buttons::CROUCH), ..Default::default() },
            8.0,
            3.0,
        );
        gait(
            "back_walk",
            &|t| Input { move_y: -1.0, pressed: press_at(t, 0.05, Buttons::WALK), ..Default::default() },
            8.0,
            3.0,
        );
        gait("back_run", &|_| Input { move_y: -1.0, ..Default::default() }, 8.0, 3.0);
        gait(
            "side_walk",
            &|t| Input { move_x: 1.0, pressed: press_at(t, 0.05, Buttons::WALK), ..Default::default() },
            8.0,
            3.0,
        );
        gait("side_run", &|_| Input { move_x: -1.0, ..Default::default() }, 8.0, 3.0);
        gait("aimed_walk", &|_| Input { move_y: 1.0, held: Buttons::AIM, ..Default::default() }, 8.0, 3.0);
    }
}
