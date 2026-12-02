#![allow(dead_code)]
// Test-side adapter only; the production ngc-war adapter is read-only.
use std::cell::RefCell;

use ngc_infantry::marine::Marine;
use serde_json::{Value, json};

use ngc_war::groundwar::groundsim::{BodyCmd, BodyHit, BodyHitIn, MAR_PARTS, MarBody, MarineBody};

/// A Marine's body on `ngc_infantry::marine::Marine`.
#[derive(Debug)]
pub struct TestBody {
    m: RefCell<Marine>,
    st: MarBody,
}

/// marine.js's state from groundsim's view of it.
fn write_in(s: &mut Value, b: &MarBody) {
    s["x"] = json!(b.x);
    s["y"] = json!(b.y);
    s["z"] = json!(b.z);
    s["yaw"] = json!(b.yaw);
    s["vx"] = json!(b.vx);
    s["vz"] = json!(b.vz);
    s["speed"] = json!(b.speed);
    s["alive"] = json!(b.alive);
    s["able"] = json!(b.able);
    s["why"] = json!(b.why);
    s["laws"] = json!(b.laws);
    s["gl"] = json!(b.gl);
    s["frags"] = json!(b.frags);
    for (k, p) in MAR_PARTS.iter().enumerate() {
        s["hp"][*p] = json!(b.hp[k]);
    }
    s["stance"] = json!(b.stance);
    s["stanceFrom"] = json!(b.stance_from);
    s["stanceTo"] = json!(b.stance_to);
    s["stanceT"] = json!(b.stance_t);
    s["gait"] = json!(b.gait);
    s["wounded"] = json!(b.wounded);
    s["mags"] = json!(b.mags);
}
/// groundsim's view of marine.js's state.
fn read_out(m: &Marine) -> MarBody {
    let s = &m.state;
    let f = |k: &str| {
        s[k].as_f64()
            .unwrap_or_else(|| panic!("marine state {k}: {}", s[k]))
    };
    let t = |k: &str| {
        s[k].as_str()
            .unwrap_or_else(|| panic!("marine state {k}"))
            .to_string()
    };
    MarBody {
        x: f("x"),
        y: f("y"),
        z: f("z"),
        yaw: f("yaw"),
        vx: f("vx"),
        vz: f("vz"),
        speed: f("speed"),
        alive: s["alive"].as_bool().unwrap(),
        able: s["able"].as_bool().unwrap(),
        why: t("why"),
        laws: f("laws"),
        gl: f("gl"),
        frags: f("frags"),
        hp: std::array::from_fn(|k| s["hp"][MAR_PARTS[k]].as_f64().unwrap()),
        stance: t("stance"),
        stance_from: t("stanceFrom"),
        stance_to: t("stanceTo"),
        stance_t: m.stance_t(),
        gait: f("gait"),
        wounded: f("wounded"),
        mags: f("mags"),
    }
}

/// The keys of marine.js's state that groundsim does not see (see [`TestBody::full`]).
pub const FULL_KEYS: [&str; 14] = [
    "id",
    "side",
    "kind",
    "role",
    "seed",
    "deadT",
    "rounds",
    "firedT",
    "fireKind",
    "stanceDur",
    "headN",
    "hits",
    "trunkRolled",
    "trunkKia",
];

impl TestBody {
    /// `createMarine({ id, role, x, z, yaw, env, seed })`.
    pub fn create(
        id: u64,
        role: &str,
        x: f64,
        z: f64,
        yaw: f64,
        seed: Option<f64>,
        env: &dyn Fn(f64, f64) -> f64,
    ) -> Self {
        let mut o = json!({ "id": id, "role": role, "x": x, "z": z, "yaw": yaw });
        if let Some(s) = seed {
            o["seed"] = json!(s);
        }
        let m = Marine::new(&o, Some(env));
        let st = read_out(&m);
        TestBody {
            m: RefCell::new(m),
            st,
        }
    }
    /// A body as it stands: groundsim's view and the rest of marine.js's state (`full`: [`FULL_KEYS`], null for what
    /// the JS has not set yet).
    pub fn from_state(st: MarBody, full: &Value) -> Self {
        let mut s = json!({ "vx": 0, "events": [], "hp": {} });
        write_in(&mut s, &st);
        for k in FULL_KEYS {
            if !full[k].is_null() || k == "fireKind" {
                s[k] = full[k].clone();
            }
        }
        TestBody {
            m: RefCell::new(Marine { state: s }),
            st,
        }
    }
    /// The rest of marine.js's state, [`FULL_KEYS`] (null: not set).
    pub fn full(&self) -> Value {
        let m = self.m.borrow();
        let mut o = serde_json::Map::new();
        for k in FULL_KEYS {
            o.insert(k.into(), m.state.get(k).cloned().unwrap_or(Value::Null));
        }
        Value::Object(o)
    }
    /// marine.js's `M.stanceDur` (None: not set yet: the body has not changed stance since it was made).
    pub fn stance_dur(&self) -> Option<f64> {
        self.m.borrow().state["stanceDur"].as_f64()
    }
    /// The infantry body with groundsim's writes copied in.
    fn synced(&self) -> std::cell::RefMut<'_, Marine> {
        let mut m = self.m.borrow_mut();
        write_in(&mut m.state, &self.st);
        m
    }
}

impl MarineBody for TestBody {
    fn st(&self) -> &MarBody {
        &self.st
    }
    fn st_mut(&mut self) -> &mut MarBody {
        &mut self.st
    }
    fn height(&self) -> f64 {
        self.synced().height()
    }
    fn step(&mut self, dt: f64, c: &BodyCmd, env: &dyn Fn(f64, f64) -> f64) {
        let mut cmd = json!({});
        if let Some(v) = c.vx {
            cmd["vx"] = json!(v);
        }
        if let Some(v) = c.vz {
            cmd["vz"] = json!(v);
        }
        if let Some(s) = &c.stance {
            cmd["stance"] = json!(s);
        }
        if let Some(f) = c.face {
            cmd["face"] = json!(f);
        }
        if let Some(k) = c.crawl {
            cmd["crawl"] = json!(k);
        }
        let st = {
            let mut m = self.synced();
            // (envLand: the height only, no water)
            m.step(dt, &cmd, env, None);
            read_out(&m)
        };
        self.st = st;
    }
    fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        self.synced().seg_hit(a, b, pad)
    }
    fn hit(&mut self, h: &BodyHitIn) -> BodyHit {
        let mut o = json!({ "hp": h.hp, "kind": h.kind });
        if let Some(p) = h.point {
            o["point"] = json!({ "x": p[0], "y": p[1], "z": p[2] });
        }
        if let Some(w) = &h.why {
            o["why"] = json!(w);
        }
        let (r, st) = {
            let mut m = self.synced();
            let r = m.hit(&o);
            (r, read_out(&m))
        };
        self.st = st;
        BodyHit {
            part: r["part"].as_str().map(String::from),
            kia: r["kia"].as_bool().unwrap(),
            wia: r["wia"].as_bool().unwrap(),
        }
    }
    fn part_at(&self, p: [f64; 3]) -> String {
        self.synced().part_at(p).into()
    }
}
