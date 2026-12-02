//! The source's local sphere/box and nine-sphere capsule ray tests and MEDINV armour projection.
use super::math::{n, v};
use super::*;
use ngc_core::{jsmath as m, three::Vector3};
use std::sync::OnceLock;
pub fn hitboxes() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(||{
 let mut h=vec![json!({"part":"head","bone":"head","type":"sphere","c":[0,0.1,-0.01],"r":0.115,"armour":"helmet"}),json!({"part":"neck","bone":"neck","type":"capsule","a":[0,-0.02,0],"b":[0,0.08,0],"r":0.06}),json!({"part":"thorax","bone":"chest","type":"box","c":[0,0.07,0],"h":[0.18,0.16,0.12],"armour":"vest"}),json!({"part":"stomach","bone":"spine","type":"box","c":[0,0.09,0],"h":[0.16,0.12,0.11],"armour":"vest"}),json!({"part":"stomach","bone":"pelvis","type":"box","c":[0,-0.02,0],"h":[0.17,0.1,0.11]})];
 for side in ["L","R"]{let part=format!("arm{side}");for (bone,len,r) in [("upperArm",0.3,0.055),("forearm",0.27,0.045)]{h.push(json!({"part":part,"bone":format!("{bone}{side}"),"type":"capsule","a":[0,0,0],"b":[0,-len,0],"r":r}));}h.push(json!({"part":part,"bone":format!("hand{side}"),"type":"sphere","c":[0,-0.07,0],"r":0.05}));}
 for side in ["L","R"]{let part=format!("leg{side}");for (bone,len,r) in [("thigh",0.44,0.08),("shin",0.42,0.06)]{h.push(json!({"part":part,"bone":format!("{bone}{side}"),"type":"capsule","a":[0,0,0],"b":[0,-len,0],"r":r}));}h.push(json!({"part":part,"bone":format!("foot{side}"),"type":"box","c":[0,-0.03,-0.06],"h":[0.05,0.05,0.14]}));}json!(h)
 })
}
pub fn kit_armour() -> Value {
    json!({"helmet":[{"material":"helmet","thickness":1.2,"item":"M1 helmet"}],"vest":[{"material":"vest","thickness":6,"item":"M1955 flak vest"}]})
}
fn sphere(o: Vector3, d: Vector3, c: Vector3, r: f64) -> f64 {
    let ox = o.x - c.x;
    let oy = o.y - c.y;
    let oz = o.z - c.z;
    let b = ox * d.x + oy * d.y + oz * d.z;
    let cc = ox * ox + oy * oy + oz * oz - r * r;
    let dd = d.x * d.x + d.y * d.y + d.z * d.z;
    let disc = b * b - dd * cc;
    if disc < 0.0 {
        return f64::INFINITY;
    }
    let t = (-b - disc.sqrt()) / dd;
    if t >= 0.0 {
        t
    } else if cc < 0.0 {
        0.0
    } else {
        f64::INFINITY
    }
}
fn shape(h: &Value, o: Vector3, d: Vector3) -> f64 {
    if h["type"] == "sphere" {
        return sphere(o, d, v(&h["c"]), n(h, "r"));
    }
    if h["type"] == "box" {
        let mut t0 = f64::NEG_INFINITY;
        let mut t1 = f64::INFINITY;
        for i in 0..3 {
            let oi = [o.x, o.y, o.z][i] - h["c"][i].as_f64().unwrap();
            let di = [d.x, d.y, d.z][i];
            let half = h["h"][i].as_f64().unwrap();
            if di.abs() < 1e-9 {
                if oi.abs() > half {
                    return f64::INFINITY;
                }
                continue;
            }
            let mut a = (-half - oi) / di;
            let mut b = (half - oi) / di;
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            t0 = m::max(t0, a);
            t1 = m::min(t1, b);
            if t0 > t1 {
                return f64::INFINITY;
            }
        }
        return if t0 >= 0.0 {
            t0
        } else if t1 >= 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
    }
    let a = v(&h["a"]);
    let b = v(&h["b"]).sub(a);
    let mut best = f64::INFINITY;
    for k in 0..=8 {
        let s = k as f64 / 8.0;
        let t = sphere(o, d, Vector3::new(a.x + b.x * s, a.y + b.y * s, a.z + b.z * s), n(h, "r"));
        if t < best {
            best = t;
        }
    }
    best
}
/// Caller updates world matrices first, like the JS renderer/host. Direction is a unit world ray.
pub fn raycast_hitboxes(
    sk: &mut Skeleton,
    origin: Vector3,
    direction: Vector3,
    max_dist: f64,
    kit: Option<&Value>,
) -> Option<Value> {
    let pelvis = sk.bone("pelvis");
    let ctr = sk.model.graph.get_world_position(pelvis);
    let cx = origin.x - ctr.x;
    let cy = origin.y - ctr.y;
    let cz = origin.z - ctr.z;
    let b = cx * direction.x + cy * direction.y + cz * direction.z;
    let c2 = cx * cx + cy * cy + cz * cz - 1.69;
    if b * b - c2 < 0.0 || (b > 0.0 && c2 > 0.0) {
        return None;
    }
    let mut best: Option<Value> = None;
    for h in hitboxes().as_array().unwrap() {
        let name = h["bone"].as_str().unwrap();
        let Some((_, bone)) = sk.bones.iter().find(|(n, _)| n == name) else {
            continue;
        };
        let inv = sk.model.graph[*bone].matrix_world.invert();
        let o = origin.apply_matrix4(&inv);
        let d = direction.transform_direction(&inv);
        let t = shape(h, o, d);
        if t < max_dist && best.as_ref().is_none_or(|b| t < n(b, "dist")) {
            let p = o.add_scaled_vector(d, t);
            let mut result = json!({"part":h["part"],"dist":t,"bone":h["bone"],"local":[p.x,p.y,p.z]});
            if let Some(k) = h.get("armour") {
                result["armourKey"] = k.clone();
            }
            best = Some(result);
        }
    }
    let mut best = best?;
    let distance = n(&best, "dist");
    best["x"] = json!(origin.x + direction.x * distance);
    best["y"] = json!(origin.y + direction.y * distance);
    best["z"] = json!(origin.z + direction.z * distance);
    let kit = kit.unwrap_or(&sk.kit);
    best["armour"] =
        if best["armourKey"] == "helmet" && kit["helmet"] != false && best["local"][1].as_f64().unwrap() > 0.08 {
            kit_armour()["helmet"].clone()
        } else if best["armourKey"] == "vest" && kit["vest"] != false {
            kit_armour()["vest"].clone()
        } else {
            json!([])
        };
    Some(best)
}
