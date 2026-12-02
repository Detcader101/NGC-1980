#![recursion_limit = "512"]
//! main.js's helicopter layer against the JS: native/golden/air/hueygame.json (exporter tools/golden/air/hueygame.mjs,
//! main.js's own functions cut out between anchor lines and run against a recording stub world).
//!
//! Every record is one call of the layer from the recorded state: the test loads the whole state before (flight model,
//! input layer, systems, damage model, the helicopter's Z and G, dispenser, sight, the world's mutable state), builds
//! a replay world from the record's facts (the same pure ground / sea / deck / hole functions as the exporter's stub,
//! the dice the call drew), makes the call, and compares the state after, the tape of every effect on the world in
//! order (with what the world answered) and the call's answer; an update's views (heliLook, heliPanel, hueyHint,
//! hueyLine) are compared from the recorded state after it.
//! `cargo test -p ngc-air --test hueygame_golden -- --nocapture`

mod hueykit;

use hueykit::{a3, hotas_of, load_d, load_h, load_hi, load_s, opt, snap_d, snap_h, snap_hi, snap_s, v3};
use ngc_air::SurfVel;
use ngc_air::cmdisp::{CmKind, DropCm};
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::heli::{HeliCtl, Keys, Press};
use ngc_air::helisys::{EngineCtl, Gov};
use ngc_air::huey::HueySim;
use ngc_air::hueygame::{
    AiCtl, HueyG, HueyGame, HueyInput, HueyWorld, HueyZ, Island, Pad, Sfx, Spot, Svc, SwitchCockpit, SwitchRoute,
    operate_switch_route, pick_switch, silence, switch_cockpit,
};
use ngc_air::hueysight::Sight;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::root::damage::HeliDamage;
use serde_json::json;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

// ------------------------------------------------------------------------------------------------ the stub world
fn in_deck(x: f64, z: f64) -> bool {
    x > 300.0 && x < 400.0 && z > -30.0 && z < 30.0
}

/// The replay world: the record's facts, the case's layout, the world's mutable state, the dice, the tape.
struct Rw<'a> {
    f: &'a Value,
    cfg: &'a Value,
    input: HueyInput,
    dice: Rc<RefCell<VecDeque<f64>>>,
    tape: Vec<Value>,
    /// cm.js's flare / chaff lists, read by the exporter after the call
    cm_tape: Vec<Value>,
    res: f64,
    helm: bool,
    drop: [bool; 3],
    ai_phase: String,
    cockpit_cam: bool,
    chase_cam: bool,
    big_map: bool,
    locked: bool,
    head: [f64; 2],
}
impl Rw<'_> {
    fn b(&self, k: &str) -> bool {
        self.f[k].as_bool().unwrap_or_else(|| panic!("fact {k}"))
    }
    fn s(&self, k: &str) -> String {
        self.f[k].as_str().unwrap_or_else(|| panic!("fact {k}")).to_string()
    }
    fn rec(&mut self, v: Value) {
        self.tape.push(v);
    }
}
fn ctl4(c: &HeliCtl) -> Value {
    json!([c.cx, c.cy, c.pedal, c.coll])
}

impl HueyWorld for Rw<'_> {
    fn input(&self) -> HueyInput {
        self.input.clone()
    }
    fn random(&mut self) -> f64 {
        self.dice.borrow_mut().pop_front().expect("a die the JS did not draw")
    }
    fn now(&self) -> f64 {
        f64_of(&self.f["now"])
    }
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        if in_deck(x, z) {
            12.0
        } else if x < -200.0 {
            -6.0
        } else {
            0.5 + x * 0.002 + z * 0.001
        }
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        !in_deck(x, z) && x < -200.0
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        if !in_deck(x, z) {
            return None;
        }
        let d = &self.cfg["deckSv"];
        Some(SurfVel {
            vx: f64_of(&d["vx"]),
            vy: f64_of(&d["vy"]),
            vz: f64_of(&d["vz"]),
            w: f64_of(&d["w"]),
            cx: f64_of(&d["cx"]),
            cz: f64_of(&d["cz"]),
        })
    }
    fn carrier_at(&self, x: f64, z: f64) -> bool {
        in_deck(x, z) && !self.b("carrierSinking")
    }
    fn pads(&self) -> Vec<Pad> {
        self.cfg["pads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Pad {
                x: f64_of(&p["x"]),
                z: f64_of(&p["z"]),
                r: f64_of(&p["r"]),
                owner: p["owner"].as_i64().unwrap() as i32,
                name: p["name"].as_str().unwrap().into(),
            })
            .collect()
    }
    fn islands(&self) -> Vec<Island> {
        let i = self.f["islands"].as_u64().unwrap() as usize;
        self.cfg["islandSets"][i]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Island {
                owner: p["owner"].as_i64().unwrap() as i32,
                cave: p["cave"].as_bool().unwrap(),
                pad_x: f64_of(&p["pad"]["x"]),
                pad_z: f64_of(&p["pad"]["z"]),
                name: p["name"].as_str().unwrap().into(),
                kind: p["kind"].as_str().unwrap().into(),
            })
            .collect()
    }
    fn battleship(&self) -> Option<(f64, f64)> {
        let b = &self.f["battleship"];
        if b.is_null() { None } else { Some((f64_of(&b[0]), f64_of(&b[1]))) }
    }
    fn enemy_bship(&self) -> f64 {
        f64_of(&self.f["bship"])
    }
    fn hole_of(&self, x: f64, z: f64) -> Option<f64> {
        let h = &self.cfg["hole"];
        let (hx, hz) = (f64_of(&h["x"]), f64_of(&h["z"]));
        if (x - hx) * (x - hx) + (z - hz) * (z - hz) < f64_of(&h["r2"]) { Some(f64_of(&h["h"])) } else { None }
    }
    fn enter_cave(&mut self, _x: f64, _z: f64) {
        let n = self.cfg["hole"]["name"].clone();
        self.rec(json!(["enterCave", n]));
    }
    fn spawn_spot(&self) -> Spot {
        let s = &self.f["spawn"];
        Spot { x: f64_of(&s["x"]), y: f64_of(&s["y"]), z: f64_of(&s["z"]), yaw: f64_of(&s["yaw"]) }
    }
    fn param_cold(&self) -> bool {
        self.b("cold")
    }
    fn res(&self) -> f64 {
        self.res
    }
    fn set_res(&mut self, v: f64) {
        self.res = v;
    }
    fn over(&self) -> bool {
        self.b("over")
    }
    fn bench(&self) -> bool {
        self.b("bench")
    }
    fn bench_ai(&self) -> bool {
        self.b("benchAI")
    }
    fn playing(&self) -> bool {
        self.s("state") == "play"
    }
    fn zarch(&self) -> bool {
        self.s("mode") == "zarch"
    }
    fn craft(&self) -> String {
        self.s("craft")
    }
    fn cave_alive(&self) -> bool {
        self.b("Talive")
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.rec(json!(["say", text, secs]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.rec(json!(["feed", text, kind]));
    }
    fn sfx(&mut self, s: Sfx) -> bool {
        let v = match s {
            Sfx::Ui => json!(["sfx", "ui", "select"]),
            Sfx::Refuel => json!(["sfx", "refuel"]),
            Sfx::Hit => {
                if !self.b("sfxHit") {
                    return false;
                }
                json!(["sfx", "hit"])
            }
            Sfx::Boom(x) => json!(["sfx", "boom", x]),
            Sfx::Shot => json!(["sfx", "shot"]),
            Sfx::Dock => json!(["sfx", "dock"]),
            Sfx::Engine(x) => json!(["sfx", "engine", x]),
            Sfx::Blip(a, b, c, w, v) => json!(["sfx", "blip", a, b, c, w, v]),
            Sfx::Huey(h) => json!(["sfx", "huey", {
                "nr": h.nr, "n1": h.n1, "load": h.load, "torque": h.torque, "vib": h.vib, "horn": h.horn, "inside": h.inside,
                "spd": h.spd, "on": h.on }]),
        };
        self.rec(v);
        true
    }
    fn has_huey_sound(&self) -> bool {
        self.b("hueySfx")
    }
    fn voice(&mut self, kind: &str) {
        self.rec(json!(["voice", kind]));
    }
    fn fire_bullet(&mut self, p: Vector3, v: Vector3) {
        self.rec(json!(["fireBullet", a3(p), a3(v)]));
    }
    fn fire_rocket(&mut self, p: Vector3, v: Vector3) {
        self.rec(json!(["fireRocket", a3(p), a3(v)]));
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) {
        self.rec(json!(["dropBomb", a3(p), a3(v)]));
    }
    fn flash(&mut self, p: Vector3, s: f64) {
        self.rec(json!(["flash", a3(p), s]));
    }
    fn has_casing(&self) -> bool {
        self.b("casing")
    }
    fn casing(&mut self, a: [f64; 6]) {
        self.rec(json!(["casing", a.to_vec()]));
    }
    fn explode_huey(&mut self, p: Vector3) {
        self.rec(json!(["explode", a3(p), 2.4, { "fire": 45, "debris": 16, "color": 0x55613d, "oil": true }]));
    }
    fn drop_cm(&mut self, d: DropCm) {
        self.cm_tape.push(json!(["dropCM", d.kind.as_str(), a3(d.p), a3(d.v)]));
    }
    fn rotor_wash(&mut self, x: f64, z: f64, agl: f64, rpm: f64, thrust: f64, dt: f64) {
        self.rec(json!(["wash", x, z, agl, rpm, thrust, dt]));
    }
    fn drop_controlling(&self) -> bool {
        self.drop[0]
    }
    fn drop_active(&self) -> bool {
        self.drop[1]
    }
    fn drop_flying(&self) -> bool {
        self.drop[2]
    }
    fn drop_engine_level(&self) -> f64 {
        f64_of(&self.f["dropLevel"])
    }
    fn drop_update(&mut self, dt: f64, ctl: &HeliCtl, _h: &HueySim) {
        self.rec(json!(["drop.update", dt, ctl4(ctl)]));
        let a = &self.f["dropAfter"];
        if a.is_object() {
            for (i, k) in ["controlling", "active", "flying"].iter().enumerate() {
                if let Some(b) = a[*k].as_bool() {
                    self.drop[i] = b;
                }
            }
        }
    }
    fn helm_active(&self) -> bool {
        self.helm
    }
    fn helm_update(&mut self, dt: f64, ctl: &HeliCtl, up: bool, down: bool) {
        self.rec(json!(["helm.update", dt, ctl4(ctl), up, down]));
        if let Some(b) = self.f["helmAfter"].as_bool() {
            self.helm = b;
        }
    }
    fn heli_ai_phase(&self) -> String {
        self.ai_phase.clone()
    }
    fn heli_ai_dest(&self) -> Option<String> {
        self.f["aiDest"].as_str().map(String::from)
    }
    fn heli_ai_step(&mut self, _h: &HueySim, dt: f64) -> Option<AiCtl> {
        let a = self.f["aiCtl"].clone();
        self.rec(json!(["heliAI.step", dt, a]));
        if let Some(p) = self.f["aiPhaseAfter"].as_str() {
            self.ai_phase = p.into();
        }
        if a.is_null() {
            None
        } else {
            Some(AiCtl {
                cx: f64_of(&a["cx"]),
                cy: f64_of(&a["cy"]),
                pedal: f64_of(&a["pedal"]),
                coll: f64_of(&a["coll"]),
            })
        }
    }
    fn heli_ai_off(&mut self) {
        self.rec(json!(["heliAI.off"]));
        self.ai_phase = "off".into();
    }
    fn airlift_mass(&self) -> f64 {
        f64_of(&self.f["airMass"])
    }
    fn airlift_ext(&self) -> bool {
        self.b("sling")
    }
    fn airlift_force(&self, _h: f64, hs: &HueySim, fw: &mut Vector3, tw: &mut Vector3) {
        // the exporter's slingExt
        fw.y -= 2000.0;
        fw.x -= 40.0 * hs.vel.x;
        tw.z += 300.0;
    }
    fn airlift_update(&mut self, dt: f64, piloted: bool, ctl: &HeliCtl, alive: bool) {
        self.rec(json!(["airlift.update", dt, piloted, ctl.winch, alive]));
    }
    fn airlift_lost(&mut self) {
        self.rec(json!(["airlift.lost"]));
    }
    fn update_rescue(&mut self, dt: f64, landed: bool, in_cave: bool) {
        self.rec(json!(["updateRescue", dt, landed, in_cave]));
    }
    fn cancel_rescue(&mut self) {
        self.rec(json!(["cancelRescue"]));
    }
    fn call_logistics(&mut self) {
        self.rec(json!(["callLogistics"]));
    }
    fn auto_next(&mut self) {
        self.rec(json!(["autoNext"]));
    }
    fn on_unit_lost(&mut self, id: &str, why: &str, mine: bool) {
        self.rec(json!(["onUnitLost", id, why, mine]));
    }
    fn add_score(&mut self, n: f64) {
        self.rec(json!(["addScore", n]));
    }
    fn heli_home(&mut self) {
        self.rec(json!(["heliHome"]));
    }
    fn hurt_active(&mut self, amount: f64, why: &str) {
        self.rec(json!(["active.hurt", amount, why]));
    }
    fn show_heli(&mut self) {
        self.rec(json!(["showHeli", true]));
    }
    fn cockpit_press(&mut self, id: &str) {
        self.rec(json!(["cockpit.press", id]));
    }
    fn cockpit_visible(&self) -> bool {
        self.b("inside")
    }
    fn cockpit_cam(&self) -> bool {
        self.cockpit_cam
    }
    fn set_cockpit_cam(&mut self, v: bool) {
        self.cockpit_cam = v;
    }
    fn chase_cam(&self) -> bool {
        self.chase_cam
    }
    fn pointer_locked(&self) -> bool {
        self.locked
    }
    fn exit_pointer_lock(&mut self) {
        self.rec(json!(["exitPointerLock"]));
        self.locked = false;
    }
    fn head_reset(&mut self) {
        self.head = [0.0, 0.0];
    }
    fn big_map(&self) -> bool {
        self.big_map
    }
    fn close_big_map(&mut self) {
        self.big_map = false;
        self.rec(json!(["setMapSize"]));
    }
    fn cam_pos(&self) -> Vector3 {
        v3(&self.f["cam"])
    }
    fn active_is_air(&self) -> bool {
        !self.b("activeNone") && self.b("activeAir")
    }
}

// ------------------------------------------------------------------------------------------------ state
fn input_of(r: &Value) -> HueyInput {
    let i = &r["input"];
    let keys: Vec<&str> = i["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    let has = |c: &[&str]| c.iter().any(|k| keys.contains(k));
    HueyInput {
        keys: Keys {
            right: has(&["KeyD", "ArrowRight"]),
            left: has(&["KeyA", "ArrowLeft"]),
            back: has(&["KeyS", "ArrowDown"]),
            fwd: has(&["KeyW", "ArrowUp"]),
            ped_r: has(&["KeyE"]),
            ped_l: has(&["KeyQ"]),
            winch: has(&["KeyR"]),
            coll_up: has(&["Space", "ShiftLeft", "ShiftRight"]),
            coll_dn: has(&["ControlLeft", "KeyZ"]),
        },
        home: has(&["Home"]),
        page_up: has(&["PageUp"]),
        page_down: has(&["PageDown"]),
        key_g: has(&["KeyG"]),
        key_b: has(&["KeyB"]),
        helm_up: has(&["Space", "ShiftLeft"]),
        helm_down: has(&["ControlLeft", "KeyZ"]),
        hotas: hotas_of(&i["ctl"]),
        hw: i["hw"].as_bool().unwrap(),
        fire: i["fire"].as_bool().unwrap(),
    }
}

fn load_ctl(c: &Value) -> Option<(HeliCtl, EngineCtl)> {
    if c.is_null() {
        return None;
    }
    let raw = &c["raw"];
    let p = &c["press"];
    let h = HeliCtl {
        cx: f64_of(&c["cx"]),
        cy: f64_of(&c["cy"]),
        pedal: f64_of(&c["pedal"]),
        coll: f64_of(&c["coll"]),
        sas: c["sas"].as_bool().unwrap(),
        fire: c["fire"].as_bool().unwrap(),
        winch: c["winch"].as_bool().unwrap(),
        rocket: c["rocket"].as_bool().unwrap(),
        bomb: c["bomb"].as_bool().unwrap(),
        hat_x: f64_of(&c["hatX"]),
        hat_y: f64_of(&c["hatY"]),
        source: c["source"].as_str().unwrap().into(),
        raw: if raw.is_null() { (0.0, 0.0, 0.0) } else { (f64_of(&raw[0]), f64_of(&raw[1]), f64_of(&raw[2])) },
        starter: None,
        press: if p.is_null() {
            None
        } else {
            Some(Press {
                sas: p["sas"].as_bool().unwrap(),
                trim: p["trim"].as_bool().unwrap(),
                light: p["light"].as_bool().unwrap(),
                view: p["view"].as_bool().unwrap(),
            })
        },
    };
    let e = EngineCtl {
        throttle: f64_of(&c["throttle"]),
        starter: c["starter"].as_bool().unwrap(),
        starter_v: f64_of(&c["starterV"]),
        fuel: c["fuel"].as_bool().unwrap(),
        gov: if c["gov"] == "EMER" { Gov::Emer } else { Gov::Auto },
        beep: f64_of(&c["beep"]),
        quick: c["quick"].as_bool().unwrap(),
    };
    Some((h, e))
}
fn snap_ctl(c: &Option<(HeliCtl, EngineCtl)>) -> Value {
    match c {
        None => Value::Null,
        Some((h, e)) => json!({
            "cx": h.cx, "cy": h.cy, "pedal": h.pedal, "coll": h.coll, "sas": h.sas, "fire": h.fire, "winch": h.winch, "rocket": h.rocket,
            "bomb": h.bomb, "hatX": h.hat_x, "hatY": h.hat_y, "source": h.source, "raw": [h.raw.0, h.raw.1, h.raw.2],
            "press": h.press.map(|p| json!({ "sas": p.sas, "trim": p.trim, "light": p.light, "view": p.view })),
            "throttle": e.throttle, "starter": e.starter, "starterV": e.starter_v, "fuel": e.fuel, "gov": e.gov.as_str(), "beep": e.beep,
            "quick": e.quick,
        }),
    }
}

/// The game and the avatar from a recorded state; the world's mutable state into `w`.
fn load(s: &Value, d: HeliDamage, w: &mut Rw) -> (HueyGame, Avatar) {
    let mut g = HueyGame::new(d, !s["sight"].is_null());
    g.h = load_h(&s["H"]);
    g.hi = load_hi(&s["HI"]);
    g.sy = load_s(&s["SY"]);
    load_d(&mut g.d, &s["D"]);
    let z = &s["Z"];
    let fac = f64s(&z["facing"]);
    let av = Avatar {
        pos: v3(&z["pos"]),
        vel: v3(&z["vel"]),
        facing: (fac[0], fac[1]),
        landed: z["landed"].as_bool().unwrap(),
    };
    let lean = f64s(&z["lean"]);
    let ao = f64s(&z["aimOff"]);
    let svc = &z["svc"];
    let ld = &z["lastDeath"];
    g.z = HueyZ {
        alive: z["alive"].as_bool().unwrap(),
        dead_t: f64_of(&z["deadT"]),
        handed_on: z["handedOn"].as_bool().unwrap(),
        lean: (lean[0], lean[1]),
        throttle: f64_of(&z["throttle"]),
        ctl: load_ctl(&z["ctl"]),
        aim_off: (ao[0], ao[1]),
        aim: v3(&z["aim"]),
        svc: if svc.is_null() {
            None
        } else {
            Some(Svc {
                name: svc["name"].as_str().unwrap().into(),
                deck: svc["deck"].as_bool().unwrap(),
                pad: svc["pad"].as_u64().map(|p| p as usize),
            })
        },
        fire_cd: f64_of(&z["fireCd"]),
        rk_cd: f64_of(&z["rkCd"]),
        bm_cd: f64_of(&z["bmCd"]),
        rk_side: f64_of(&z["rkSide"]),
        rearm_t: f64_of(&z["rearmT"]),
        refuelling: z["refuelling"].as_bool().unwrap(),
        unloaded: f64_of(&z["unloaded"]),
        last_death: if ld.is_null() {
            None
        } else {
            let p = f64s(&ld["pos"]);
            Some((ld["why"].as_str().unwrap().into(), [p[0], p[1], p[2]], f64_of(&ld["t"])))
        },
        pending_avatar: None,
    };
    let gg = &s["G"];
    g.g = HueyG {
        fuel: f64_of(&gg["fuel"]),
        cargo: f64_of(&gg["cargo"]),
        rockets: f64_of(&gg["rockets"]),
        bombs: f64_of(&gg["bombs"]),
        light: gg["light"].as_bool().unwrap(),
        heli_coll: opt(&gg["heliColl"]),
        heli_stowed: gg["heliStowed"].as_bool().unwrap(),
        adv_t: opt(&gg["advT"]),
    };
    let cm = &s["cm"];
    g.cm.flare = f64_of(&cm["flare"]);
    g.cm.chaff = f64_of(&cm["chaff"]);
    g.cm.queue = cm["queue"].as_array().unwrap().iter().map(|k| CmKind::parse(k.as_str().unwrap()).unwrap()).collect();
    g.cm.t = f64_of(&cm["t"]);
    g.cm.port = cm["port"].as_u64().unwrap() as usize;
    g.cm.last_t = f64_of(&cm["lastT"]);
    g.cm.last = CmKind::parse(cm["last"].as_str().unwrap());
    g.cm.armed = cm["armed"].as_bool().unwrap();
    g.cm.rearm_t = f64_of(&cm["rearmT"]);
    if !s["sight"].is_null() {
        let t = &s["sight"];
        g.sight = Some(Sight {
            deployed: t["deployed"].as_bool().unwrap(),
            k: f64_of(&t["k"]),
            lamp: t["lamp"].as_bool().unwrap(),
            bril: f64_of(&t["bril"]),
        });
    }
    let ww = &s["W"];
    w.res = f64_of(&ww["res"]);
    w.helm = ww["helm"].as_bool().unwrap();
    w.drop = [
        ww["drop"]["controlling"].as_bool().unwrap(),
        ww["drop"]["active"].as_bool().unwrap(),
        ww["drop"]["flying"].as_bool().unwrap(),
    ];
    w.ai_phase = ww["aiPhase"].as_str().unwrap().into();
    w.cockpit_cam = ww["cockpitCam"].as_bool().unwrap();
    w.chase_cam = ww["chaseCam"].as_bool().unwrap();
    w.big_map = ww["bigMap"].as_bool().unwrap();
    w.locked = ww["locked"].as_bool().unwrap();
    let hd = f64s(&ww["head"]);
    w.head = [hd[0], hd[1]];
    (g, av)
}

fn snap(g: &HueyGame, av: &Avatar, w: &Rw) -> Value {
    let z = &g.z;
    json!({
        "H": snap_h(&g.h), "HI": snap_hi(&g.hi), "SY": snap_s(&g.sy, &g.d), "D": snap_d(&g.d),
        "Z": {
            "pos": a3(av.pos), "vel": a3(av.vel), "facing": [av.facing.0, av.facing.1], "landed": av.landed, "lean": [z.lean.0, z.lean.1],
            "throttle": z.throttle, "ctl": snap_ctl(&z.ctl), "aimOff": [z.aim_off.0, z.aim_off.1], "aim": a3(z.aim), "alive": z.alive,
            "deadT": z.dead_t, "handedOn": z.handed_on,
            "svc": z.svc.as_ref().map(|s| json!({ "name": s.name, "deck": s.deck, "pad": s.pad })),
            "fireCd": z.fire_cd, "rkCd": z.rk_cd, "bmCd": z.bm_cd, "rkSide": z.rk_side, "rearmT": z.rearm_t, "refuelling": z.refuelling,
            "unloaded": z.unloaded,
            "lastDeath": z.last_death.as_ref().map(|(why, p, t)| json!({ "why": why, "pos": p.to_vec(), "t": t })),
        },
        "G": { "fuel": g.g.fuel, "cargo": g.g.cargo, "rockets": g.g.rockets, "bombs": g.g.bombs, "light": g.g.light,
               "heliColl": g.g.heli_coll, "heliStowed": g.g.heli_stowed, "advT": g.g.adv_t },
        "cm": { "flare": g.cm.flare, "chaff": g.cm.chaff, "queue": g.cm.queue.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
                "t": g.cm.t, "port": g.cm.port, "lastT": g.cm.last_t, "last": g.cm.last.map(|k| k.as_str()).unwrap_or(""),
                "armed": g.cm.armed, "rearmT": g.cm.rearm_t },
        "sight": g.sight.map(|s| json!({ "deployed": s.deployed, "k": s.k, "lamp": s.lamp, "bril": s.bril })),
        "W": { "res": w.res, "helm": w.helm, "drop": { "controlling": w.drop[0], "active": w.drop[1], "flying": w.drop[2] },
               "aiPhase": w.ai_phase, "cockpitCam": w.cockpit_cam, "chaseCam": w.chase_cam, "bigMap": w.big_map, "locked": w.locked,
               "head": w.head.to_vec() },
    })
}

fn views(g: &HueyGame, line: &Value, hover: Option<&str>) -> Value {
    let l = g.heli_look();
    let p = g.heli_panel(hover);
    let text = g.huey_line(
        f64_of(&line["ias"]),
        f64_of(&line["hdg"]),
        f64_of(&line["agl"]),
        line["sas"].as_bool().unwrap(),
        line["source"].as_str().unwrap(),
    );
    json!({
        "look": { "nr": l.nr, "tx": l.tx, "ty": l.ty, "cone": l.cone, "coll": l.coll, "ped": l.ped, "rockets": l.rockets, "light": l.light,
                  "aim": a3(l.aim), "firing": l.firing, "tailLost": l.tail_lost, "rotorHp": l.rotor_hp, "run": l.run, "n1": l.n1 },
        "panel": {
            "ias": p.ias, "alt": p.alt, "vsi": p.vsi, "pitch": p.pitch, "roll": p.roll, "hdg": p.hdg, "slip": p.slip, "turn": p.turn,
            "agl": p.agl, "landed": p.landed, "nr": p.nr, "n2": p.n2, "n1": p.n1, "torque": p.torque, "egt": p.egt, "engOilP": p.eng_oil_p,
            "engOilT": p.eng_oil_t, "xmsnOilP": p.xmsn_oil_p, "xmsnOilT": p.xmsn_oil_t, "fuelLb": p.fuel_lb, "fuelPct": p.fuel_pct,
            "volts": p.volts, "amps": p.amps, "ac": p.ac, "hydPsi": p.hyd_psi, "throttle": p.throttle, "cautions": p.cautions,
            "masterCaution": p.master_caution, "rpmWarn": p.rpm_warn, "fire": p.fire, "hover": p.hover, "avionics": p.avionics,
            "vrs": p.vrs, "stall": p.stall,
            "sw": { "bat": p.sw.bat, "gen": p.sw.generator, "inv": p.sw.inv, "engine": p.sw.engine, "gov": p.sw.gov.as_str(), "hyd": p.sw.hyd,
                    "trim": p.sw.trim, "light": p.sw.light, "sas": p.sw.sas, "lowrpm": p.sw.lowrpm, "starter": p.sw.starter },
            "ctl": { "cx": p.ctl.0, "cy": p.ctl.1, "pedal": p.ctl.2, "coll": p.ctl.3 },
        },
        "hint": g.huey_hint(),
        "line": { "ias": line["ias"], "hdg": line["hdg"], "agl": line["agl"], "sas": line["sas"], "source": line["source"], "text": text },
    })
}

fn frame_json(f: ngc_air::craft::Frame) -> Value {
    json!({ "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw })
}

#[test]
fn hueygame_golden() {
    let g = Golden::load("air/hueygame.json");
    let mut acc_u = Acc::new("updateHeli", Tol::DEFAULT);
    let mut acc_c = Acc::new("the other calls", Tol::DEFAULT);
    let mut acc_v = Acc::new("views (heliLook, heliPanel, hueyHint, hueyLine)", Tol::DEFAULT);
    let mut n_ops = std::collections::BTreeMap::<String, usize>::new();
    let host = HostInfo { active: Some("heli"), seat: 0 };
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let cfg = &c["input"];
        for (i, r) in c["calls"].as_array().unwrap().iter().enumerate() {
            let op = r["op"].as_str().unwrap();
            *n_ops.entry(op.to_string()).or_default() += 1;
            let dice: Rc<RefCell<VecDeque<f64>>> = Rc::new(RefCell::new(f64s(&r["draws"]).into()));
            let d2 = dice.clone();
            let dmg = HeliDamage::new(Rc::new(RefCell::new(move || {
                d2.borrow_mut().pop_front().expect("a die the JS did not draw")
            })));
            let mut w = Rw {
                f: &r["facts"],
                cfg,
                input: if r["input"].is_null() { HueyInput::default() } else { input_of(r) },
                dice: dice.clone(),
                tape: vec![],
                cm_tape: vec![],
                res: 0.0,
                helm: false,
                drop: [false; 3],
                ai_phase: String::new(),
                cockpit_cam: false,
                chase_cam: false,
                big_map: false,
                locked: false,
                head: [0.0; 2],
            };
            let (mut game, mut av) = load(&r["before"], dmg, &mut w);
            let a = &r["args"];
            let f = &r["facts"];
            let ret: Value = match op {
                "update" => {
                    game.update_heli(&mut w, f64_of(&a[0]), a[1].as_bool().unwrap(), &mut av);
                    Value::Null
                }
                "resetZarch" => {
                    let spot = if a[1].is_object() {
                        let s = &a[1];
                        Some(Spot { x: f64_of(&s["x"]), y: f64_of(&s["y"]), z: f64_of(&s["z"]), yaw: f64_of(&s["yaw"]) })
                    } else {
                        None
                    };
                    game.reset_zarch(&mut w, a[0].as_bool().unwrap(), spot, &mut av);
                    Value::Null
                }
                "hurtHeli" => {
                    game.hurt_heli(&mut w, f64_of(&a[0]), a[1].as_str().unwrap(), a[2].as_str());
                    Value::Null
                }
                "doSwitch" => {
                    game.do_switch(&mut w, a[0].as_str().unwrap());
                    Value::Null
                }
                "toggleEngine" => {
                    game.toggle_engine(&mut w);
                    Value::Null
                }
                "refuelAtBase" => {
                    game.refuel_at_base(&mut w);
                    Value::Null
                }
                "present" => json!(game.present(&w)),
                "frame" => frame_json(game.frame(&w).unwrap()),
                "canExit" => json!(game.can_exit(&w)),
                "exitSpots" => json!(game.exit_spots().into_iter().map(frame_json).collect::<Vec<_>>()),
                "bounds" => match game.bounds(&w) {
                    None => Value::Null,
                    Some(b) => json!(b
                        .iter()
                        .map(|x| json!({ "x": x.x, "z": x.z, "yaw": x.yaw, "hl": x.hl, "hw": x.hw, "y0": x.y0, "y1": x.y1 }))
                        .collect::<Vec<_>>()),
                },
                "pl" => {
                    let p = game.pl(&w);
                    json!({ "alive": p.alive, "landed": p.landed, "inCave": p.in_cave, "hitR": p.hit_r, "sight": p.sight })
                }
                "enter" => {
                    let ok = game.enter(&mut w, host, a[0].as_u64().unwrap() as usize, From::parse(a[1].as_str().unwrap())).unwrap();
                    // the host's avatar(Z) after the call: the write the JS made inside enter
                    game.avatar(&w, &mut av);
                    json!(ok)
                }
                "exit" => {
                    game.exit(&mut w, host, None).unwrap();
                    Value::Null
                }
                "hurt" => {
                    game.hurt(&mut w, host, f64_of(&a[0]), a[1].as_str().unwrap(), None);
                    Value::Null
                }
                "silence" => {
                    silence(&mut w);
                    Value::Null
                }
                "pickSwitch" => {
                    let craft = f["craft"].as_str().unwrap();
                    let active = !f["activeNone"].as_bool().unwrap();
                    let ck = switch_cockpit(
                        f["dropCockpitView"].as_bool().unwrap(),
                        craft,
                        f["armCk"].as_bool().unwrap(),
                        active && f["craftSwitches"].as_bool().unwrap(),
                    );
                    let visible = if ck == SwitchCockpit::Heli { f["inside"].as_bool().unwrap() } else { f["ckVisible"].as_bool().unwrap() };
                    let hits = f["hits"].as_array().unwrap();
                    let first = hits.first().map(|h| (f64_of(&h[0]), h[1].as_str().unwrap()));
                    json!(pick_switch(ck, visible, first))
                }
                "operateSwitch" => {
                    let id = a[0].as_str().unwrap();
                    let alt = a[1].as_bool().unwrap();
                    let active = !f["activeNone"].as_bool().unwrap();
                    let route = operate_switch_route(
                        f["dropCockpitView"].as_bool().unwrap(),
                        f["craft"].as_str().unwrap(),
                        f["armCk"].as_bool().unwrap(),
                        active && f["craftClick"].as_bool().unwrap(),
                    );
                    // the program's routes: what the JS calls
                    match route {
                        SwitchRoute::Drop => w.tape.push(json!(["drop.clickSwitch", id, alt])),
                        SwitchRoute::Jet => w.tape.push(json!(["JP.click", id])),
                        SwitchRoute::Tomcat => w.tape.push(json!(["tomcatC.click", id])),
                        SwitchRoute::Armour | SwitchRoute::Craft => w.tape.push(json!(["active.click", id])),
                        SwitchRoute::Heli => {}
                    }
                    game.operate_switch(&mut w, id, route);
                    Value::Null
                }
                o => panic!("op {o}"),
            };
            let acc = if op == "update" { &mut acc_u } else { &mut acc_c };
            let at = format!("{name}[{i}] {op}");
            acc.json(&ret, &r["ret"], &format!("{at} answer"));
            let mut tape = std::mem::take(&mut w.tape);
            tape.append(&mut w.cm_tape);
            acc.json(&Value::Array(tape), &r["tape"], &format!("{at} tape"));
            acc.json(&snap(&game, &av, &w), &r["after"], &format!("{at} after"));
            acc.eq(dice.borrow().len(), 0, || format!("{at}: dice left over"));
            if !r["views"].is_null() {
                let mut w2 = Rw { f: &r["facts"], cfg, ..w };
                let dmg = HeliDamage::new(Rc::new(RefCell::new(|| 0.5)));
                let (g2, _) = load(&r["after"], dmg, &mut w2);
                acc_v.json(
                    &views(&g2, &r["views"]["line"], r["views"]["panel"]["hover"].as_str()),
                    &r["views"],
                    &format!("{at} views"),
                );
            }
        }
    }
    println!("hueygame: {n_ops:?}");
    let ok = [acc_u.report(), acc_c.report(), acc_v.report()];
    assert!(ok.iter().all(|x| *x));
}

/// pickSwitch's 2.5 m and the routes, at the corners.
#[test]
fn switch_rules() {
    assert_eq!(pick_switch(SwitchCockpit::Heli, true, Some((2.4999, "inv"))), Some("inv".into()));
    assert_eq!(pick_switch(SwitchCockpit::Heli, true, Some((2.5, "inv"))), None);
    assert_eq!(pick_switch(SwitchCockpit::Heli, false, Some((1.0, "inv"))), None);
    assert_eq!(pick_switch(SwitchCockpit::None, true, Some((1.0, "inv"))), None);
    assert_eq!(operate_switch_route(false, "heli", true, true), SwitchRoute::Armour);
    assert_eq!(operate_switch_route(false, "heli", false, true), SwitchRoute::Heli);
}
