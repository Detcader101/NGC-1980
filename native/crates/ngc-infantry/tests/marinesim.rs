mod common;
use common::invbridge as support;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    footsim::WalkerWorld,
    inventory::Inventory,
    marinesim::{MarineSim, MarineWorld, STEP, surface_map},
    medical::Medical,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
struct Tape<'a> {
    calls: &'a [Value],
    cursor: usize,
    args: &'a mut Acc,
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| match v["$number"].as_str() {
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => panic!("expected number {v}"),
    })
}
impl Tape<'_> {
    fn call(&mut self, name: &str, args: Value) -> Value {
        let c = &self.calls[self.cursor];
        assert_eq!(c["name"], name, "world{}", self.cursor);
        self.args.json(&args, &c["args"], &format!("world/{}/{name}", self.cursor));
        self.cursor += 1;
        c.clone()
    }
}
impl WalkerWorld for Tape<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, s: f64, t: Option<f64>) -> f64 {
        let mut args = vec![json!(x), json!(z), json!(y), json!(s)];
        if let Some(t) = t {
            args.push(json!(t));
        }
        f(&self.call("floor", json!(args))["result"])
    }
    fn sample(&mut self, x: f64, z: f64, o: &mut Value) {
        *o = self.call("sample", json!([x, z, o]))["after"].clone();
    }
    fn collide(&mut self, o: &mut Value) -> f64 {
        let c = self.call("collide", json!([o, Value::Null]));
        *o = c["after"].clone();
        f(&c["result"])
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        let v = self.call("ladderAt", json!([x, z, y, r]))["result"].clone();
        (!v.is_null()).then_some(v)
    }
    fn carry(&mut self, o: &mut Value) {
        *o = self.call("carry", json!([o]))["after"].clone();
    }
    fn settle(&mut self, o: &mut Value, on: bool) {
        *o = self.call("settle", json!([o, on]))["after"].clone();
    }
    fn stair_at(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.call("stairAt", json!([x, z, y]))["result"] == true
    }
    fn surface_speed(&self, s: &str) -> Option<f64> {
        Some(match s {
            "road" | "deck" | "dirt" => 1.0,
            "grass" => 0.95,
            "rock" => 0.85,
            "sand" => 0.8,
            "mud" => 0.7,
            "water" => 0.5,
            "hole" => 0.0,
            _ => return None,
        })
    }
}
impl MarineWorld for Tape<'_> {}
fn snap(ms: &MarineSim, inv: &Inventory, a: &ItemAllocator, last: &Value, input: &Value) -> Value {
    let mut o = support::snapshot(&ms.rifleman, &ms.bridge, inv, a, last);
    o["ms"] = ms.state.clone();
    o["medical"] = ms.medical.state.clone();
    o["walker"] = ms.walker.state.clone();
    o["walkerScratch"] = json!({"sample":ms.walker.sample,"collision":ms.walker.collision});
    o["scratch"] = json!({"intent":ms.intent,"restProbe":ms.rest_probe});
    o["input"] = input.clone();
    o["sharing"] = json!({"rMods":ms.sharing[0],"sMods":ms.sharing[1]});
    o
}
fn expected(s: &Value) -> Value {
    let mut s = s.clone();
    for k in ["ship", "spec", "calls"] {
        s.as_object_mut().unwrap().remove(k);
    }
    s
}
fn patch(o: &mut Value, p: &Value) {
    for (k, v) in p.as_object().into_iter().flatten() {
        o[k] = v.clone();
    }
}
#[test]
fn full_marinesim_from_each_source_state() {
    let g = Golden::load("infantry/marinesim.reference.json");
    let mut raw = Acc::new("MarineSim raw constructors/restoration", Tol::EXACT);
    let mut out = Acc::new("MarineSim isolated coupled steps", Tol::DEFAULT);
    let mut args = Acc::new("MarineSim ordered host calls", Tol::DEFAULT);
    let mut steps = 0;
    for c in g.cases() {
        if c["input"]["fn"] == "STEP" {
            raw.val(STEP, &c["output"], || "STEP".into());
            continue;
        }
        if c["input"]["fn"] == "SURF_MAP" {
            for (k, v) in c["output"].as_object().unwrap() {
                assert_eq!(surface_map(k), v.as_str().unwrap());
            }
            continue;
        }
        let first = &c["steps"][0]["state"];
        let init = &c["input"];
        let mut inv = Inventory::default();
        let mut a = ItemAllocator::default();
        let ms = MarineSim::new(init, &mut inv, None, &mut a);
        let _ = ms;
        let count = a.next - 1;
        inv = Inventory { allocation: first["inventory"]["uid"].as_u64().unwrap(), ..Default::default() };
        a.next = first["allocation"][1].as_u64().unwrap() - count;
        let mut ms = MarineSim::new(init, &mut inv, None, &mut a);
        let p = &init["place"];
        ms.place(f(&p[0]), f(&p[1]), f(&p[2]), f(&p[3]), p[4].as_str().unwrap_or("stand"));
        raw.json(&snap(&ms, &inv, &a, &Value::Null, &Value::Null), &expected(first), "constructor");
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let label = format!("{}/{i}", c["name"].as_str().unwrap());
            let state = &s["state"];
            let (r, b, newinv, newa) = support::restore(state);
            ms.rifleman = r;
            ms.bridge = b;
            inv = newinv;
            a = newa;
            ms.state = state["ms"].clone();
            ms.medical = Medical::new(&json!({"massKg":state["medical"]["massKg"]}), 0);
            ms.medical.load_snapshot(state["medical"].clone(), state["rng"].as_u64().unwrap() as u32);
            ms.walker.state = state["walker"].clone();
            ms.walker.sample = state["walkerScratch"]["sample"].clone();
            ms.walker.collision = state["walkerScratch"]["collision"].clone();
            ms.intent = state["scratch"]["intent"].clone();
            ms.rest_probe = state["scratch"]["restProbe"].clone();
            ms.sharing = [state["sharing"]["rMods"] == true, state["sharing"]["sMods"] == true];
            let mut last = state["last"].clone();
            let mut input = state["input"].clone();
            raw.json(&snap(&ms, &inv, &a, &last, &input), &expected(state), &label);
            let cmd = &s["input"];
            let mut world = Tape { calls: s["next"]["calls"].as_array().unwrap(), cursor: 0, args: &mut args };
            last = match cmd["op"].as_str() {
                Some("place") | Some("walkerPlace") => {
                    let p = &cmd["at"];
                    if cmd["op"] == "place" {
                        ms.place(f(&p[0]), f(&p[1]), f(&p[2]), f(&p[3]), p[4].as_str().unwrap_or("stand"));
                    } else {
                        ms.place_walker(f(&p[0]), f(&p[1]), f(&p[2]), f(&p[3]));
                    }
                    Value::Null
                }
                Some("hit") => {
                    input = cmd["hit"].clone();
                    ms.hit(&mut input, &mut inv)
                }
                Some("patch") => {
                    patch(&mut ms.state, &cmd["ms"]);
                    patch(&mut ms.medical.state, &cmd["medical"]);
                    patch(&mut ms.walker.state, &cmd["walker"]);
                    Value::Null
                }
                Some("resupply") => ms.resupply(&mut inv, &mut a),
                Some("reset") => {
                    ms.reset(&mut inv, &mut a);
                    Value::Null
                }
                Some("afterWar") => ms.after_war(&mut world).unwrap_or(Value::Null),
                _ => {
                    input = cmd.get("input").cloned().unwrap_or(json!({}));
                    ms.step(f(&cmd["dt"]), &mut input, &mut world, &mut inv, &mut a)
                }
            };
            assert_eq!(world.cursor, world.calls.len());
            out.json(&snap(&ms, &inv, &a, &last, &input), &expected(&s["next"]), &label);
            steps += 1;
        }
    }
    println!("{steps} independently restored full MarineSim steps");
    assert!(raw.report() & out.report() & args.report());
}
