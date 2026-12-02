//! The real player behind Sol's foot craft (CDX-20261114-031): `ngc_infantry::foot::FootMarine` answered by the real
//! Marine (`MarineSim`), marine.js's own input collector (`MarineInput`) and camera (`MarineCamera`). Engine-free.
//!
//! What the program does not have yet, and so answers with nothing (each a source hook, not a substitute):
//! - the screens, care, loot and grenade controls (`MarineInputHost::control`: Tab / I / H, F, K, Shift+F, G): null,
//!   and a line on the HUD saying the key is not there yet;
//! - war hits (`hurt`): marine.js `Mr.hurt` (warfoot.rs `hurt_marine`: with `--war`, war.rs hands the war's hits);
//! - effects asked through `FootServices::effect`: counted; the sounds among them (the swim stroke, audio.js's
//!   `sfx.*`) are kept with their arguments for the sound (footsound.rs, `ngc_audio::onfoot::bind_effect`);
//! - the presentation calls `render` / `overlay`: foot.rs draws the viewmodel and the body itself (CDX-024).

use ngc_core::three::Vector3;
use ngc_infantry::foot::{Camera, FootMarine, FootServices, FootWorld, MarineCamera, MarineInput, MarineInputHost};
use ngc_infantry::footsim::Walker;
use ngc_infantry::inventory::Inventory;
use ngc_infantry::marinesim::MarineSim;
use ngc_infantry::viewmodel::PlacementState;
use ngc_infantry::weapons::ItemAllocator;
use serde_json::{Value, json};

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

/// The program's answers to the craft's and the input's outward calls, collected for the frame.
#[derive(Default)]
pub struct Services {
    /// the keys held now (KeyboardEvent.code names)
    pub down: Vec<String>,
    /// lines to show (text, seconds)
    pub said: Vec<(String, f64)>,
    /// effects asked for and the controls the program does not have (counted for the report)
    pub effects: Vec<String>,
    pub controls: Vec<String>,
    /// the sounds asked this frame (`infantry.swim`, `sfx.*`) with their arguments, in order (foot.rs takes them)
    pub sounds: Vec<(String, Value)>,
}

impl FootServices for Services {
    fn key_down(&mut self, codes: &[&str]) -> bool {
        codes.iter().any(|c| self.down.iter().any(|d| d == c))
    }
    fn effect(&mut self, name: &str, args: Value) -> Value {
        if name.starts_with("sfx.") || name.starts_with("infantry.") {
            self.sounds.push((name.into(), args));
        }
        self.effects.push(name.into());
        // (audio.js `hit()` returns true on every path, CDX-035: the craft's `?? sfx.boom(.15)` fallback is not taken)
        if name == "sfx.hit" { Value::Bool(true) } else { Value::Null }
    }
    fn say(&mut self, text: &str, seconds: f64) {
        self.said.push((text.into(), seconds));
    }
    fn on_death(&mut self, why: &str) {
        self.said.push((format!("YOU DIED  -  {why}"), 4.0));
    }
}

impl MarineInputHost for Services {
    fn control(&mut self, name: &str, _args: Value, _state: &mut Value, _controller: &mut Value) -> Value {
        // (event.preventDefault has nothing to prevent here)
        if name != "event.preventDefault" {
            self.controls.push(name.into());
            self.said.push((format!("NOT IN THE PROGRAM YET: {name}"), 1.6));
        }
        Value::Null
    }
}

/// The real Marine and his controller (marine.js `Mr`), as the foot craft's `FootMarine`.
pub struct Player {
    pub ms: MarineSim,
    pub inv: Inventory,
    pub alloc: ItemAllocator,
    pub input: MarineInput,
    pub head: MarineCamera,
    pub svc: Services,
    /// the program clock (ms; one origin, as `performance.now`)
    pub clock_ms: f64,
    /// marine.js `Mr.needsFresh`
    pub needs_fresh: bool,
    /// the presentation's work the controller asks for (foot.rs carries it out): reset the viewmodel's motion,
    /// refresh its LAW reticle lines
    pub reset_vm: bool,
    pub law_lines: bool,
    /// on foot (between `spawned` and `exit`)
    pub out: bool,
    /// the events of the last step (each wrapped once by foot.rs)
    pub events: Value,
    /// seconds since his last shot (marine.js `Mr.firedT`)
    pub fired_t: f64,
}

impl Player {
    /// `loadout`: the kit he is issued (ngc-infantry `Inventory::loadout`: "rifleman" the M16A1 and a LAW,
    /// "grenadier" the M16A1 with the M203, "mg" the M60 and a pistol).
    pub fn new(loadout: &str) -> Player {
        let mut inv = Inventory::default();
        let mut alloc = ItemAllocator::default();
        let ms = MarineSim::new(&json!({"seed":1980,"id":"player","loadout":loadout}), &mut inv, None, &mut alloc);
        Player {
            ms,
            inv,
            alloc,
            input: MarineInput::default(),
            head: MarineCamera::default(),
            svc: Services::default(),
            clock_ms: 0.0,
            needs_fresh: false,
            reset_vm: false,
            law_lines: true,
            out: false,
            events: json!([]),
            fired_t: 9.0,
        }
    }
    pub fn dead(&self) -> bool {
        self.ms.state["dead"] == true
    }
    fn view(&self) -> &str {
        self.input.controller["view"].as_str().unwrap_or("first")
    }
}

impl FootMarine for Player {
    fn walker(&self) -> &Walker {
        &self.ms.walker
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.ms.walker
    }
    fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64) {
        self.ms.place_walker(x, y, z, yaw);
    }
    /// marine.js `Mr.spawned(fresh)`.
    fn spawned(&mut self, fresh: bool) {
        if fresh || self.needs_fresh {
            self.ms.reset(&mut self.inv, &mut self.alloc);
            self.needs_fresh = false;
            self.law_lines = true;
        }
        self.reset_vm = true;
        let w = &self.ms.walker.state;
        let (x, y, z, yaw) = (n(w, "x"), n(w, "y"), n(w, "z"), n(w, "yaw"));
        self.ms.rifleman.soldier.place(x, y, z, yaw, "stand");
        self.input.controller["view"] = json!("first");
        self.input.clear_held();
        self.out = true;
    }
    /// marine.js `Mr.exit`.
    fn exit(&mut self) {
        self.reset_vm = true;
        self.input.clear_held();
        self.out = false;
    }
    fn key(&mut self, code: &str, event: &Value) -> bool {
        let dead = self.dead();
        let v = ngc_infantry::foot::MarineInputView::from_rifleman(&self.ms.rifleman, dead);
        self.input.key(code, event, self.clock_ms, v, &mut self.svc)
    }
    fn look_by(&mut self, dx: f64, dy: f64) {
        let ads = n(&self.ms.rifleman.soldier.state, "ads");
        self.input.look_by(dx, dy, ads);
    }
    /// CDX-031's core order: prepare the frame's input (the gates before the simulation), one `MarineSim::step`.
    fn update(&mut self, dt: f64, input: &mut Value, world: &mut dyn FootWorld, _services: &mut dyn FootServices) {
        let dead = self.dead();
        let Player { ms, inv, alloc, input: mi, svc, .. } = self;
        let v = ngc_infantry::foot::MarineInputView::from_rifleman(&ms.rifleman, dead);
        let mut controls = mi.prepare_frame(dt, input, v, &ms.walker, &mut ms.medical, false, svc);
        // (the source's grenade drill would compose its input here: not in the program yet)
        self.events = ms.step(dt, &mut controls, world, inv, alloc);
        self.fired_t += dt;
        if self.events.as_array().is_some_and(|a| a.iter().any(|e| e["e"] == "shot")) {
            self.fired_t = 0.0;
        }
    }
    fn after_war(&mut self, world: &mut dyn FootWorld) -> Option<Value> {
        self.ms.after_war(world)
    }
    fn is_dead(&self) -> bool {
        self.dead()
    }
    fn cause(&self) -> String {
        self.ms.state["cause"].as_str().unwrap_or("").to_string()
    }
    fn mark_dead(&mut self, why: &str) {
        if !self.dead() {
            self.ms.state["dead"] = json!(true);
            self.ms.state["cause"] = json!(why);
        }
    }
    /// marine.js's death: a fresh Marine next life, the view from outside.
    fn on_death(&mut self) {
        self.needs_fresh = true;
        self.input.controller["view"] = json!("third");
    }
    // ---- war3: marine.js `Mr.hurt` (war.js `hurtPlayer` -> foot.js `F.hurt` -> here; war.rs hands the war's hits)
    fn hurt(&mut self, amount: f64, why: &str, at: Option<Vector3>, dir: Option<Vector3>, kind: &Value) {
        crate::warfoot::hurt_marine(self, amount, why, at, dir, kind.as_str());
    }
    // ---- end war3
    /// marine.js `Mr.detect` (CDX-031): stance (the transitioning one), sprinting, a shot in the last 3 s.
    fn detect(&self) -> f64 {
        let s = &self.ms.rifleman.soldier.state;
        let st = if n(s, "stanceT") < 1.0 { &s["stanceTo"] } else { &s["stance"] };
        let base = match st.as_str() {
            Some("crouch") => 0.32,
            Some("prone") => 0.18,
            _ => 0.45,
        };
        base + if self.ms.walker.state["sprinting"] == true { 0.12 } else { 0.0 }
            + if self.fired_t < 3.0 { 0.25 } else { 0.0 }
    }
    fn first_person(&self) -> bool {
        self.view() == "first" && !self.dead()
    }
    fn fov(&self, base: f64) -> f64 {
        if self.first_person() { PlacementState::fov(base, n(&self.ms.rifleman.soldier.state, "ads")) } else { base }
    }
    fn camera(&mut self, cam: &mut Camera, dt: f64, world: &mut dyn FootWorld) {
        let dead = self.dead();
        let view = self.view().to_string();
        self.head.step(cam, dt, &self.ms.rifleman.soldier, &self.ms.walker, &view, dead, world);
    }
    fn render(&mut self, _dt: f64, _time: f64, _fp: bool, _visible: bool) {}
    fn hud(&mut self) -> Value {
        json!({})
    }
    fn ui_open(&self) -> bool {
        false
    }
}
