use ngc_core::three::Vector3;
use ngc_golden::Acc;
use ngc_infantry::{
    foot::{Camera, DefaultFootSlots, FootCraft, FootServices, FootWorld},
    footsim::WalkerWorld,
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| match v["$number"].as_str() {
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => panic!("not a number {v}"),
    })
}
pub fn vec(v: &Value) -> Vector3 {
    Vector3::new(num(&v["x"]), num(&v["y"]), num(&v["z"]))
}
pub fn xyz(v: Vector3) -> Value {
    json!({"x":v.x,"y":v.y,"z":v.z})
}
pub struct Tape<'a> {
    pub calls: &'a [Value],
    pub cursor: usize,
    pub args: &'a mut Acc,
    pub spec: Value,
    pub ship: Value,
}
impl Tape<'_> {
    pub fn call(&mut self, name: &str, args: Value) -> Value {
        let c = &self.calls[self.cursor];
        assert_eq!(c["name"], name, "host{}", self.cursor);
        self.args.json(&args, &c["args"], &format!("host/{}/{name}", self.cursor));
        self.cursor += 1;
        c.clone()
    }
}
pub struct World<'a>(pub Rc<RefCell<Tape<'a>>>);
pub struct Services<'a>(pub Rc<RefCell<Tape<'a>>>);
impl ngc_infantry::marinesim::MarineWorld for World<'_> {}
impl WalkerWorld for World<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, s: f64, t: Option<f64>) -> f64 {
        let mut a = vec![json!(x), json!(z), json!(y), json!(s)];
        if let Some(t) = t {
            a.push(json!(t));
        }
        num(&self.0.borrow_mut().call("floor", json!(a))["result"])
    }
    fn sample(&mut self, x: f64, z: f64, o: &mut Value) {
        *o = self.0.borrow_mut().call("sample", json!([x, z, o]))["after"].clone();
    }
    fn collide(&mut self, o: &mut Value) -> f64 {
        let c = self.0.borrow_mut().call("collide", json!([o, Value::Null]));
        *o = c["after"].clone();
        num(&c["result"])
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        let v = self.0.borrow_mut().call("ladderAt", json!([x, z, y, r]))["result"].clone();
        (!v.is_null()).then_some(v)
    }
    fn carry(&mut self, o: &mut Value) {
        *o = self.0.borrow_mut().call("carry", json!([o]))["after"].clone();
    }
    fn settle(&mut self, o: &mut Value, on: bool) {
        *o = self.0.borrow_mut().call("settle", json!([o, on]))["after"].clone();
    }
    fn stair_at(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.0.borrow_mut().call("stairAt", json!([x, z, y]))["result"] == true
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
impl FootWorld for World<'_> {
    fn clear_view(&mut self, e: Vector3, p: &mut Vector3) {
        *p = vec(&self.0.borrow_mut().call("clearView", json!([e.x, e.y, e.z, xyz(*p), Value::Null]))["after"]);
    }
    fn nearest_door(&mut self, x: f64, y: f64, z: f64, r: f64) -> Option<Value> {
        let c = self.0.borrow_mut().call("nearestDoor", json!([x, y, z, r]));
        (!c["result"].is_null())
            .then(|| json!({"label":c["result"]["def"]["label"],"seatName":self.0.borrow().spec["door"]["seatName"]}))
    }
    fn platform_info(&self, v: &Value) -> Value {
        assert_eq!(v, &json!({"$ship":1}));
        self.0.borrow().ship.clone()
    }
}
impl FootServices for Services<'_> {
    fn key_down(&mut self, codes: &[&str]) -> bool {
        self.0.borrow_mut().call("keyDown", json!(codes))["result"].as_bool().unwrap()
    }
    fn effect(&mut self, n: &str, a: Value) -> Value {
        self.0.borrow_mut().call(n, a)["result"].clone()
    }
    fn say(&mut self, text: &str, seconds: f64) {
        self.0.borrow_mut().call("say", json!([text, seconds]));
    }
    fn on_death(&mut self, why: &str) {
        self.0.borrow_mut().call("onDeath", json!([why]));
    }
    fn invulnerable(&self) -> bool {
        self.0.borrow().spec["invulnerable"] == true
    }
}
pub fn snapshot(f: &FootCraft, s: &DefaultFootSlots, c: &Camera, last: &Value) -> Value {
    json!({"craft":f.state,"walker":s.walker.state,"walkerScratch":{"sample":s.walker.sample,"collision":s.walker.collision},"scratch":{"intent":f.intent,"jumpWas":f.jump_was,"fireWas":f.fire_was,"bob":f.bob},"weapon":s.weapon.state,"medical":s.medical.hp,"camera":{"position":xyz(c.position),"quaternion":[c.quaternion.x,c.quaternion.y,c.quaternion.z,c.quaternion.w]},"last":last})
}
pub fn expected(s: &Value) -> Value {
    let mut s = s.clone();
    for k in ["ship", "spec", "keys", "calls"] {
        s.as_object_mut().unwrap().remove(k);
    }
    s
}
pub fn patch(o: &mut Value, p: &Value) {
    for (k, v) in p.as_object().into_iter().flatten() {
        o[k] = v.clone();
    }
}

pub fn walker_with_parameters(w: &ngc_infantry::footsim::Walker) -> Value {
    let mut state = w.state.clone();
    state["P"] = w.parameters.clone();
    state
}
