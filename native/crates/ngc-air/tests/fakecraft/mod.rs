//! Scripted fake crafts and basedeploybench's layout (tests/craft_golden.rs, tests/basedeploybench.rs): each fake
//! answers from its spec (the JSON the golden carries) and logs every call the host makes on it.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use ngc_air::base::ops::{BaseCraft, Mode, Sortie};
use ngc_air::base::{BaseLayout, End, Spot, Which};
use ngc_air::craft::*;
use ngc_golden::{Value, f64_of};
use serde_json::json;

pub type Log = Rc<RefCell<Vec<Value>>>;

pub fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}
pub fn p3(v: &Value) -> [f64; 3] {
    let a = ngc_golden::f64s(v);
    [a[0], a[1], a[2]]
}
pub fn frame_of(v: &Value) -> Option<Frame> {
    if v.is_object() {
        Some(Frame { x: f64_of(&v["x"]), y: f64_of(&v["y"]), z: f64_of(&v["z"]), yaw: f64_of(&v["yaw"]) })
    } else {
        None
    }
}
pub fn bounds_of(v: &Value) -> Bounds {
    let n = |k: &str| f64_of(&v[k]);
    Bounds { x: n("x"), z: n("z"), yaw: n("yaw"), hl: n("hl"), hw: n("hw"), y0: n("y0"), y1: n("y1") }
}
pub fn bounds_json(b: &Bounds) -> Value {
    json!({ "x": b.x, "z": b.z, "yaw": b.yaw, "hl": b.hl, "hw": b.hw, "y0": b.y0, "y1": b.y1 })
}
pub fn spot_json(s: &Spot) -> Value {
    json!({ "x": s.x, "y": s.y, "z": s.z, "yaw": s.yaw })
}

/// A fake's mutable state (the script's 'set' ops reach it through the map).
pub struct St {
    pub out: bool,
    pub frame: Option<Frame>,
    pub fault: String,
}
pub struct Fake {
    pub id: &'static str,
    label: &'static str,
    kind: Kind,
    seats: Vec<Seat>,
    pub spec: Value,
    pub st: Rc<RefCell<St>>,
    pub log: Log,
}
impl Fake {
    pub fn new(spec: &Value, log: &Log) -> (Fake, Rc<RefCell<St>>) {
        let st = Rc::new(RefCell::new(St {
            out: spec["present"].as_bool().unwrap_or(false),
            frame: frame_of(&spec["frame"]),
            fault: spec["fault"].as_str().unwrap_or("").to_string(),
        }));
        let seats = match spec["seats"].as_array() {
            Some(a) => a
                .iter()
                .map(|s| Seat {
                    id: leak(s["id"].as_str().unwrap_or("")),
                    label: leak(s["label"].as_str().unwrap_or("")),
                    role: leak(s["role"].as_str().unwrap_or("")),
                    door: s.get("door").map(p3),
                    doors: s.get("doors").map(|d| d.as_array().unwrap().iter().map(p3).collect()),
                    exit: s.get("exit").map(p3),
                    eye: None,
                    reach: s.get("reach").map(f64_of),
                    locked: s["locked"].as_bool().unwrap_or(false),
                })
                .collect(),
            None => default_seats(),
        };
        let f = Fake {
            id: leak(spec["id"].as_str().unwrap()),
            label: leak(spec["label"].as_str().unwrap_or("")),
            kind: leak(spec["kind"].as_str().unwrap_or("air")),
            seats,
            spec: spec.clone(),
            st: st.clone(),
            log: log.clone(),
        };
        (f, st)
    }
    fn push(&self, v: Value) {
        self.log.borrow_mut().push(v);
    }
    fn fault(&self) -> String {
        self.st.borrow().fault.clone()
    }
}
impl Craft<()> for Fake {
    fn id(&self) -> &str {
        self.id
    }
    fn label(&self) -> &str {
        self.label
    }
    fn kind(&self) -> Kind {
        self.kind
    }
    fn seats(&self) -> Vec<Seat> {
        self.seats.clone()
    }
    fn present(&self, _: &()) -> bool {
        self.st.borrow().out
    }
    fn frame(&self, _: &()) -> Option<Frame> {
        self.spec.get("frame")?; // no frame method
        self.push(json!([self.id, "frame"]));
        self.st.borrow().frame
    }
    fn enter(&mut self, _: &mut (), _: HostInfo, seat: usize, from: From) -> Js<bool> {
        if self.spec["enter"].is_null() {
            return Ok(true);
        }
        self.push(json!([self.id, "enter", seat, from.as_str()]));
        let f = self.fault();
        if f == "enter-throw" {
            return Err("entry HUD failed".into());
        }
        Ok(f != "control-false" && f != "park-throw" && f != "enter-false")
    }
    fn exit(&mut self, _: &mut (), _: HostInfo, next: Option<&str>) -> Js<()> {
        self.push(json!([self.id, "exit", next]));
        if self.fault() == "exit-throw" {
            return Err("exit HUD failed".into());
        }
        Ok(())
    }
    fn has_set_seat(&self) -> bool {
        self.spec["setSeat"].is_object()
    }
    fn set_seat(&mut self, _: &mut (), i: usize) -> Option<bool> {
        if !self.has_set_seat() {
            return None;
        }
        self.push(json!([self.id, "setSeat", i]));
        match &self.spec["setSeat"][i.to_string()] {
            Value::Bool(b) => Some(*b),
            _ => Some(true), // 'void' (undefined !== false) or no answer
        }
    }
    fn update(&mut self, _: &mut (), _: HostInfo, dt: f64, _: &mut Avatar) {
        self.push(json!([self.id, "update", dt, "input"]));
    }
    fn idle(&mut self, _: &mut (), _: HostInfo, dt: f64) {
        if self.spec["idle"].as_bool() == Some(true) {
            self.push(json!([self.id, "idle", dt]));
        }
    }
    fn has_after_war(&self) -> bool {
        self.spec["afterWar"].as_bool() == Some(true)
    }
    fn after_war(&mut self, _: &mut (), _: HostInfo) {
        self.push(json!([self.id, "afterWar"]));
    }
    fn first_person(&self, _: &()) -> bool {
        self.spec["firstPerson"].as_bool().unwrap_or(false)
    }
    fn avatar(&self, _: &(), z: &mut Avatar) {
        self.push(json!([self.id, "avatar"]));
        z.pos.x += 1.0; // (the fake marks the avatar: the JS pushes its id)
    }
    fn bounds(&self, _: &()) -> Option<Vec<Bounds>> {
        let b = self.spec.get("bounds")?;
        self.push(json!([self.id, "bounds"]));
        match b {
            Value::Array(a) => Some(a.iter().map(bounds_of).collect()),
            Value::Object(_) => Some(vec![bounds_of(b)]),
            _ => None,
        }
    }
    fn pl(&self, _: &()) -> Pl {
        let p = &self.spec["pl"];
        if !p.is_object() {
            return Pl::default();
        }
        let b = |k: &str| p.get(k).and_then(Value::as_bool);
        let n = |k: &str| p.get(k).map(f64_of);
        Pl {
            alive: b("alive"),
            landed: b("landed"),
            in_cave: b("inCave"),
            hit_r: n("hitR"),
            sight: n("sight"),
            sources: p.get("sources").map(|s| {
                s.as_array().map(|a| {
                    a.iter().map(|s| Source { x: f64_of(&s["x"]), z: f64_of(&s["z"]), r: f64_of(&s["r"]) }).collect()
                })
            }),
            detect: n("detect"),
            cap_time: n("capTime"),
        }
    }
    fn base(&mut self) -> Option<&mut dyn BaseCraft<()>> {
        if self.spec["base"].is_object() { Some(self) } else { None }
    }
    fn base_ref(&self) -> Option<&dyn BaseCraft<()>> {
        if self.spec["base"].is_object() { Some(self) } else { None }
    }
}
impl BaseCraft<()> for Fake {
    fn base_slot(&self) -> &str {
        self.spec["base"]["slot"].as_str().unwrap()
    }
    fn start_spot(&self) -> Option<Which> {
        self.spec["base"]["startSpot"].as_str().map(Which::parse)
    }
    fn spawn_at(&mut self, _: &mut (), sp: Spot, mode: Mode) -> Js<bool> {
        self.push(json!([self.id, "spawnAt", spot_json(&sp), mode.as_str()]));
        let f = self.fault();
        if f == "spawn-before" {
            return Err("preparation failed".into());
        }
        self.st.borrow_mut().out = true;
        if f == "spawn-after" {
            return Err("spawn HUD failed".into());
        }
        Ok(true)
    }
    fn has_park_at(&self) -> bool {
        self.spec["base"]["parkAt"].as_bool() != Some(false)
    }
    fn park_at(&mut self, _: &mut (), sp: Option<Spot>) -> Js<()> {
        self.push(json!([self.id, "parkAt", sp.as_ref().map(spot_json)]));
        if self.fault() == "park-throw" {
            return Err("tow unavailable".into());
        }
        self.st.borrow_mut().out = false;
        Ok(())
    }
    fn has_line_up(&self) -> bool {
        self.spec["base"]["lineUp"].as_bool() == Some(true)
    }
    fn line_up(&mut self, _: &mut ()) {
        self.push(json!([self.id, "lineUp"]));
    }
    fn default_mode(&self, _: &()) -> Option<Mode> {
        self.spec["base"]["defaultMode"].as_str().map(Mode::parse)
    }
    fn sortie(&self) -> Option<Sortie> {
        let s = &self.spec["base"]["sortie"];
        if s.is_object() {
            Some(Sortie { on_base: s["onBase"].as_bool().unwrap_or(false), ..Sortie::default() })
        } else {
            None
        }
    }
    fn crew(&self) -> bool {
        self.spec["base"]["crew"].as_bool() == Some(true)
    }
    fn flying(&self, _: &()) -> Option<bool> {
        self.spec["base"]["flying"].as_bool()
    }
}

/// basedeploybench's layout: a name, a centre and `spot` answering from the fault.
pub struct Layout {
    pub fault: RefCell<String>,
    pub log: Log,
}
impl BaseLayout for Layout {
    fn name(&self) -> &str {
        "WESTGATE"
    }
    fn x(&self) -> f64 {
        10.0
    }
    fn z(&self) -> f64 {
        -20.0
    }
    fn e(&self) -> f64 {
        unimplemented!()
    }
    fn axis(&self) -> (f64, f64) {
        unimplemented!()
    }
    fn to_w(&self, _: f64, _: f64) -> (f64, f64) {
        unimplemented!()
    }
    fn to_l(&self, _: f64, _: f64) -> (f64, f64) {
        unimplemented!()
    }
    fn yaw_of(&self, _: f64, _: f64) -> f64 {
        unimplemented!()
    }
    fn ends(&self) -> [End; 2] {
        unimplemented!()
    }
    fn spot(&self, slot: &str, which: Which) -> Option<Spot> {
        let w = if which == Which::Park { "park" } else { "ramp" };
        self.log.borrow_mut().push(json!(["spot", slot, w]));
        let f = self.fault.borrow();
        if *f == "missing-slot" || (*f == "missing-park" && which == Which::Park) {
            return None;
        }
        Some(Spot {
            x: if slot == "sr71" { 40.0 } else { 30.0 },
            y: 0.0,
            z: if which == Which::Park { 5.0 } else { -5.0 },
            yaw: 0.5,
        })
    }
    fn on_pavement(&self, _: f64, _: f64, _: f64) -> Option<&'static str> {
        unimplemented!()
    }
    fn on_runway(&self, _: f64, _: f64, _: f64) -> bool {
        unimplemented!()
    }
    fn hit_building(&self, _: f64, _: f64, _: f64) -> Option<&'static str> {
        unimplemented!()
    }
    fn paved(&self) -> Vec<[f64; 4]> {
        unimplemented!()
    }
}
