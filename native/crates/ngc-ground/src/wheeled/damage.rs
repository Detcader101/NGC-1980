//! game/js/units/wheeled/vehicledamage.js: component damage for the wheeled vehicles (tyres, engine, oil, radiator,
//! fuel tank and fire, battery, gearbox, steering gear, brake lines, crew; wrecks). The sim reads the effects
//! (`S.mods`, the flat tyres, the coolant / oil levels); the events go into the sim's list.
//!
//! The dice are the `rng` the JS was given (default `Math.random`): an [`Rnd`] shared with the sim or its own.

use super::spec::Spec;
use super::vehiclefm::{Env, EvVal, Event, Rnd, VehicleSim, clamp};
use ngc_core::jsmath;
use std::rc::Rc;

/// A projectile kind (`KIND`): penetration and damage, game-tuned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub dmg: f64,
    pub pen: f64,
    pub tyre: f64,
    pub blow: f64,
    pub fire: f64,
    pub crew: f64,
}
pub const RIFLE: Kind = Kind { dmg: 0.10, pen: 2.0, tyre: 0.45, blow: 0.03, fire: 0.06, crew: 0.45 };
pub const HMG: Kind = Kind { dmg: 0.28, pen: 4.0, tyre: 0.9, blow: 0.35, fire: 0.18, crew: 1.0 };
pub const CANNON: Kind = Kind { dmg: 0.65, pen: 6.0, tyre: 1.0, blow: 0.9, fire: 0.45, crew: 1.0 };
pub const FRAG: Kind = Kind { dmg: 0.06, pen: 1.0, tyre: 0.3, blow: 0.02, fire: 0.03, crew: 0.35 };

/// `KIND[kind] || KIND.rifle`.
pub fn kind_of(name: &str) -> Kind {
    match name {
        "hmg" => HMG,
        "cannon" => CANNON,
        "frag" => FRAG,
        _ => RIFLE,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TyreDmg {
    pub pressure: f64,
    pub leak: f64,
    pub blown: bool,
    pub flat_ev: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeatDmg {
    pub id: String,
    pub occupied: bool,
    pub hp: f64,
    pub dead: bool,
}

/// `D.state`.
#[derive(Clone, Debug, PartialEq)]
pub struct DmgState {
    pub engine: f64,
    pub oil: f64,
    pub coolant: f64,
    pub fuel_tank: f64,
    pub battery: f64,
    pub radiator: f64,
    pub gearbox: f64,
    pub steering: f64,
    pub brakes: f64,
    pub brake_leak: f64,
    pub pull: f64,
    pub oil_leak: f64,
    pub cool_leak: f64,
    pub fuel_leak: f64,
    pub fire: f64,
    pub fire_t: f64,
    pub wrecked: bool,
    pub cause: Option<String>,
    pub tyres: Vec<TyreDmg>,
    pub seats: Vec<SeatDmg>,
    pub overheat_t: f64,
}

/// `createDamage(spec, sim, rng)`.
pub struct Damage {
    pub state: DmgState,
    pub spec: Rc<Spec>,
    /// the component boxes in `Object.entries(comps)` order (the spec's, then steering and brakes when added)
    pub comps: Vec<(&'static str, Option<[f64; 6]>)>,
    pub rng: Rnd,
}

impl Damage {
    pub fn new(spec: Rc<Spec>, rng: Rnd) -> Damage {
        let mut comps = spec.components.clone();
        let e = spec.components.iter().find(|(n, _)| *n == "engine").and_then(|(_, b)| *b);
        if let Some(e) = e {
            if !comps.iter().any(|(n, b)| *n == "steering" && b.is_some()) {
                set_comp(&mut comps, "steering", [e[0] - 0.12, e[1] - 0.05, e[2], e[0] + 0.2, e[1] + 0.25, e[2] + 0.3]);
            }
            if !comps.iter().any(|(n, b)| *n == "brakes" && b.is_some()) {
                set_comp(&mut comps, "brakes", [e[0] - 0.05, e[1], e[5] - 0.05, e[0] + 0.25, e[1] + 0.3, e[5] + 0.25]);
            }
        }
        let nw = spec.wheels.len();
        let state = DmgState {
            engine: 1.0,
            oil: 1.0,
            coolant: 1.0,
            fuel_tank: 1.0,
            battery: 1.0,
            radiator: 1.0,
            gearbox: 1.0,
            steering: 1.0,
            brakes: 1.0,
            brake_leak: 0.0,
            pull: 0.0,
            oil_leak: 0.0,
            cool_leak: 0.0,
            fuel_leak: 0.0,
            fire: 0.0,
            fire_t: 0.0,
            wrecked: false,
            cause: None,
            tyres: (0..nw).map(|_| TyreDmg { pressure: 1.0, leak: 0.0, blown: false, flat_ev: false }).collect(),
            seats: spec
                .seats
                .iter()
                .map(|s| SeatDmg { id: s.id.clone(), occupied: s.role == "driver", hp: 1.0, dead: false })
                .collect(),
            overheat_t: 0.0,
        };
        Damage { state, spec, comps, rng }
    }

    fn rng(&self) -> f64 {
        (self.rng.borrow_mut())()
    }
    pub fn oil(&self) -> f64 {
        self.state.oil
    }
    pub fn coolant(&self) -> f64 {
        self.state.coolant
    }
    pub fn gen_dead(&self) -> bool {
        self.state.battery < 0.3
    }

    pub fn set_occupant(&mut self, id: &str, on: bool) {
        if let Some(s) = self.state.seats.iter_mut().find(|s| s.id == id) {
            s.occupied = on;
            if on {
                s.hp = jsmath::max(s.hp, 0.01);
            }
        }
    }
    pub fn occupants(&self) -> Vec<&SeatDmg> {
        self.state.seats.iter().filter(|s| s.occupied && !s.dead).collect()
    }

    pub fn puncture(&mut self, sim: &mut VehicleSim, i: usize, rate: f64) {
        let Some(t) = self.state.tyres.get_mut(i) else { return };
        if t.blown {
            return;
        }
        if rate >= 1.0 {
            t.blown = true;
            t.pressure = 0.0;
            sim.ev("blowout", Some(vec![("wheel", EvVal::Num(i as f64))]), 0.0);
        } else {
            t.leak = jsmath::max(t.leak, rate);
            sim.ev("puncture", Some(vec![("wheel", EvVal::Num(i as f64))]), 0.0);
        }
    }

    /// The hand extinguisher: works on a young fire.
    pub fn extinguish(&mut self, sim: &mut VehicleSim) -> bool {
        if self.state.fire <= 0.0 {
            return false;
        }
        let p = clamp(1.1 - self.state.fire * 1.2, 0.05, 0.95);
        if self.rng() < p {
            self.state.fire = 0.0;
            self.state.fire_t = 0.0;
            sim.ev("fireOut", None, 0.0);
            return true;
        }
        self.state.fire = jsmath::max(0.05, self.state.fire - 0.2);
        false
    }

    pub fn repair(&mut self, sim: &mut VehicleSim, what: &str) {
        let st = &mut self.state;
        if what == "all" || what == "tyres" {
            for t in st.tyres.iter_mut() {
                *t = TyreDmg { pressure: 1.0, leak: 0.0, blown: false, flat_ev: false };
            }
        }
        if what == "all" {
            st.steering = 1.0;
            st.brakes = 1.0;
            st.brake_leak = 0.0;
            st.pull = 0.0;
            st.engine = 1.0;
            st.oil = 1.0;
            st.coolant = 1.0;
            st.fuel_tank = 1.0;
            st.battery = 1.0;
            st.radiator = 1.0;
            st.gearbox = 1.0;
            st.oil_leak = 0.0;
            st.cool_leak = 0.0;
            st.fuel_leak = 0.0;
            st.fire = 0.0;
            st.fire_t = 0.0;
            st.wrecked = false;
            st.cause = None;
            sim.eng.seized = false;
            sim.eng.hydrolock = false;
        }
    }

    /// A round through the vehicle: the ray walks the component boxes, wheels and seats in order of distance.
    pub fn hit(&mut self, sim: &mut VehicleSim, p: &[f64; 3], dir: &[f64; 3], kind: &str) -> Vec<String> {
        if self.state.wrecked {
            return vec![];
        }
        let k = kind_of(kind);
        let mut hits = Vec::new();
        let l = or1(jsmath::hypot3(dir[0], dir[1], dir[2]));
        let d = [dir[0] / l, dir[1] / l, dir[2] / l];
        enum C {
            Comp(&'static str),
            Wheel(usize),
            Seat(usize),
        }
        let mut cand: Vec<(f64, C)> = Vec::new();
        for (name, b) in &self.comps {
            let Some(b) = b else { continue };
            if let Some(t) = ray_box(p, &d, b) {
                cand.push((t, C::Comp(name)));
            }
        }
        for (i, w) in self.spec.wheels.iter().enumerate() {
            let r = sim.wheels[i].r;
            let c = [w.x, r, w.z];
            if let Some(t) = ray_sphere(p, &d, &c, r * 0.95) {
                cand.push((t, C::Wheel(i)));
            }
        }
        for (i, s) in self.spec.seats.iter().enumerate() {
            let c = [s.at[0], s.at[1] + 0.45, s.at[2]];
            if let Some(t) = ray_sphere(p, &d, &c, 0.32) {
                cand.push((t, C::Seat(i)));
            }
        }
        // a consistent comparator (a[0] - b[0]) on finite numbers: V8's sort is stable, so is this
        cand.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut pen = k.pen;
        for (_, c) in cand {
            if pen <= 0.0 {
                break;
            }
            match c {
                C::Wheel(i) => {
                    self.hit_tyre(sim, i, &k);
                    pen -= 1.5;
                    hits.push(format!("tyre{i}"));
                }
                C::Seat(i) => {
                    let dmg = k.crew * (0.6 + 0.6 * self.rng());
                    self.hit_seat(sim, i, dmg, kind, false);
                    pen -= 0.7;
                    hits.push(format!("seat{i}"));
                }
                C::Comp(name) => {
                    let dmg = k.dmg * (0.7 + 0.6 * self.rng());
                    self.hit_comp(sim, name, dmg, &k);
                    pen -= if name == "engine" { 3.0 } else { 1.0 };
                    hits.push(name.to_string());
                }
            }
        }
        if hits.is_empty() && self.rng() < 0.3 {
            sim.ev("ricochet", None, 0.0);
        }
        hits
    }

    /// An explosion near / on the vehicle (power 1 = 82 mm mortar class at 0 m).
    pub fn blast(&mut self, sim: &mut VehicleSim, p: &[f64; 3], radius: f64, power: f64) {
        if self.state.wrecked {
            return;
        }
        let fall = |c: [f64; 3]| {
            let dd = jsmath::hypot3(c[0] - p[0], c[1] - p[1], c[2] - p[2]);
            jsmath::pow(clamp(1.0 - dd / radius, 0.0, 1.0), 1.5) * power
        };
        for (name, b) in self.comps.clone() {
            let Some(b) = b else { continue };
            let k = fall([(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0]);
            if k > 0.02 {
                self.hit_comp(sim, name, k * 0.9, &FRAG);
            }
        }
        let spec = self.spec.clone();
        for (i, w) in spec.wheels.iter().enumerate() {
            let k = fall([w.x, 0.4, w.z]);
            if k > 0.15 && self.rng() < k * 1.5 {
                self.puncture(sim, i, if k > 0.6 { 1.0 } else { 0.06 });
            }
        }
        for (i, s) in spec.seats.iter().enumerate() {
            let k = fall(s.at);
            if k > 0.03 {
                self.hit_seat(
                    sim,
                    i,
                    k * (if spec.kind == "jeep" || spec.kind == "truck" { 1.4 } else { 0.9 }),
                    "blast",
                    false,
                );
            }
        }
        if power * fall([0.0, 0.6, 0.0]) > 0.75 {
            self.wreck(sim, "blast");
        }
    }

    /// The sim's callback for its own events (crashes, rollovers, water). `has_x` = the JS passed a payload.
    pub fn on_event(&mut self, sim: &mut VehicleSim, ev: &Event, has_x: bool) {
        let e = ev.e;
        if e == "impact" && has_x && ev.num("speed").is_some_and(|s| s > 4.0) {
            let speed = ev.num("speed").unwrap();
            let sev = clamp((speed - 4.0) / 14.0, 0.0, 1.0);
            let front = ev.vec3("local").is_some_and(|l| l[2] < -0.5 * self.spec.dims.wheelbase);
            if front {
                self.hit_comp(sim, "radiator", sev * 0.9, &FRAG);
                if sev > 0.4 {
                    self.hit_comp(sim, "engine", sev * 0.5, &FRAG);
                }
            }
            if speed > 8.0 {
                for i in 0..self.state.seats.len() {
                    if self.state.seats[i].occupied {
                        let dmg = clamp((speed - 8.0) / 14.0, 0.0, 1.0) * (0.5 + self.rng() * 0.5);
                        self.hit_seat(sim, i, dmg, "crash", false);
                    }
                }
            }
            if speed > 20.0 {
                self.wreck(sim, "crash");
            }
        }
        if e == "rollover" {
            let speed = ev.num("speed").unwrap_or(f64::NAN);
            let open = self.spec.kind == "jeep" || self.spec.kind == "truck";
            for i in 0..self.state.seats.len() {
                if self.state.seats[i].occupied {
                    let dmg = (if open { 0.45 } else { 0.15 }) + (if speed > 8.0 { 0.3 } else { 0.0 }) * self.rng();
                    self.hit_seat(sim, i, dmg, "rollover", false);
                }
            }
            if self.rng() < 0.25 {
                self.state.fuel_leak = jsmath::max(self.state.fuel_leak, 0.05);
            }
        }
        if e == "hydrolock" {
            self.state.engine = 0.0;
        }
    }

    /// Per frame (`D.update(S, dt, env)`).
    pub fn update(&mut self, s: &mut VehicleSim, dt: f64, _env: &mut dyn Env) {
        if self.state.wrecked {
            s.mods.power = 0.0;
            s.eng.seized = true;
            return;
        }
        {
            let st = &mut self.state;
            if st.oil_leak > 0.0 {
                st.oil = jsmath::max(0.0, st.oil - st.oil_leak * dt);
            }
            if st.cool_leak > 0.0 {
                st.coolant =
                    jsmath::max(0.0, st.coolant - st.cool_leak * dt * (if s.eng.temp > 90.0 { 1.5 } else { 1.0 }));
            }
            if st.fuel_leak > 0.0 {
                s.fuel_l = jsmath::max(0.0, s.fuel_l - st.fuel_leak * dt);
            }
        }
        for i in 0..s.wheels.len() {
            let t = &mut self.state.tyres[i];
            if t.leak > 0.0 && t.pressure > 0.0 {
                t.pressure = jsmath::max(0.0, t.pressure - t.leak * dt);
            }
            s.wheels[i].ts.flat = clamp((0.45 - t.pressure) / 0.45, 0.0, 1.0);
            if s.wheels[i].ts.flat > 0.9 && !t.flat_ev {
                t.flat_ev = true;
                s.ev("flat", Some(vec![("wheel", EvVal::Num(i as f64))]), 0.0);
            }
            let t = &mut self.state.tyres[i];
            if s.wheels[i].ts.flat > 0.8 && (s.wheels[i].omega * s.wheels[i].r).abs() > 12.0 {
                t.blown = true;
            }
        }
        if s.eng.temp > 112.0 && s.eng.running {
            self.state.overheat_t += dt;
            if self.state.overheat_t > 0.5 {
                s.ev("overheat", Some(vec![("temp", EvVal::Num(s.eng.temp))]), 10.0);
            }
        } else {
            self.state.overheat_t = 0.0;
        }
        if s.eng.temp > 120.0 {
            self.state.engine -= (s.eng.temp - 120.0) * 0.0012 * dt;
        }
        if s.eng.running && s.eng.oil_p < 8.0 {
            self.state.engine -= 0.012 * dt * (0.3 + s.eng.rpm / 3000.0);
            s.ev("oilPressure", None, 8.0);
        }
        let lim = match self.spec.engine.governor {
            Some(g) => g[1],
            None => self.spec.engine.redline,
        };
        if s.eng.running && s.eng.rpm > lim * 1.15 {
            self.state.engine -= 0.01 * dt;
        }
        self.state.engine = clamp(self.state.engine, 0.0, 1.0);
        s.mods.power =
            if self.state.engine <= 0.0 { 0.0 } else { 0.35 + 0.65 * jsmath::min(1.0, self.state.engine * 1.4) };
        if self.state.engine <= 0.0 && !s.eng.seized {
            s.eng.seized = true;
            s.ev("seized", None, 0.0);
        }
        {
            let st = &mut self.state;
            if st.brake_leak > 0.0 {
                st.brakes = jsmath::max(0.0, st.brakes - st.brake_leak * dt);
            }
            s.mods.brake = if st.brakes > 0.5 {
                1.0
            } else if st.brakes > 0.15 {
                0.45
            } else {
                0.08
            };
            s.mods.steer = Some(if st.steering > 0.6 { 1.0 } else { 0.35 + st.steering });
            s.mods.pull = st.pull * (1.0 - st.steering);
            s.mods.drive = Some(if st.gearbox >= 0.3 {
                1.0
            } else if st.gearbox <= 0.0 {
                0.0
            } else {
                0.3 + st.gearbox
            });
            if st.battery < 0.3 {
                s.battery = jsmath::max(0.0, s.battery - dt * 0.001);
            }
        }
        if self.state.fire <= 0.0
            && self.state.fuel_leak > 0.0
            && (s.eng.temp > 100.0 || self.state.engine < 0.35)
            && self.rng() < dt * 0.08
        {
            self.start_fire(s, "leak");
        }
        if self.state.fire > 0.0 {
            let st = &mut self.state;
            st.fire_t += dt;
            st.fire = jsmath::min(
                1.5,
                st.fire
                    + dt * (0.03
                        + 0.04 * (if st.fuel_leak > 0.0 { 1.0 } else { 0.0 })
                        + 0.02 * (s.fuel_l / self.spec.fuel_capacity)),
            );
            st.engine = jsmath::max(0.0, st.engine - st.fire * 0.02 * dt);
            for i in 0..self.state.tyres.len() {
                if self.state.fire > 0.6 && self.rng() < dt * 0.05 {
                    self.state.tyres[i].blown = true;
                    self.state.tyres[i].pressure = 0.0;
                }
            }
            for i in 0..self.state.seats.len() {
                let se = &self.state.seats[i];
                if se.occupied && !se.dead && self.state.fire > 0.4 {
                    let dmg = self.state.fire * 0.04 * dt;
                    self.hit_seat(s, i, dmg, "fire", true);
                }
            }
            if s.in_water > 0.6 {
                self.state.fire = 0.0;
                s.ev("fireOut", None, 0.0);
            }
            if self.state.fire >= 1.4 || self.state.fire_t > 75.0 {
                self.wreck(s, "fire");
            }
        }
        if self.state.engine <= 0.0 && self.state.tyres.iter().all(|t| t.pressure <= 0.0) {
            self.wreck(s, "destroyed");
        }
    }

    fn start_fire(&mut self, sim: &mut VehicleSim, cause: &str) {
        if self.state.fire > 0.0 || self.state.wrecked {
            return;
        }
        self.state.fire = 0.12;
        self.state.fire_t = 0.0;
        sim.ev("fire", Some(vec![("cause", EvVal::Str(cause.to_string()))]), 0.0);
    }

    pub fn wreck(&mut self, sim: &mut VehicleSim, cause: &str) {
        if self.state.wrecked {
            return;
        }
        self.state.wrecked = true;
        self.state.cause = Some(cause.to_string());
        self.state.engine = 0.0;
        sim.eng.running = false;
        sim.eng.seized = true;
        sim.ev("wrecked", Some(vec![("cause", EvVal::Str(cause.to_string()))]), 0.0);
        if cause != "crash" {
            self.state.fire = jsmath::max(self.state.fire, 0.9);
        }
    }

    fn hit_tyre(&mut self, sim: &mut VehicleSim, i: usize, k: &Kind) {
        if self.rng() > k.tyre {
            return;
        }
        if self.rng() < k.blow {
            self.puncture(sim, i, 1.0);
        } else {
            let rate = 0.02 + 0.05 * self.rng();
            self.puncture(sim, i, rate);
        }
    }

    fn hit_comp(&mut self, sim: &mut VehicleSim, name: &str, dmg: f64, k: &Kind) {
        match name {
            "engine" => {
                self.state.engine = jsmath::max(0.0, self.state.engine - dmg);
                sim.ev("engineHit", Some(vec![("hp", EvVal::Num(self.state.engine))]), 0.0);
                if self.rng() < 0.35 {
                    let v = 0.004 + 0.02 * self.rng();
                    self.state.oil_leak = jsmath::max(self.state.oil_leak, v);
                    sim.ev("oilLeak", None, 0.0);
                }
                if self.rng() < 0.25 {
                    let v = 0.005 + 0.02 * self.rng();
                    self.state.cool_leak = jsmath::max(self.state.cool_leak, v);
                    sim.ev("coolantLeak", None, 0.0);
                }
                if self.rng() < k.fire * 0.5 && sim.eng.running {
                    self.start_fire(sim, "engine");
                }
            }
            "radiator" => {
                self.state.radiator = jsmath::max(0.0, self.state.radiator - dmg);
                let v = 0.01 + 0.05 * dmg * (1.0 + self.rng());
                self.state.cool_leak = jsmath::max(self.state.cool_leak, v);
                sim.ev("radiatorHit", None, 0.0);
                sim.ev("coolantLeak", None, 0.0);
            }
            "fuelTank" => {
                self.state.fuel_tank = jsmath::max(0.0, self.state.fuel_tank - dmg);
                let v = 0.03 + 0.4 * dmg * self.rng();
                self.state.fuel_leak = jsmath::max(self.state.fuel_leak, v);
                sim.ev("fuelLeak", None, 0.0);
                if self.rng() < k.fire * (if self.spec.diesel_fuel { 0.35 } else { 1.0 }) {
                    self.start_fire(sim, "tank");
                }
            }
            "battery" => {
                self.state.battery = jsmath::max(0.0, self.state.battery - dmg * 2.0);
                sim.ev("batteryHit", None, 0.0);
            }
            "gearbox" => {
                self.state.gearbox = jsmath::max(0.0, self.state.gearbox - dmg);
                if self.rng() < 0.3 {
                    self.state.oil_leak = jsmath::max(self.state.oil_leak, 0.002);
                }
            }
            "steering" => {
                self.state.steering = jsmath::max(0.0, self.state.steering - dmg);
                self.state.pull = if self.rng() < 0.5 { -0.12 } else { 0.12 };
                sim.ev("steeringHit", Some(vec![("hp", EvVal::Num(self.state.steering))]), 0.0);
            }
            "brakes" => {
                self.state.brakes = jsmath::max(0.0, self.state.brakes - dmg * 0.5);
                let v = 0.01 + 0.04 * self.rng();
                self.state.brake_leak = jsmath::max(self.state.brake_leak, v);
                sim.ev("brakeHit", None, 0.0);
            }
            _ => {}
        }
    }

    fn hit_seat(&mut self, sim: &mut VehicleSim, i: usize, dmg: f64, cause: &str, quiet: bool) {
        let Some(s) = self.state.seats.get_mut(i) else { return };
        if !s.occupied || s.dead {
            return;
        }
        s.hp = jsmath::max(0.0, s.hp - dmg);
        let (id, hp) = (s.id.clone(), s.hp);
        if !quiet || hp <= 0.0 {
            sim.ev(
                "crewHit",
                Some(vec![
                    ("seat", EvVal::Str(id.clone())),
                    ("dmg", EvVal::Num(dmg)),
                    ("cause", EvVal::Str(cause.to_string())),
                ]),
                0.0,
            );
        }
        if hp <= 0.0 {
            self.state.seats[i].dead = true;
            sim.ev("crewKilled", Some(vec![("seat", EvVal::Str(id)), ("cause", EvVal::Str(cause.to_string()))]), 0.0);
        }
    }
}

fn set_comp(comps: &mut Vec<(&'static str, Option<[f64; 6]>)>, name: &'static str, b: [f64; 6]) {
    // `comps.steering = [...]` on an object: an existing key keeps its place, a new one goes last
    if let Some(e) = comps.iter_mut().find(|(n, _)| *n == name) {
        e.1 = Some(b);
    } else {
        comps.push((name, Some(b)));
    }
}

#[inline]
fn or1(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 1.0 } else { x }
}

/// The entry distance of a ray into a box (model frame), or None.
pub fn ray_box(p: &[f64; 3], d: &[f64; 3], b: &[f64; 6]) -> Option<f64> {
    let mut t0 = -1e9;
    let mut t1 = 1e9;
    for a in 0..3 {
        let lo = b[a];
        let hi = b[a + 3];
        if d[a].abs() < 1e-9 {
            if p[a] < lo || p[a] > hi {
                return None;
            }
            continue;
        }
        let mut ta = (lo - p[a]) / d[a];
        let mut tb = (hi - p[a]) / d[a];
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        t0 = jsmath::max(t0, ta);
        t1 = jsmath::min(t1, tb);
        if t0 > t1 {
            return None;
        }
    }
    if t1 < 0.0 { None } else { Some(jsmath::max(0.0, t0)) }
}

/// The entry distance of a ray into a sphere, or None.
pub fn ray_sphere(p: &[f64; 3], d: &[f64; 3], c: &[f64; 3], r: f64) -> Option<f64> {
    let ox = p[0] - c[0];
    let oy = p[1] - c[1];
    let oz = p[2] - c[2];
    let b = ox * d[0] + oy * d[1] + oz * d[2];
    let q = ox * ox + oy * oy + oz * oz - r * r;
    let h = b * b - q;
    if h < 0.0 {
        return None;
    }
    let t = -b - h.sqrt();
    if t < -2.0 * r { None } else { Some(jsmath::max(0.0, t)) }
}
