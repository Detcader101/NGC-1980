//! Original tools/marinebench.mjs callers/predicates, with the actual native MarineSim and platform functions.
use ngc_core::{jsmath as m, three::Vector3};
use ngc_infantry::{
    footplatform::{self, Attitude, PlatformWorld, ShipFrame},
    footsim::WalkerWorld,
    inventory::Inventory,
    marinesim::{MarineSim, MarineWorld},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
const DT: f64 = 1.0 / 30.0;
struct World {
    ship: ShipFrame,
    target: bool,
    hits: usize,
}
impl Default for World {
    fn default() -> Self {
        Self {
            ship: ShipFrame {
                position: Vector3::new(300.0, 0.0, 0.0),
                attitude: Some(Attitude::default()),
                ..Default::default()
            },
            target: false,
            hits: 0,
        }
    }
}
impl World {
    fn terrain(x: f64, z: f64) -> f64 {
        if x > 30.0 && x < 31.0 && z.abs() < 5.0 {
            3.0
        } else if x > 150.0 {
            -20.0
        } else {
            0.0
        }
    }
    fn deck(&self, x: f64, z: f64) -> f64 {
        let [lx, lz] = self.ship.to_local(x, z);
        if lx.abs() > 14.0 || lz.abs() > 60.0 {
            return -1e9;
        }
        let a = self.ship.attitude.unwrap();
        let y1 = lx * m::sin(a.roll) + 8.0 * m::cos(a.roll);
        self.ship.position.y + a.heave + y1 * m::cos(a.pitch) - lz * m::sin(a.pitch)
    }
    fn seaway(&mut self, t: f64) {
        self.ship.attitude = Some(Attitude {
            heave: 0.35 * m::sin(t * 0.8),
            pitch: 0.012 * m::sin(t * 0.9 + 1.0),
            roll: 0.03 * m::sin(t * 0.33),
        });
    }
}
impl PlatformWorld for World {
    fn deck_y(&mut self, x: f64, z: f64, _: f64) -> f64 {
        self.deck(x, z)
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<Value> {
        (self.deck(x, z) > -1e8).then(|| json!({"$ship":1}))
    }
    fn frame(&self, u: &Value) -> ShipFrame {
        assert_eq!(u, &json!({"$ship":1}));
        self.ship
    }
}
impl WalkerWorld for World {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64, tall: Option<f64>) -> f64 {
        let t = Self::terrain(x, z);
        let d = self.deck(x, z);
        if d > -1e8 {
            if d <= y + step {
                return m::max(d, t);
            }
            if y + tall.unwrap_or(1.8) < self.ship.position.y - 4.0 {
                return t;
            }
            return f64::INFINITY;
        }
        if t > y + step { f64::INFINITY } else { t }
    }
    fn sample(&mut self, x: f64, z: f64, o: &mut Value) {
        let d = self.deck(x, z);
        let t = Self::terrain(x, z);
        if d > -1e8 {
            *o = json!({"h":d,"surface":"deck","water":0,"ny":1});
        } else {
            *o = json!({"h":t,"water":if t<0.0{-t}else{0.0},"surface":if t<0.0{"water"}else{"grass"},"ny":1});
        }
    }
    fn collide(&mut self, _: &mut Value) -> f64 {
        0.0
    }
    fn ladder_at(&mut self, _: f64, _: f64, _: f64, _: f64) -> Option<Value> {
        None
    }
    fn carry(&mut self, o: &mut Value) {
        footplatform::carry(o, self);
    }
    fn settle(&mut self, o: &mut Value, on: bool) {
        footplatform::settle(o, on, self);
    }
    fn surface_speed(&self, s: &str) -> Option<f64> {
        Some(match s {
            "grass" => 0.95,
            "water" => 0.5,
            "deck" => 1.0,
            _ => return None,
        })
    }
}
impl MarineWorld for World {
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3], _: &Value) -> Option<Value> {
        if !self.target {
            return None;
        }
        let [x0, y0, z0] = a;
        let [x1, y1, z1] = b;
        if z0 > -100.0 && z1 <= -100.0 {
            let t = (z0 + 100.0) / (z0 - z1);
            let x = x0 + (x1 - x0) * t;
            let y = y0 + (y1 - y0) * t;
            if x.abs() < 0.5 && y > 0.8 && y < 1.8 {
                self.hits += 1;
                return Some(
                    json!({"t":t,"x":x,"y":y,"z":-100,"nx":0,"ny":0,"nz":1,"material":"steel","thickness":10}),
                );
            }
        }
        if y1 < 0.0 {
            let t = y0 / (y0 - y1);
            return Some(
                json!({"t":t,"x":x0+(x1-x0)*t,"y":0,"z":z0+(z1-z0)*t,"nx":0,"ny":1,"nz":0,"material":"soil","thickness":1e9}),
            );
        }
        None
    }
}
struct Host {
    ms: MarineSim,
    inv: Inventory,
    alloc: ItemAllocator,
    world: World,
}
impl Host {
    fn new(seed: u32, sway: Option<f64>) -> Self {
        let mut inv = Inventory::default();
        let mut alloc = ItemAllocator::default();
        let o = if let Some(sway) = sway { json!({"seed":seed,"swayScale":sway}) } else { json!({"seed":seed}) };
        let ms = MarineSim::new(&o, &mut inv, None, &mut alloc);
        Self { ms, inv, alloc, world: World::default() }
    }
    fn step(&mut self, dt: f64, mut input: Value) -> Value {
        self.ms.step(dt, &mut input, &mut self.world, &mut self.inv, &mut self.alloc)
    }
    fn run(&mut self, secs: f64, mut input: impl FnMut(f64) -> Value, mut each: impl FnMut(&mut Self, f64)) {
        let mut t = 0.0;
        while t < secs {
            each(self, t);
            self.step(DT, input(t));
            t += DT;
        }
    }
    fn n(&self, k: &str) -> f64 {
        self.ms.walker.state[k].as_f64().unwrap()
    }
    fn s(&self, k: &str) -> f64 {
        self.ms.rifleman.soldier.state[k].as_f64().unwrap()
    }
    fn p(&self) -> Vector3 {
        Vector3::new(self.n("x"), self.n("y"), self.n("z"))
    }
    fn local(&self) -> Vector3 {
        let p = self.p();
        self.world.ship.to_ship(p.x, p.y, p.z)
    }
    fn root(&self) -> usize {
        self.ms.bridge.root
    }
}
fn idle() -> Value {
    json!({"move":[0,0],"look":[0,0],"actions":[]})
}
fn inp(v: Value) -> Value {
    let mut i = idle();
    for (k, v) in v.as_object().unwrap() {
        i[k] = v.clone();
    }
    i
}
fn noop(_: &mut Host, _: f64) {}
fn check(name: &str, ok: bool, got: impl std::fmt::Debug) {
    println!("{} {name}: {got:?}", if ok { "PASS" } else { "FAIL" });
    assert!(ok, "{name}: {got:?}");
}
#[test]
fn original_marine_movement_and_full_seaway_deck() {
    let mut h = Host::new(1, Some(0.0));
    h.ms.place(-60.0, 0.0, 20.0, -std::f64::consts::PI / 2.0, "stand");
    let load = h.s("load");
    check("inventory fighting kit", load > 18.0 && load < 34.0, load);
    h.run(3.0, |_| inp(json!({"move":[0,1],"walk":true})), noop);
    let x = h.n("x");
    h.run(4.0, |_| inp(json!({"move":[0,1],"walk":true})), noop);
    let v = (h.n("x") - x) / 4.0;
    check("quick time", (v - 1.52).abs() < 0.08, v);
    h.run(3.0, |_| inp(json!({"move":[0,1]})), noop);
    let x = h.n("x");
    h.run(4.0, |_| inp(json!({"move":[0,1]})), noop);
    let v = (h.n("x") - x) / 4.0;
    check("loaded double time", v > 2.4 && v < 2.8, v);
    h.ms.place(20.0, 0.0, 0.0, -std::f64::consts::PI / 2.0, "stand");
    h.run(8.0, |_| inp(json!({"move":[0,1]})), noop);
    let vx = h.ms.rifleman.soldier.state["vel"]["x"].as_f64().unwrap();
    check("walker stops soldier at wall", h.n("x") <= 30.01 && h.n("x") > 28.5 && vx.abs() < 0.5, (h.n("x"), vx));
    h.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
    h.run(0.03, |_| inp(json!({"stance":"prone"})), noop);
    h.run(3.0, |_| idle(), noop);
    let ey = h.ms.rifleman.soldier.state["eye"]["y"].as_f64().unwrap() - h.n("y");
    check(
        "prone body and walker",
        h.ms.rifleman.soldier.state["stance"] == "prone" && h.ms.walker.state["stance"] == "prone" && ey < 0.5,
        ey,
    );
    let mut h = Host::new(2, Some(0.0));
    let y = h.world.deck(306.0, 20.0);
    h.ms.place(306.0, y, 20.0, 0.0, "stand");
    h.run(0.5, |_| idle(), noop);
    let l0 = h.local();
    let mut worst = 0.0;
    let mut t = 0.0;
    for _ in 0..600 {
        t += DT;
        h.world.seaway(t);
        h.world.ship.position.x += -m::sin(h.world.ship.yaw) * 5.0 / 30.0;
        h.world.ship.position.z += -m::cos(h.world.ship.yaw) * 5.0 / 30.0;
        h.world.ship.yaw += 0.02 / 30.0;
        h.world.ship.position.y += 0.3 / 30.0;
        h.step(DT, idle());
        let l = h.local();
        worst = m::max(worst, m::hypot2(l.x - l0.x, l.z - l0.z));
    }
    check(
        "full seaway deck carry",
        worst < 0.05 && h.ms.walker.state["plat"] == json!({"$ship":1}) && h.ms.walker.state["onGround"] == true,
        worst,
    );
    let l = h.local();
    check("feet in deck frame", (l.y - 8.0).abs() < 0.06, l.y);
    let yaw = h.s("yaw") - h.world.ship.yaw;
    check("view heading carried", yaw.abs() < 0.01, yaw);
    let a = h.local();
    h.ms.rifleman.soldier.state["yaw"] = json!(h.world.ship.yaw);
    h.run(
        6.0,
        |_| inp(json!({"move":[0,1],"walk":true})),
        |h, _| {
            t += DT;
            h.world.seaway(t);
            h.world.ship.position.z -= 5.0 / 30.0;
        },
    );
    let b = h.local();
    check("forward along rolling deck", a.z - b.z > 7.0 && (b.x - a.x).abs() < 0.4, (a.z - b.z, b.x - a.x));
}
#[test]
fn original_marine_inventory_magazines_resupply_law_and_target() {
    let mut h = Host::new(3, Some(0.0));
    h.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
    let root = h.root();
    let rifle = h.inv.slot(root, "primary").unwrap();
    let mag = h.inv.slot(rifle, "mag").unwrap();
    let cur = h.ms.rifleman.cur().unwrap();
    check(
        "M16 inventory magazine",
        cur.state["key"] == "M16A1" && cur.state["mag"]["inst"]["uid"] == h.inv.items[mag].data["uid"],
        &cur.state["mag"],
    );
    let n0 = h.inv.mag_count(mag);
    h.run(3.0, |t| inp(json!({"fire":(t*4.0).floor()%2.0==0.0})), noop);
    let n1 = h.inv.mag_count(mag);
    check("rounds consumed from inventory", n1 < n0, (n0, n1));
    let before = h.inv.count_rounds(root, "556");
    let old = h.inv.slot(rifle, "mag").unwrap();
    h.run(0.1, |_| inp(json!({"actions":["reload"]})), noop);
    h.run(6.0, |_| idle(), noop);
    let newmag = h.inv.slot(rifle, "mag").unwrap();
    let cur = h.ms.rifleman.cur().unwrap();
    check(
        "tactical reload from pouch",
        newmag != old
            && cur.state["mag"]["inst"]["uid"] == h.inv.items[newmag].data["uid"]
            && h.inv.mag_count(newmag) >= 18.0,
        h.inv.mag_count(newmag),
    );
    check(
        "old magazine stowed",
        h.inv.parent_of(old).is_some() && h.inv.is_within(old, root) && !h.inv.is_within(old, rifle),
        h.inv.parent_of(old),
    );
    check(
        "reload conserves carried rounds",
        h.inv.count_rounds(root, "556") == before,
        (before, h.inv.count_rounds(root, "556")),
    );
    let other = h
        .inv
        .walk(root)
        .into_iter()
        .find(|&id| h.inv.def(id)["mag"]["cal"] == "556" && !h.inv.is_within(id, rifle))
        .unwrap();
    h.inv.detach(newmag);
    h.inv.auto_store(root, newmag, None);
    h.inv.detach(other);
    h.inv.slot_in(rifle, "mag", other);
    h.run(0.1, |_| idle(), noop);
    check(
        "gear screen magazine feeds gun",
        h.ms.rifleman.cur().unwrap().state["mag"]["inst"]["uid"] == h.inv.items[other].data["uid"],
        h.inv.items[other].data["uid"].clone(),
    );
    for _ in 0..12 {
        h.run(6.0, |t| inp(json!({"fire":m::round(t*30.0)%4.0<2.0})), noop);
        h.run(0.05, |_| inp(json!({"actions":["reloadSpeed"]})), noop);
        h.run(3.0, |_| idle(), noop);
    }
    let rounds = h
        .inv
        .walk(root)
        .iter()
        .filter(|&&i| h.inv.def(i)["mag"]["cal"] == "556")
        .fold(0.0, |s, &i| s + h.inv.mag_count(i));
    check("all magazines fired dry", rounds == 0.0 && h.ms.rifleman.cur().unwrap().rounds() == 0.0, rounds);
    let got = h.ms.resupply(&mut h.inv, &mut h.alloc);
    h.run(0.1, |_| idle(), noop);
    check("pad resupply", h.inv.count_rounds(root, "556") >= 120.0 && !got.as_array().unwrap().is_empty(), got);
    let law = h.ms.rifleman.slots.iter().position(|w| w.state["key"] == "M72A2").unwrap();
    h.run(0.05, |_| inp(json!({"actions":[format!("slot{}",law+1)]})), noop);
    h.run(2.5, |_| idle(), noop);
    h.run(0.05, |_| inp(json!({"actions":["law"]})), noop);
    h.run(3.0, |_| idle(), noop);
    h.run(0.05, |_| inp(json!({"actions":["law"]})), noop);
    h.run(3.0, |_| idle(), noop);
    h.run(2.0, |_| inp(json!({"ads":true})), noop);
    h.run(0.5, |_| inp(json!({"ads":true,"fire":true})), noop);
    h.run(3.0, |_| idle(), noop);
    check(
        "LAW tube discarded",
        h.inv.slot(root, "secondary").is_none() && !h.ms.rifleman.slots.iter().any(|w| w.state["key"] == "M72A2"),
        h.inv.slot(root, "secondary"),
    );
    let mut h = Host::new(4, Some(0.0));
    h.world.target = true;
    h.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
    h.run(1.0, |_| inp(json!({"ads":true})), noop);
    for k in 0..150 {
        h.ms.rifleman.soldier.state["pitch"] = json!(0);
        h.step(DT, inp(json!({"ads":true,"fire":k%30<2})));
    }
    h.run(1.0, |_| inp(json!({"ads":true})), noop);
    check("host raycast 100m target", h.world.hits >= 3, h.world.hits);
}
#[test]
fn original_marine_wound_bleed_treatment_and_death() {
    let mut h = Host::new(5, None);
    h.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
    let r=h.ms.hit(&mut json!({"round":"M193","velocity":900,"part":"legL","zone":"thigh","dir":[0,0,1],"kind":"bullet","source":"TEST"}),&mut h.inv);
    check("rifle thigh wound bleed", r["hp"].as_f64().unwrap() > 0.0, &r);
    h.ms.medical.state["bleeds"] = json!([]);
    h.ms.medical.state["regions"]["legL"]["hp"] = json!(40);
    let fem = json!({"id":99,"region":"legL","zone":"thigh","type":"arterial","rate":500,"ctl":"tq","name":"FEMORAL","clot":0,"ctrl":1,"t":0,"dressed":false,"packed":false,"stopped":false});
    h.ms.medical.state["bleeds"].as_array_mut().unwrap().push(fem.clone());
    let mut t = 0.0;
    while h.ms.state["dead"] != true && t < 900.0 {
        h.step(0.25, idle());
        t += 0.25;
    }
    check(
        "untreated femoral death",
        h.ms.state["dead"] == true && t > 120.0 && t < 600.0,
        (t, h.ms.state["cause"].clone()),
    );
    let fem = h.ms.medical.state["bleeds"][0].clone(); // source reuses the first case's mutated bleed
    let mut h = Host::new(6, None);
    h.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
    h.ms.medical.state["bleeds"].as_array_mut().unwrap().push(fem);
    h.ms.medical.state["regions"]["legL"]["hp"] = json!(40);
    h.run(10.0, |_| idle(), noop);
    let cravat = h.inv.walk(h.root()).into_iter().find(|&i| h.inv.items[i].data["id"] == "cravat").unwrap();
    let req = json!({"item":h.inv.snapshot(cravat),"region":"legL","by":{"self":true,"skill":"rifleman"}});
    let tr = h.ms.medical.with_shared_rng(&mut h.ms.rifleman.rng, |m| m.start_treatment(&req));
    let mut tt = 0.0;
    while !h.ms.medical.state["action"].is_null() && tt < 120.0 {
        h.step(0.25, idle());
        tt += 0.25;
    }
    let flow = h.ms.medical.bleed_rate();
    check(
        "kit cravat tourniquet",
        tr["ok"] == true && !h.ms.medical.state["regions"]["legL"]["tq"].as_array().unwrap().is_empty(),
        (tr, tt, flow),
    );
    check(
        "medical leg injury slows soldier",
        h.ms.state["mods"]["legL"].as_f64().unwrap() > 0.2,
        h.ms.state["mods"]["legL"].clone(),
    );
}
