//! The TAPE replay harness (tools/golden/war/think.mjs, orders.mjs): the dice the JS drew during one call, the
//! builder calls into other domains (makeAir / buildAA / makeShip) and the sea-lane queries, given back in order.
use super::warstate::unit_of;
use ngc_golden::{Value, f64s};
use ngc_war::dice::Dice;
use ngc_war::think::{Builders, NavQueries};
use ngc_war::war::{Structure, Target, War};
use std::cell::Cell;
use std::rc::Rc;

/// The dice the JS drew during the call, in order; `pos` is the cursor.
pub struct TapeDice {
    pub draws: Vec<f64>,
    pub pos: Rc<Cell<usize>>,
}
impl Dice for TapeDice {
    fn random(&mut self) -> f64 {
        let p = self.pos.get();
        let v = self
            .draws
            .get(p)
            .copied()
            .unwrap_or_else(|| panic!("think drew more dice than the JS ({})", self.draws.len()));
        self.pos.set(p + 1);
        v
    }
}

pub struct TapeCalls<'a> {
    pub pos: Rc<Cell<usize>>,
    pub calls: &'a [Value],
    pub k: usize,
    pub log: Vec<String>,
}
impl TapeCalls<'_> {
    fn next(&mut self, _d: &mut dyn Dice, name: &str, args: Vec<Value>) -> &Value {
        let c = self.calls.get(self.k).unwrap_or_else(|| panic!("an extra builder call {name} {args:?}"));
        self.k += 1;
        if c["fn"] != name || norm(c["args"].clone()) != norm(Value::Array(args.clone())) {
            self.log.push(format!("call {} {:?}: JS {} {}", name, args, c["fn"], c["args"]));
        }
        // the cursor: the builder starts where the JS's started and draws what it drew
        if self.pos.get() as u64 != c["d0"].as_u64().unwrap() {
            self.log.push(format!("{name}: dice cursor {} where the JS was at {}", self.pos.get(), c["d0"]));
        }
        self.pos.set(c["d1"].as_u64().unwrap() as usize);
        c
    }
}

pub fn num(v: f64) -> Value {
    serde_json::json!(v)
}
pub fn tgt_json(t: Target) -> Value {
    match t {
        Target::None => Value::Null,
        Target::Player => serde_json::json!({ "player": true }),
        Target::Island(i) => serde_json::json!({ "isl": i }),
        Target::Struct(i, k) => serde_json::json!({ "isl": i, "struct": k }),
        Target::Unit(u) => serde_json::json!({ "unit": u }),
    }
}
pub fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, norm(v))).collect()),
        v => v,
    }
}

impl Builders for TapeCalls<'_> {
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        x: f64,
        y: f64,
        z: f64,
        target: Target,
    ) -> u64 {
        let args = vec![Value::String(ty.into()), num(side as f64), num(x), num(y), num(z), tgt_json(target)];
        let c = self.next(d, "makeAir", args.into_iter().map(norm).collect()).clone();
        let u = unit_of(&c["res"]);
        let id = u.id;
        w.units.push(u);
        id
    }
    fn build_aa(&mut self, w: &mut War, d: &mut dyn Dice, isl: usize, side: u8) -> Option<usize> {
        let c = self.next(d, "buildAA", vec![num(isl as f64), num(side as f64)]).clone();
        if c["res"].is_null() {
            return None;
        }
        let s = &c["res"]["s"];
        w.islands[isl].structs.push(Structure {
            kind: s["kind"].as_str().unwrap().into(),
            side: s["side"].as_u64().unwrap() as u8,
            x: s["x"].as_f64().unwrap(),
            y: s["y"].as_f64().unwrap(),
            z: s["z"].as_f64().unwrap(),
            hp: s["hp"].as_f64().unwrap(),
            max: s["max"].as_f64().unwrap(),
            dead: s["dead"].as_bool().unwrap(),
            r: s["r"].as_f64().unwrap(),
            h: s["h"].as_f64().unwrap(),
            rebuild: s["rebuild"].as_f64().unwrap(),
            building: s["building"].as_f64().unwrap(),
            sam: s["sam"].as_str().map(String::from),
            ..Default::default()
        });
        let k = c["res"]["k"].as_u64().unwrap() as usize;
        assert_eq!(k, w.islands[isl].structs.len() - 1, "the new gun is the last structure");
        Some(k)
    }
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        let args = vec![Value::String(ty.into()), num(side as f64), num(x), num(z), num(yaw)];
        let c = self.next(d, "makeShip", args.into_iter().map(norm).collect()).clone();
        let u = unit_of(&c["res"]);
        let id = u.id;
        w.units.push(u);
        id
    }
}

pub struct TapeNav<'a> {
    pub q: &'a [Value],
    pub k: usize,
    pub log: Vec<String>,
}
impl TapeNav<'_> {
    fn next(&mut self, k: &str, a: &[f64]) -> &Value {
        let e = self.q.get(self.k).unwrap_or_else(|| panic!("an extra nav query {k} {a:?}"));
        self.k += 1;
        if e["k"] != k || f64s(&e["a"]) != a {
            self.log.push(format!("nav {k} {a:?}: JS {} {}", e["k"], e["a"]));
        }
        &e["r"]
    }
}
impl NavQueries for TapeNav<'_> {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        self.next("wet", &[x, z]).as_bool().unwrap()
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        let r = f64s(self.next("nearestWater", &[x, z]));
        (r[0], r[1])
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        self.next("path", &[x0, z0, x1, z1])
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
            .collect()
    }
}
