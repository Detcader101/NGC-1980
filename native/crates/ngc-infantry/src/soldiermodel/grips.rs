use super::*;
use ngc_core::three::{Matrix4, Quaternion};
#[derive(Clone, Copy)]
pub(super) struct Socket {
    anchor: &'static str,
    offset: Vector3,
    rotation: Quaternion,
    pub profile: Option<&'static str>,
    contact: Option<Vector3>,
}
fn frame(x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> Quaternion {
    Quaternion::from_rotation_matrix(&Matrix4::make_basis(
        Vector3::new(x[0], x[1], x[2]),
        Vector3::new(y[0], y[1], y[2]),
        Vector3::new(z[0], z[1], z[2]),
    ))
}
fn socket(name: &str) -> Socket {
    let under_l = frame([0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
    let under_r = frame([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
    let (anchor, offset, rotation, profile, contact) = match name {
        "rifleR" => (
            "grip",
            [0.0; 3],
            Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -0.22).multiply(frame(
                [0.0, -1.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
            )),
            None,
            None,
        ),
        "rifleSeatR" => ("fore", [0.0, -0.002, 0.09], under_r, Some("tube28"), None),
        "rifleSeatL" => ("fore", [0.0, -0.002, 0.0], under_l, Some("tube28"), None),
        "nativeStandL" => ("fore", [0.0; 3], under_l, Some("tube28"), None),
        "m203L" => ("fore", [0.0, -0.052, 0.02], under_l, Some("tube28"), None),
        "glR" => (
            "glTrigger",
            [0.0; 3],
            frame([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            None,
            Some(Vector3::new(-0.027, -0.1104, -0.05)),
        ),
        "glL" => (
            "magGrip",
            [-0.012, 0.0, 0.020],
            frame([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            Some("tube28"),
            None,
        ),
        "mgL" => ("fore", [0.0, 0.036, 0.23], under_l, Some("tube41"), None),
        "lawL" => (
            "fore",
            [0.028, 0.01, 0.03],
            Quaternion::from_axis_angle(Vector3::new(0.0, 0.0, 1.0), -std::f64::consts::PI / 6.0).multiply(under_l),
            Some("tube41"),
            None,
        ),
        "lawR" => ("grip", [-0.028, 0.0, 0.015], under_r, Some("tube41"), None),
        _ => unreachable!(),
    };
    Socket { anchor, offset: Vector3::new(offset[0], offset[1], offset[2]), rotation, profile, contact }
}
pub(super) fn fitted_grips(sk: &Skeleton, cls: &str, prone: f64, native_grip: bool) -> [Option<Socket>; 2] {
    if sk.person.is_none() {
        return [None, None];
    }
    let Some(w) = &sk.weapon_model else { return [None, None] };
    let pair = match w.key.as_str() {
        "M72A2" => [Some("lawL"), Some("lawR")],
        "M60" => [if prone > 0.5 { None } else { Some("mgL") }, Some("rifleR")],
        _ if w.sub.as_deref() == Some("M203") => {
            if cls == "gl" {
                [Some("glL"), Some("glR")]
            } else {
                [Some("m203L"), Some("rifleR")]
            }
        }
        "M16A1" => {
            if native_grip {
                [Some("nativeStandL"), Some("rifleR")]
            } else if n(&sk.state, "seatW") > 0.0 {
                [Some("rifleSeatL"), Some("rifleSeatR")]
            } else {
                [None, Some("rifleR")]
            }
        }
        _ => [None, None],
    };
    pair.map(|s| s.map(socket))
}
fn wrist(sk: &mut Skeleton, socket: Socket) -> Vector3 {
    let w = sk.weapon_model.as_ref().unwrap();
    let p = w.anchor(socket.anchor).add(socket.offset);
    let centre = socket.contact.unwrap_or_else(|| {
        let c = crate::handkit::tp_grip_frame(socket.profile).centre;
        Vector3::new(c[0], c[1], c[2])
    });
    let p = p.sub(centre.apply_quaternion(socket.rotation));
    sk.model.graph.local_to_world(w.group, p)
}
/// Fit a rigid weapon within both fixed arms' reach and elbow flexion limits.
/// Preserve orientation and all anchors/link lengths; actual tube contact determines each wrist offset.
fn fit_native_reach(sk: &mut Skeleton, grips: [Option<Socket>; 2]) {
    let group = sk.weapon_model.as_ref().unwrap().group;
    let root = sk.bone("root");
    let position = sk.model.graph.get_world_position(group);
    let targets = [wrist(sk, grips[0].unwrap()), wrist(sk, grips[1].unwrap())];
    let shoulders = [
        sk.model.graph.get_world_position(sk.bone("upperArmL")),
        sk.model.graph.get_world_position(sk.bone("upperArmR")),
    ];
    let centres = [shoulders[0].sub(targets[0].sub(position)), shoulders[1].sub(targets[1].sub(position))];
    let radius = 0.55; // 20mm extension margin on the authored .30+.27m links.
    let minimum = 0.19; // Keeps elbow flexion below145degrees, including the firing hand at ADS.
    let inside = |p: Vector3, c: Vector3| p.sub(c).length_sq() <= radius * radius;
    let outside_inner = |p: Vector3, c: Vector3| p.sub(c).length_sq() >= minimum * minimum;
    if inside(position, centres[0])
        && inside(position, centres[1])
        && outside_inner(position, centres[0])
        && outside_inner(position, centres[1])
    {
        return;
    }
    let delta = centres[1].sub(centres[0]);
    let distance = delta.length();
    let axis = if distance > 1e-12 { delta.normalize() } else { Vector3::new(1.0, 0.0, 0.0) };
    let centre = centres[0].lerp(centres[1], 0.5);
    let plane = position.sub(centre);
    let mut radial = plane.add_scaled_vector(axis, -plane.dot(axis));
    if radial.length_sq() < 1e-20 {
        radial = axis.cross(Vector3::new(0.0, 1.0, 0.0));
        if radial.length_sq() < 1e-20 {
            radial = axis.cross(Vector3::new(1.0, 0.0, 0.0));
        }
    }
    let mut fitted = (inside(position, centres[0]) && inside(position, centres[1])).then_some(position);
    for i in 0..2 {
        if inside(position, centres[i]) {
            continue;
        }
        let d = position.sub(centres[i]);
        let p = centres[i].add_scaled_vector(d.normalize(), radius);
        if inside(p, centres[1 - i]) {
            fitted = Some(p);
            break;
        }
    }
    let mut fitted = fitted.unwrap_or_else(|| {
        centre.add_scaled_vector(radial.normalize(), m::max(0.0, radius * radius - distance * distance / 4.0).sqrt())
    });
    for i in 0..2 {
        if !outside_inner(fitted, centres[i]) {
            let direction = fitted.sub(centres[i]).normalize();
            let candidate = centres[i].add_scaled_vector(direction, minimum);
            fitted = if inside(candidate, centres[0])
                && inside(candidate, centres[1])
                && outside_inner(candidate, centres[1 - i])
            {
                candidate
            } else if distance * 0.5 >= minimum {
                centre
            } else {
                centre.add_scaled_vector(radial.normalize(), (minimum * minimum - distance * distance / 4.0).sqrt())
            };
        }
    }
    sk.model.graph[group].position = sk.model.graph.world_to_local(root, fitted);
    sk.model.graph.update_matrix_world(group, true);
}
#[allow(clippy::too_many_arguments)]
pub(super) fn pose_weapon(
    sk: &mut Skeleton,
    p: &Value,
    aim_p: f64,
    aim_y: f64,
    prone: f64,
    support: f64,
    sling: f64,
    special: bool,
    grips: [Option<Socket>; 2],
    native_grip: bool,
) {
    let root = sk.bone("root");
    let chest = sk.bone("chest");
    let head = sk.bone("head");
    let pelvis = sk.bone("pelvis");
    let w = sk.weapon_model.as_ref().unwrap();
    let group = w.group;
    let key = w.key.clone();
    let sub = w.sub.clone();
    let butt = if w.anchors.get("butt").is_some() { w.anchor("butt") } else { Vector3::new(0.0, -0.1, 0.3) };
    let er = w.sight["eyeRelief"].as_f64().filter(|n| *n != 0.0).unwrap_or(0.075);
    let cls = p["cls"].as_str().filter(|s| !s.is_empty()).unwrap_or("rifle");
    let ads = n(p, "ads");
    let spr = n(p, "lower");
    let eye = sk.model.graph.local_to_world(head, Vector3::new(0.0, 0.09, -0.095));
    let eye = sk.model.graph.world_to_local(root, eye);
    let aim = quat([aim_p, aim_y, 0.0]);
    let a = Vector3::new(0.0, 0.0, -er).apply_quaternion(aim).add(eye);
    let low_pitch = if cls == "pistol" {
        -0.75
    } else if cls == "law" {
        -0.1
    } else {
        -0.6 * (1.0 - 0.7 * prone)
    };
    let low = quat([
        aim_p * 0.3 + low_pitch - spr * 0.1,
        aim_y * 0.5 + spr * 0.9 + if native_grip { 1.2 } else { 0.0 },
        -spr * 0.5,
    ]);
    let b = sk.model.graph.local_to_world(
        chest,
        if cls == "pistol" { Vector3::new(0.04, 0.02, -0.38) } else { Vector3::new(0.15, 0.13, -0.12) },
    );
    let mut b = sk.model.graph.world_to_local(root, b);
    if cls != "pistol" {
        b = b.sub(butt.apply_quaternion(low));
    }
    let k2 = m::max(ads * ads * (3.0 - 2.0 * ads), prone * 0.72);
    sk.model.graph[group].position = b.lerp(a, k2);
    sk.model.graph[group].set_quaternion(low.slerp(aim, k2));
    if support > 0.0 {
        let b = sk.model.graph.get_world_position(chest);
        let mut b = sk.model.graph.world_to_local(root, b);
        b.x += 0.37;
        b.y += 0.14;
        b.z -= 0.45;
        sk.model.graph[group].position = sk.model.graph[group].position.lerp(b, support);
        let q = sk.model.graph[group].quaternion().slerp(quat([0.12, 0.0, 0.0]), support);
        sk.model.graph[group].set_quaternion(q);
        sk.model.graph[group].position.y += 0.18 * ads * m::sin(std::f64::consts::PI * support);
    }
    if !special && key == "M16A1" && !native_grip {
        crate::weaponclearance::clear_rifle(sk, prone, ads);
    }
    if sling > 0.0 {
        let b = sk.model.graph.local_to_world(chest, Vector3::new(0.02, 0.02, 0.2));
        let b = sk.model.graph.world_to_local(root, b);
        let wq = sk.model.graph.get_world_quaternion(chest);
        let pq = sk.model.graph.get_world_quaternion(root);
        let q = pq.invert().multiply(wq).multiply(quat_xyz([1.35, 0.0, 0.55]));
        sk.model.graph[group].position = sk.model.graph[group].position.lerp(b, sling);
        let q = sk.model.graph[group].quaternion().slerp(q, sling);
        sk.model.graph[group].set_quaternion(q);
    }
    if n(&sk.state, "seatW") > 0.0 && sling <= 0.0 {
        let q = quat_xyz([std::f64::consts::PI / 2.0 - 0.12, 0.0, 0.0]);
        let seated = smooth(n(&sk.state, "seatW"));
        let qq = sk.model.graph[group].quaternion().slerp(q, seated);
        sk.model.graph[group].set_quaternion(qq);
        let b = Vector3::new(0.0, 0.03, if key == "M16A1" && sub.is_none() { -0.32 } else { -0.42 })
            .sub(butt.apply_quaternion(q));
        sk.model.graph[group].position = sk.model.graph[group].position.lerp(b, seated);
    }
    if truth(&p["weaponState"]) {
        sk.weapon_model.as_mut().unwrap().set_state(&mut sk.model, &p["weaponState"]);
    }
    sk.model.graph.update_matrix_world(group, true);
    if native_grip {
        fit_native_reach(sk, grips);
    }
    let w = sk.weapon_model.as_ref().unwrap();
    let mut right = sk.model.graph.local_to_world(group, w.anchor("grip"));
    let fore = if cls == "gl" {
        "magGrip"
    } else if cls == "mg" && prone > 0.5 {
        "stockTop"
    } else {
        "fore"
    };
    let mut left = sk.model.graph.local_to_world(group, w.anchor(fore));
    if cls == "pistol" {
        left = sk.model.graph.local_to_world(group, w.anchor("fore"));
    }
    if let Some(s) = grips[1] {
        right = wrist(sk, s);
    }
    if let Some(s) = grips[0] {
        left = wrist(sk, s);
    }
    let act = &p["action"];
    let name = act["name"].as_str().unwrap_or("");
    let mut action_weight = 0.0;
    if truth(act)
        && n(act, "p") < 1.0
        && ["reload", "speed", "tactical", "checkMag", "ia", "charge", "barrel"].iter().any(|s| name.contains(s))
    {
        let pouch = sk.model.graph.local_to_world(pelvis, Vector3::new(-0.1, 0.0, -0.17));
        let anchor = sk.weapon_model.as_ref().unwrap().anchor(if name == "charge" || name == "ia" {
            "charging"
        } else {
            "magwell"
        });
        let mut mw = sk.model.graph.local_to_world(group, anchor);
        let p = clamp(n(act, "p"), 0.0, 1.0);
        let ramp = |a: f64, b: f64| smooth(clamp((p - a) / (b - a), 0.0, 1.0));
        if name == "charge" || name == "ia" {
            action_weight = ramp(0.0, 0.22) * (1.0 - ramp(0.72, 1.0));
        } else if name == "checkMag" {
            action_weight = ramp(0.0, 0.16) * (1.0 - ramp(0.8, 1.0));
        } else {
            mw = mw.lerp(pouch, ramp(0.12, 0.36) * (1.0 - ramp(0.58, 0.78)));
            action_weight = ramp(0.0, 0.1) * (1.0 - ramp(0.86, 1.0));
        }
        left = left.lerp(mw, action_weight);
    }
    let rootq = sk.model.graph.get_world_quaternion(root);
    let pole_r = Vector3::new(0.6 + prone * 0.5 + support * 0.7, (-1.0 + prone * 0.65) * (1.0 - 0.8 * support), 0.3)
        .apply_quaternion(rootq);
    let pole_l = Vector3::new(-0.5 - prone * 0.45 - support * 0.7, (-1.0 + prone * 0.6) * (1.0 - 0.8 * support), 0.1)
        .apply_quaternion(rootq);
    ik_arm(sk, "R", right, pole_r);
    ik_arm(sk, "L", left, pole_l);
    for (i, side) in ["L", "R"].iter().enumerate() {
        let hand = sk.bone(&format!("hand{side}"));
        let pq = sk.model.graph.get_world_quaternion(sk.model.graph[hand].parent().unwrap());
        let wq = sk.model.graph.get_world_quaternion(group);
        let mut q = quat_xyz([-std::f64::consts::PI / 2.0 + 0.3, 0.0, if i == 0 { 0.5 } else { -0.4 }]);
        if let Some(socket) = grips[i] {
            let mut q2 = socket.rotation;
            if i == 0 && action_weight > 0.0 {
                q2 = q2.slerp(q, action_weight);
            }
            q = q2;
        }
        sk.model.graph[hand].set_quaternion(pq.invert().multiply(wq).multiply(q));
    }
}
