//! JSON snapshot of rifleman.js's projectile with arbitrary host owner/target ids.
use crate::ballistics as b;
use serde_json::{Value, json};
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
pub(super) fn round_value(r: &b::Round) -> Value {
    let mut v = json!({"key":r.key,"name":r.name,"cal":r.cal,"mass":r.mass,"cart":r.cart,"mv":r.mv,"mvSd":r.mv_sd,"model":r.model,"area":r.area,"bcSI":r.bc_si,"kCD":r.k_cd,"kG":r.k_g});
    let o = v.as_object_mut().unwrap();
    for (k, x) in
        [("bc", r.bc), ("cd", r.cd), ("pen", r.pen), ("dmg", r.dmg), ("maxRange", r.max_range), ("tracer", r.tracer)]
    {
        if let Some(x) = x {
            o.insert(k.into(), json!(x));
        }
    }
    if let Some(arm) = r.arm {
        o.insert("arm".into(), json!(arm));
    }
    if let Some(blast) = &r.blast {
        o.insert("blast".into(), json!({"r":blast.r,"rMax":blast.r_max,"armour":blast.armour}));
    }
    if r.explosive {
        o.insert("explosive".into(), json!(true));
    }
    v
}
fn parse_round(v: &Value) -> b::Round {
    if let Some(key) = v.as_str() {
        return b::round(key).clone();
    }
    b::Round {
        key: v["key"].as_str().unwrap().into(),
        name: v["name"].as_str().unwrap().into(),
        model: v["model"].as_str().unwrap().into(),
        cal: n(&v["cal"]),
        mass: n(&v["mass"]),
        cart: n(&v["cart"]),
        mv: n(&v["mv"]),
        mv_sd: n(&v["mvSd"]),
        bc: v["bc"].as_f64(),
        cd: v["cd"].as_f64(),
        pen: v["pen"].as_f64(),
        dmg: v["dmg"].as_f64(),
        max_range: v["maxRange"].as_f64(),
        tracer: v["tracer"].as_f64(),
        arm: v["arm"].as_array().map(|a| [n(&a[0]), n(&a[1])]),
        blast: v["blast"].as_object().map(|_| b::Blast {
            r: n(&v["blast"]["r"]),
            r_max: n(&v["blast"]["rMax"]),
            armour: n(&v["blast"]["armour"]),
        }),
        explosive: v["explosive"] == true,
        area: n(&v["area"]),
        bc_si: n(&v["bcSI"]),
        k_cd: n(&v["kCD"]),
        k_g: n(&v["kG"]),
    }
}
pub(super) fn parse_projectile(v: &Value) -> b::Projectile {
    b::Projectile {
        round: parse_round(&v["round"]),
        x: n(&v["x"]),
        y: n(&v["y"]),
        z: n(&v["z"]),
        px: n(&v["px"]),
        py: n(&v["py"]),
        pz: n(&v["pz"]),
        ox: n(&v["ox"]),
        oy: n(&v["oy"]),
        oz: n(&v["oz"]),
        vx: n(&v["vx"]),
        vy: n(&v["vy"]),
        vz: n(&v["vz"]),
        v: n(&v["v"]),
        t: n(&v["t"]),
        dist: n(&v["dist"]),
        alive: v["alive"].as_bool().unwrap(),
        armed: v["armed"].as_bool().unwrap(),
        pens: v["pens"].as_u64().unwrap() as u32,
        rics: v["rics"].as_u64().unwrap() as u32,
        owner: v["owner"].as_u64(),
        side: v["side"].as_u64().unwrap() as u32,
        tracer: v["tracer"].as_bool().unwrap(),
        id: v["id"].as_u64().unwrap(),
        max_t: n(&v["maxT"]),
        arm_dist: n(&v["armDist"]),
    }
}
pub(super) fn projectile(p: &b::Projectile) -> Value {
    json!({"round":round_value(&p.round),"x":p.x,"y":p.y,"z":p.z,"px":p.px,"py":p.py,"pz":p.pz,"ox":p.ox,"oy":p.oy,"oz":p.oz,"vx":p.vx,"vy":p.vy,"vz":p.vz,"v":p.v,"t":p.t,"dist":p.dist,"alive":p.alive,"armed":p.armed,"pens":p.pens,"rics":p.rics,"owner":p.owner,"side":p.side,"tracer":p.tracer,"id":p.id,"maxT":p.max_t,"armDist":p.arm_dist})
}
