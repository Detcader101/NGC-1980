use super::*;
use ngc_core::{
    jsmath as m,
    three::{Euler, Order, Quaternion},
};
pub(crate) fn clamp(x: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, x))
}
pub(crate) fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
pub(crate) fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
pub(crate) fn n(p: &Value, k: &str) -> f64 {
    p[k].as_f64().unwrap_or(0.0)
}
pub(crate) fn v(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
pub(crate) fn quat(e: [f64; 3]) -> Quaternion {
    Quaternion::from_euler(Euler::new(e[0], e[1], e[2], Order::YXZ))
}
pub(crate) fn quat_xyz(e: [f64; 3]) -> Quaternion {
    Quaternion::from_euler(Euler::xyz(e[0], e[1], e[2]))
}
pub(crate) fn value_q(q: Quaternion) -> Value {
    json!({"$math":"DQuat","value":[q.x,q.y,q.z,q.w]})
}
pub(crate) fn value_v(v: Vector3) -> Value {
    json!({"$math":"DVec3","value":[v.x,v.y,v.z]})
}
pub(crate) fn read_q(a: &Value) -> Quaternion {
    let a = &a["value"];
    Quaternion::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), a[3].as_f64().unwrap())
}
pub(crate) fn read_v(a: &Value) -> Vector3 {
    v(&a["value"])
}
pub(crate) fn set_q(sk: &mut Skeleton, bone: &str, q: Quaternion) {
    let id = sk.bone(bone);
    sk.model.graph[id].set_quaternion(q);
}
pub(crate) fn mul_q(sk: &mut Skeleton, bone: &str, q: Quaternion) {
    let id = sk.bone(bone);
    let q = sk.model.graph[id].quaternion().multiply(q);
    sk.model.graph[id].set_quaternion(q);
}
