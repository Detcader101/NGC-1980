//! Grounded stance choreography, in the source actor frame and metres.
use crate::soldiermodel::{Skeleton, StancePose};
use ngc_core::{
    jsmath as m,
    three::{Euler, Order, Quaternion, Vector3},
};
#[derive(Clone, Debug)]
pub struct Route {
    pub from: &'static str,
    pub to: &'static str,
    pub t: f64,
    pub weight: f64,
    pub knee: Option<Vector3>,
}
fn clamp(x: f64, a: f64, b: f64) -> f64 {
    m::max(a, m::min(b, x))
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn turn(e: [f64; 3]) -> Quaternion {
    Quaternion::from_euler(Euler::new(e[0], e[1], e[2], Order::YXZ))
}
pub fn stance_route(from: &str, to: &str, t: f64) -> Option<Route> {
    let order = ["stand", "crouch", "prone"];
    let a = order.iter().position(|s| *s == from)? as i32;
    let b = order.iter().position(|s| *s == to)? as i32;
    if a == b || t >= 1.0 {
        return None;
    }
    let path = a as f64 + (b - a) as f64 * clamp(t, 0.0, 1.0);
    let low = path <= 1.0;
    let phase = if low { path } else { path - 1.0 };
    let envelope = |x: f64| smooth(clamp(x / 0.5, 0.0, 1.0)) * (1.0 - smooth(clamp((x - 0.5) / 0.5, 0.0, 1.0)));
    Some(Route {
        from: if low { "stand" } else { "crouch" },
        to: if low { "crouch" } else { "prone" },
        t: phase,
        weight: if (a - b).abs() > 1 { m::max(envelope(t), envelope(phase)) } else { envelope(t) },
        knee: None,
    })
}
fn ankle(p: &StancePose, side: &str) -> (Vector3, Quaternion, Vector3, Vector3) {
    let mut q = turn(p["pelvis"]);
    let mut out = Vector3::new(if side == "L" { -0.095 } else { 0.095 }, -0.06, 0.0)
        .apply_quaternion(q)
        .add(Vector3::new(p.pos[0], p.pos[1], p.pos[2]));
    let hip = out;
    q = q.multiply(turn(p[&format!("thigh{side}")]));
    out = out.add(Vector3::new(0.0, -0.44, 0.0).apply_quaternion(q));
    let joint = out;
    q = q.multiply(turn(p[&format!("shin{side}")]));
    out = out.add(Vector3::new(0.0, -0.42, 0.0).apply_quaternion(q));
    let rot = q.multiply(turn(p[&format!("foot{side}")]));
    (out, rot, joint, hip)
}
pub fn floor_pole(
    direction: Vector3,
    desired: Vector3,
    centre_y: f64,
    radius: f64,
    floor_y: f64,
    exact: bool,
    axis: Option<Vector3>,
) -> Vector3 {
    let dot_axis = axis.map_or(direction.y, |a| direction.dot(a));
    let vertical = m::max(0.0, 1.0 - dot_axis * dot_axis).sqrt();
    if vertical < 1e-7 || radius < 1e-7 {
        return desired;
    }
    let up = axis.unwrap_or(Vector3::new(0.0, 1.0, 0.0)).add_scaled_vector(direction, -dot_axis).normalize();
    let want = clamp((floor_y - centre_y) / (radius * vertical), -1.0, 1.0);
    let dot = desired.dot(up);
    if !exact && dot >= want {
        return desired;
    }
    let mut across = desired.add_scaled_vector(up, -dot);
    if across.length_sq() < 1e-10 {
        across = direction.cross(up);
    }
    across = across.normalize();
    up.multiply_scalar(want).add_scaled_vector(across, (1.0 - want * want).sqrt())
}
/// Like source, `target` is mutated from root-local to a clamped world point.
#[allow(clippy::too_many_arguments)]
pub fn stance_leg(
    sk: &mut Skeleton,
    side: &str,
    target: &mut Vector3,
    rotation: Quaternion,
    hint: Option<Vector3>,
    knee_y: Option<f64>,
    contact: bool,
    axis: Option<Vector3>,
) {
    let root = sk.bone("root");
    let upper = sk.bone(&format!("thigh{side}"));
    let lower = sk.bone(&format!("shin{side}"));
    let foot = sk.bone(&format!("foot{side}"));
    let g = &mut sk.model.graph;
    g.update_matrix_world(root, true);
    let root_q = g.get_world_quaternion(root);
    let hip = g.get_world_position(upper);
    *target = g.local_to_world(root, *target);
    let dir = target.sub(hip);
    let length = clamp(dir.length(), 0.08, 0.858);
    let dir = dir.normalize();
    *target = hip.add_scaled_vector(dir, length);
    let along = (0.44 * 0.44 - 0.42 * 0.42 + length * length) / (2.0 * length);
    let height = m::max(0.0, 0.44 * 0.44 - along * along).sqrt();
    let mut pole = if let Some(hint) = hint {
        g.local_to_world(root, hint).sub(hip).add_scaled_vector(dir, -along)
    } else {
        Vector3::new(if side == "L" { -0.25 } else { 0.25 }, 0.0, -1.0).apply_quaternion(root_q)
    };
    pole = pole.add_scaled_vector(dir, -pole.dot(dir)).normalize();
    pole = floor_pole(
        dir,
        pole,
        axis.map_or(hip.y + dir.y * along, |a| hip.dot(a) + dir.dot(a) * along),
        height,
        knee_y.unwrap_or(g[root].position.y + 0.075),
        contact,
        axis,
    );
    let knee = hip.add_scaled_vector(dir, along).add_scaled_vector(pole, height);
    let parent = g.get_world_quaternion(g[upper].parent().unwrap());
    let down = Vector3::new(0.0, -1.0, 0.0);
    g[upper].set_quaternion(Quaternion::from_unit_vectors(
        down,
        knee.sub(hip).normalize().apply_quaternion(parent.invert()),
    ));
    g.update_world_matrix(upper, false, false);
    let parent = g.get_world_quaternion(upper);
    g[lower].set_quaternion(Quaternion::from_unit_vectors(
        down,
        target.sub(knee).normalize().apply_quaternion(parent.invert()),
    ));
    g.update_world_matrix(lower, false, false);
    let parent = g.get_world_quaternion(lower);
    g[foot].set_quaternion(parent.invert().multiply(root_q).multiply(rotation));
}
pub fn tuck_legs(sk: &mut Skeleton, route: &mut Route, a: &StancePose, b: &StancePose, standing_targets: [Vector3; 2]) {
    let t = smooth(route.t);
    let legs = t;
    let pelvis = sk.bone("pelvis");
    let root = sk.bone("root");
    if route.to == "prone" {
        sk.model.graph[pelvis].position.y += 0.06 * m::pow(m::sin(std::f64::consts::PI * route.t), 2.0);
    }
    sk.model.graph.update_matrix_world(root, true);
    let mut targets = [Vector3::ZERO; 2];
    let mut rotations = [Quaternion::IDENTITY; 2];
    let mut hints = [Vector3::ZERO; 2];
    for i in 0..2 {
        let side = if i == 0 { "L" } else { "R" };
        let (mut fka, mut ra, ka, ha) = ankle(a, side);
        let (fkb, rb, kb, _) = ankle(b, side);
        if i == 0 && route.to == "prone" {
            route.knee = Some(ha.lerp(ka, 0.4));
        }
        if route.from == "stand" {
            fka = standing_targets[i];
            ra = Quaternion::IDENTITY;
        }
        targets[i] = fka.lerp(fkb, legs);
        rotations[i] = ra.slerp(rb, t);
        hints[i] = ka.lerp(kb, legs);
        if route.to == "prone" {
            let thigh = sk.bone(&format!("thigh{side}"));
            let hip = sk.model.graph.get_world_position(thigh);
            let hip = sk.model.graph.world_to_local(root, hip);
            let fold = m::pow(m::sin(std::f64::consts::PI * route.t), 2.0);
            let knee_z = hip.z - m::max(0.01, 0.44_f64.powi(2) - (hip.y - 0.075).powi(2)).sqrt();
            let tucked = Vector3::new(
                if i == 1 { 0.095 } else { -0.095 },
                0.205,
                knee_z + (0.42_f64.powi(2) - 0.13_f64.powi(2)).sqrt(),
            );
            let tucked_knee = Vector3::new(if i == 1 { 0.13 } else { -0.13 }, 0.075, knee_z);
            targets[i] = targets[i].lerp(tucked, fold);
            hints[i] = hints[i].lerp(tucked_knee, fold);
            rotations[i] = rotations[i].slerp(turn([-1.0, 0.0, 0.0]), fold);
        }
        let mut bottom = f64::INFINITY;
        for x in [-0.054, 0.054] {
            for z in [-0.189, 0.069] {
                bottom = m::min(bottom, Vector3::new(x, -0.071, z).apply_quaternion(rotations[i]).y);
            }
        }
        targets[i].y = m::max(targets[i].y, 0.004 - bottom);
    }
    for i in 0..2 {
        stance_leg(
            sk,
            if i == 1 { "R" } else { "L" },
            &mut targets[i],
            rotations[i],
            Some(hints[i]),
            None,
            false,
            None,
        );
    }
}
