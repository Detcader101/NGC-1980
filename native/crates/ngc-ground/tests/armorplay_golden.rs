#![recursion_limit = "512"]
//! armorcraft.js against the JS: native/golden/ground/armorplay.json.gz (exporter: tools/golden/ground/armorplay.mjs).
//! Every record is ONE call from outside (a frame = `update` + `camera` + `hud`; idle + afterWar; enter, exit,
//! setSeat, key, click, look, spawnAt, canExit, exitSpots, hurt, order) from the recorded JS state of the craft (the
//! track sim, the vehicle, the armour model's dice, the AI driver, the rounds in flight, the platform rider, `D`, `IN`)
//! on armorgamebench's stub island with the carrier where the record puts her. Host calls compared in order, the dice
//! replayed. `cargo test -p ngc-ground --test armorplay_golden -- --nocapture` prints the bit-identical shares.

mod common;

use common::armor::{load_track, name, track_json};
use common::tankstate::{load_m60, load_m113, m60_json, m113_json};
use common::{apply_negz, compare_tree, replay};
use ngc_core::jsmath;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::armor::armordriver::Jam;
use ngc_ground::armor::armorgunnery::{GShot, GStats};
use ngc_ground::armor::armorworld::*;
use ngc_ground::armor::ballistics::{Round, Shot, round};
use ngc_ground::play::armorplay::*;
use ngc_ground::play::wheeledplay::PadIn;
use ngc_ground::root::ground::GBox;
use ngc_ground::root::platform::{Carried, Loc, ShipFrame};
use ngc_world::layout::Item;
use serde_json::json;

const SELF_ID: u64 = 101;

fn island_h(x: f64, z: f64) -> f64 {
    let r = jsmath::hypot2(x, z);
    26.0 * jsmath::max(-0.6, 1.0 - jsmath::pow(r / 300.0, 2.0)) + 2.0 * jsmath::sin(x * 0.02) * jsmath::cos(z * 0.017)
}

// ------------------------------------------------------------------------------------------------ the host
/// armorgamebench's stub island (tests/armorgamebench.rs `Isl`), the stub war, the recorded host calls.
struct Isle {
    ship: ShipFrame,
    hooks: Vec<Value>,
    active: bool,
    hover: Option<String>,
    cam: [f64; 3],
}
impl Isle {
    fn deck(&self, x: f64, z: f64) -> f64 {
        let s = &self.ship;
        let dx = x - s.p.x;
        let dz = z - s.p.z;
        let c = jsmath::cos(s.yaw);
        let sn = jsmath::sin(s.yaw);
        let lx = dx * c - dz * sn;
        let lz = dx * sn + dz * c;
        if lx.abs() < 15.0 && lz.abs() < 60.0 { s.p.y + 12.0 } else { -1e9 }
    }
    fn rec(&mut self, v: Value) {
        self.hooks.push(v);
    }
}
impl ArmorHost for Isle {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        island_h(x, z)
    }
    fn ships(&mut self) -> Vec<ArmShip> {
        vec![ArmShip { id: 1, l: Some(120.0), frame: self.ship }]
    }
    fn has_deck_y(&self) -> bool {
        true
    }
    fn deck_y(&mut self, x: f64, z: f64) -> f64 {
        self.deck(x, z)
    }
    fn has_ship_at(&self) -> bool {
        true
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        if self.deck(x, z) > -1e8 { Some(1) } else { None }
    }
    fn ship_frame(&self, _id: u64) -> ShipFrame {
        self.ship
    }
    fn has_road_at(&self) -> bool {
        true
    }
    fn road_at(&mut self, x: f64, z: f64) -> Option<ArmRoad> {
        if (z - 100.0).abs() < 3.0 && x > 0.0 && x < 200.0 {
            Some(ArmRoad { surface: "tarmac", bridge: false, y: island_h(x, z) })
        } else {
            None
        }
    }
    fn items(&mut self) -> Vec<Item> {
        vec![Item::new("house", -40.0, 120.0).n("yaw", 0.3).n("w", 8.0).n("d", 6.0).n("h", 6.0)]
    }
    fn structs(&mut self) -> Option<Vec<ArmStruct>> {
        Some(Vec::new())
    }
    fn bounds(&mut self, _skip: Option<u64>) -> Option<Vec<GBox>> {
        Some(Vec::new())
    }
    fn on_fell(&mut self, _src: Option<u64>, _idx: usize, dir_x: f64, dir_z: f64) {
        self.rec(json!(["fell", dir_x, dir_z]));
    }
}
impl ngc_ground::armor::armorgunnery::GunneryWorld for Isle {
    type Hit = ();
    fn hit_test(&mut self, _x: f64, _y: f64, _z: f64, _side: u8, _rad: f64) -> Option<()> {
        None
    }
    fn hit_dead(&self, _t: &()) -> (bool, bool) {
        (false, false)
    }
    fn damage(&mut self, _t: &(), _dmg: f64, _side: u8) {}
    fn hit_name(&self, _t: &()) -> String {
        String::new()
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8) {
        self.rec(json!(["blast", [x, y, z], r, dmg, side]));
    }
    fn ground(&mut self, x: f64, z: f64) -> f64 {
        island_h(x, z)
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        island_h(x, z) < 0.0
    }
    fn impact(&mut self, x: f64, y: f64, z: f64, w: &'static str) {
        self.rec(json!(["impact", [x, y, z], w]));
    }
}
impl ArmorPlayHost for Isle {
    fn say(&mut self, text: &str, secs: f64) {
        self.rec(json!(["say", text, secs]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.rec(json!(["feed", text, kind]));
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn crew_hit(&mut self, amount: f64, why: &str, at: Option<[f64; 3]>) {
        self.rec(json!(["crewHit", amount, why, at]));
    }
    fn crew_killed(&mut self, why: &str) {
        self.rec(json!(["crewKilled", why]));
    }
    fn unit_lost(&mut self, why: &str, me: bool) {
        self.rec(json!(["unitLost", why, me]));
    }
    fn bail_later(&mut self) {
        self.rec(json!(["setTimeout", 600]));
    }
    fn cam_pos(&self) -> Option<[f64; 3]> {
        Some(self.cam)
    }
    fn hover(&self) -> Option<String> {
        self.hover.clone()
    }
    fn wreck_fx(&mut self, p: [f64; 3], big: bool) {
        self.rec(json!(["wreck", p, big]));
    }
    fn thump(&mut self, v: Option<f64>) {
        self.rec(json!(["thump", v.unwrap_or(0.6)]));
    }
    fn flash(&mut self, p: [f64; 3]) {
        self.rec(json!(["flash", p]));
    }
    fn add_shake(&mut self, v: f64) {
        self.rec(json!(["shake", v]));
    }
    fn hit_fx(&mut self, p: [f64; 3]) {
        self.rec(json!(["impact", p, "metal"]));
    }
    fn plat_label(&self, _id: u64) -> String {
        "ALBATROSS DECK".into()
    }
}
fn world() -> ArmorWorld {
    let trees = [
        ArmTree { x: 40.0, z: -60.0, y: island_h(40.0, -60.0), r: 0.9 * 0.8 },
        ArmTree { x: 60.0, z: -60.0, y: island_h(60.0, -60.0), r: 0.9 * 2.6 },
    ];
    ArmorWorld::new(&[[0.0, 0.0, 20.0]], &[[-150.0, 0.0, 9.0]], &trees, None, None)
}

// ------------------------------------------------------------------------------------------------ state in and out
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn num(v: &Value) -> f64 {
    match v {
        Value::String(s) if s == "inf" => f64::INFINITY,
        Value::Null => f64::NAN,
        _ => f64_of(v),
    }
}
fn jn(x: f64) -> Value {
    if x.is_nan() {
        Value::Null
    } else if x == f64::INFINITY {
        Value::from("inf")
    } else {
        Value::from(x)
    }
}
fn hatches_of(v: &Value) -> Hatches {
    Hatches {
        driver: f64_of(&v["driver"]),
        loader: f64_of(&v["loader"]),
        cupola: f64_of(&v["cupola"]),
        cargo: f64_of(&v["cargo"]),
    }
}
fn hatches_json(h: &Hatches) -> Value {
    json!({ "driver": h.driver, "loader": h.loader, "cupola": h.cupola, "cargo": h.cargo })
}
fn armin_of(v: &Value) -> ArmIn {
    let s = |k: &str| name(v[k].as_str().unwrap());
    ArmIn {
        master: b(&v["master"]),
        throttle: f64_of(&v["throttle"]),
        brake: f64_of(&v["brake"]),
        steer: f64_of(&v["steer"]),
        range: s("range"),
        park: b(&v["park"]),
        starter: b(&v["starter"]),
        fuel_on: b(&v["fuelOn"]),
        trav: f64_of(&v["trav"]),
        elev: f64_of(&v["elev"]),
        fire: b(&v["fire"]),
        coax: b(&v["coax"]),
        lase: b(&v["lase"]),
        dump: b(&v["dump"]),
        ammo: s("ammo"),
        stab: b(&v["stab"]),
        power: b(&v["power"]),
        sight: s("sight"),
        tts_mag: f64_of(&v["ttsMag"]),
        tts_polarity: s("ttsPolarity"),
        cup_trav: f64_of(&v["cupTrav"]),
        cup_elev: f64_of(&v["cupElev"]),
        fire50: b(&v["fire50"]),
        extinguish: b(&v["extinguish"]),
        mg_trav: f64_of(&v["mgTrav"]),
        mg_elev: f64_of(&v["mgElev"]),
        ramp: b(&v["ramp"]),
        vane: b(&v["vane"]),
        pumps: b(&v["pumps"]),
        autoload: v["autoload"].as_bool(),
    }
}
fn armin_json(i: &ArmIn) -> Value {
    json!({ "master": i.master, "throttle": i.throttle, "brake": i.brake, "steer": i.steer, "range": i.range, "park": i.park, "starter": i.starter,
        "fuelOn": i.fuel_on, "trav": i.trav, "elev": i.elev, "fire": i.fire, "coax": i.coax, "lase": i.lase, "dump": i.dump, "ammo": i.ammo, "stab": i.stab,
        "power": i.power, "sight": i.sight, "ttsMag": i.tts_mag, "ttsPolarity": i.tts_polarity, "cupTrav": i.cup_trav, "cupElev": i.cup_elev,
        "fire50": i.fire50, "extinguish": i.extinguish, "mgTrav": i.mg_trav, "mgElev": i.mg_elev, "ramp": i.ramp, "vane": i.vane, "pumps": i.pumps,
        "autoload": i.autoload })
}
fn rand_after(seed: u32, n: u64) -> Mulberry32 {
    let mut r = Mulberry32::new(seed);
    for _ in 0..n {
        r.next_f64();
    }
    r
}
fn shot_of(s: &Value) -> GShot {
    let r: Round = round(s["round"].as_str().unwrap());
    let v3 = |x: &Value| {
        let a = f64s(x);
        [a[0], a[1], a[2]]
    };
    GShot {
        s: Shot {
            round: r,
            p: v3(&s["p"]),
            v: v3(&s["v"]),
            t: f64_of(&s["t"]),
            dist: f64_of(&s["dist"]),
            prev: v3(&s["prev"]),
        },
        weapon: s["weapon"].as_str().unwrap().into(),
        side: s["side"].as_u64().unwrap() as u8,
        origin: v3(&s["origin"]),
        aim_r: f64_of(&s["aimR"]),
        tracer: b(&s["tracer"]),
        big: b(&s["big"]),
        hit_at: if s["hitAt"].is_null() { None } else { Some(v3(&s["hitAt"])) },
    }
}
fn shot_json(s: &GShot) -> Value {
    json!({ "round": s.s.round.id, "p": s.s.p, "v": s.s.v, "t": s.s.t, "dist": s.s.dist, "prev": s.s.prev, "weapon": s.weapon, "side": s.side,
        "origin": s.origin, "aimR": s.aim_r, "tracer": s.tracer, "big": s.big, "hitAt": s.hit_at })
}

/// The craft from a recorded state (armorplay.mjs `snap`).
fn load_play(ty: &str, s: &Value, rnd: ngc_ground::wheeled::vehiclefm::Rnd) -> ArmorPlay {
    let mut d = ArmorPlay::new(ty, ty, SELF_ID, rnd);
    let veh = if ty == "m60" { "m60" } else { "m113" };
    let fm = load_track(veh, f64_of(&s["fm"]["h"]), &s["fm"]);
    let vs = &s["v"];
    let n = vs["randN"].as_u64().unwrap();
    match &mut d.v {
        Veh::M60(v) => {
            v.fm = fm;
            load_m60(v, vs);
            v.armor.rand = rand_after(7, n);
        }
        Veh::M113(v) => {
            v.fm = fm;
            load_m113(v, vs);
            v.armor.rand = rand_after(11, n);
        }
    }
    // the AI driver
    let r = &s["drv"];
    let dr = &mut d.driver;
    dr.state = name(r["state"].as_str().unwrap());
    dr.i = f64_of(&r["i"]) as usize;
    dr.speed = num(&r["speed"]);
    dr.arrive = num(&r["arrive"]);
    dr.loop_ = b(&r["loop"]);
    dr.dist = num(&r["dist"]);
    dr.err = num(&r["err"]);
    dr.ve = num(&r["ve"]);
    dr.stuck_t = num(&r["stuckT"]);
    dr.back_t = num(&r["backT"]);
    dr.tries = num(&r["tries"]);
    dr.rev = num(&r["rev"]);
    dr.off = num(&r["off"]);
    dr.jams = num(&r["jams"]);
    dr.halt = b(&r["halt"]);
    dr.prog_t = num(&r["progT"]);
    dr.best = num(&r["best"]);
    dr.low = r["low"].as_bool();
    dr.jam_togo = r["jamTogo"].as_f64();
    dr.back_d = num(&r["backD"]);
    dr.back_steer = num(&r["backSteer"]);
    dr.avoiding = r["avoiding"].as_str().map(String::from);
    dr.avoid_t = num(&r["avoidT"]);
    dr.route = r["route"].as_array().map(|a| a.iter().map(|p| [f64_of(&p[0]), f64_of(&p[1])]).collect());
    dr.jam = if r["jam"].is_null() {
        None
    } else {
        let j = &r["jam"];
        Some(Jam {
            id: j["id"].as_str().unwrap().into(),
            x: num(&j["x"]),
            z: num(&j["z"]),
            r: num(&j["r"]),
            side: num(&j["side"]),
            t: num(&j["t"]),
            d: num(&j["d"]),
        })
    };
    dr.back_from =
        if r["backFrom"].is_null() { None } else { Some([f64_of(&r["backFrom"][0]), f64_of(&r["backFrom"][1])]) };
    if !r["revFrom"].is_null() {
        let a = f64s(&r["revFrom"]);
        dr.rev_from = [a[0], a[1], a[2]];
    }
    let di = &r["inp"];
    dr.inp.throttle = f64_of(&di["throttle"]);
    dr.inp.brake = f64_of(&di["brake"]);
    dr.inp.steer = f64_of(&di["steer"]);
    dr.inp.range = name(di["range"].as_str().unwrap());
    dr.inp.park = b(&di["park"]);
    // the rounds in flight
    d.gunnery.shots = s["gn"]["shots"].as_array().unwrap().iter().map(shot_of).collect();
    let st = &s["gn"]["stats"];
    d.gunnery.stats = GStats {
        shots: st["shots"].as_u64().unwrap(),
        hits: st["hits"].as_u64().unwrap(),
        kills: st["kills"].as_u64().unwrap(),
        last: st["last"].as_str().map(String::from),
    };
    // D
    d.seat = s["seat"].as_u64().unwrap() as usize;
    d.exists = b(&s["exists"]);
    d.dead = b(&s["dead"]);
    d.view = if s["view"] == "chase" { "chase" } else { "eye" };
    d.station = b(&s["station"]);
    d.head = [f64_of(&s["head"][0]), f64_of(&s["head"][1])];
    d.orbit = [f64_of(&s["orbit"][0]), f64_of(&s["orbit"][1])];
    d.aim = [f64_of(&s["aim"][0]), f64_of(&s["aim"][1])];
    d.aim_set = b(&s["aimSet"]);
    d.aim_range = s["aimRange"].as_f64();
    d.hatch = hatches_of(&s["hatch"]);
    d.hatch_want = hatches_of(&s["hatchWant"]);
    d.contact_t = f64_of(&s["contactT"]);
    d.binos = b(&s["binos"]);
    d.want_run = b(&s["wantRun"]);
    let p = &s["proc"];
    d.proc = Proc {
        t: f64_of(&p["t"]),
        pw: f64_of(&p["pw"]),
        off: f64_of(&p["off"]),
        calls: p["calls"].as_array().unwrap().iter().map(|c| name(c.as_str().unwrap())).collect(),
    };
    d.asleep = b(&s["asleep"]);
    d.still = f64_of(&s["still"]);
    d.unattended = f64_of(&s["unattended"]);
    d.low_range = b(&s["lowRange"]);
    d.crank = f64_of(&s["crank"]);
    d.wreck_t = f64_of(&s["wreckT"]);
    d.sunk_t = f64_of(&s["sunkT"]);
    d.why = s["why"].as_str().unwrap().into();
    d.fire_tap = b(&s["fireTap"]);
    d.trig_was = b(&s["trigWas"]);
    d.load_req = b(&s["loadReq"]);
    d.slew_az = s["slewAz"].as_f64();
    d.travel_lock = b(&s["travelLock"]);
    d.rest_t = f64_of(&s["restT"]);
    d.rest_off = f64_of(&s["restOff"]);
    d.chase_p = if s["chase"].is_null() {
        None
    } else {
        let c = f64s(&s["chase"]);
        Some(Vector3::new(c[0], c[1], c[2]))
    };
    d.burning = b(&s["burning"]);
    d.rep_said = b(&s["repSaid"]);
    d.inp = armin_of(&s["IN"]);
    let st = &s["st"];
    d.st.plat = st["plat"].as_u64();
    d.st.loc = if st["loc"].is_null() {
        None
    } else {
        let l = &st["loc"];
        Some(Loc {
            x: f64_of(&l[0]),
            y: f64_of(&l[1]),
            z: f64_of(&l[2]),
            wx: f64_of(&l[3]),
            wy: f64_of(&l[4]),
            wz: f64_of(&l[5]),
            syaw: f64_of(&l[6]),
            ly: l[7].as_f64(),
        })
    };
    d.st.carried = if st["carried"].is_null() {
        None
    } else {
        let c = f64s(&st["carried"]);
        Some(Carried { dx: c[0], dy: c[1], dz: c[2], dyaw: c[3] })
    };
    d.env.near_ship = b(&s["env"]["nearShip"]);
    d.env.near_plat = b(&s["env"]["nearPlat"]);
    d.env.near_bridge = b(&s["env"]["nearBridge"]);
    d.thr_last = s["thrLast"].as_f64();
    d.hw_thr = b(&s["hwThr"]);
    d.pad_prev = s["padPrev"].as_array().unwrap().iter().map(b).collect();
    d.inside_cam = b(&s["insideCam"]);
    d
}

/// The craft's state in the exporter's `snap` shape; `rand_n`: the armour dice count the JS gives (checked apart).
fn snap(d: &ArmorPlay) -> Value {
    let (vj, fm) = match &d.v {
        Veh::M60(v) => (m60_json(v), &v.fm),
        Veh::M113(v) => (m113_json(v), &v.fm),
    };
    let mut fmj = track_json(fm);
    fmj["h"] = json!(fm.h);
    let r = &d.driver;
    let drv = json!({
        "state": r.state, "i": r.i, "speed": jn(r.speed), "arrive": jn(r.arrive), "loop": r.loop_, "dist": jn(r.dist), "err": jn(r.err), "ve": jn(r.ve),
        "stuckT": jn(r.stuck_t), "backT": jn(r.back_t), "tries": jn(r.tries), "rev": jn(r.rev), "off": jn(r.off), "jams": jn(r.jams), "halt": r.halt,
        "progT": jn(r.prog_t), "best": jn(r.best), "low": r.low, "jamTogo": r.jam_togo, "backD": jn(r.back_d), "backSteer": jn(r.back_steer),
        "avoiding": r.avoiding, "avoidT": jn(r.avoid_t), "route": r.route,
        "jam": r.jam.as_ref().map(|j| json!({ "id": j.id, "x": j.x, "z": j.z, "r": j.r, "side": j.side, "t": j.t, "d": j.d })),
        "backFrom": r.back_from,
        "inp": { "throttle": r.inp.throttle, "brake": r.inp.brake, "steer": r.inp.steer, "range": r.inp.range, "park": r.inp.park },
    });
    let mut calls = d.proc.calls.clone();
    calls.sort();
    let st = &d.st;
    json!({
        "fm": fmj, "v": vj, "drv": drv,
        "gn": { "shots": d.gunnery.shots.iter().map(shot_json).collect::<Vec<_>>(),
                "stats": { "shots": d.gunnery.stats.shots, "hits": d.gunnery.stats.hits, "kills": d.gunnery.stats.kills, "last": d.gunnery.stats.last } },
        "seat": d.seat, "exists": d.exists, "dead": d.dead, "view": d.view, "station": d.station, "head": d.head, "orbit": d.orbit, "aim": d.aim,
        "aimSet": d.aim_set, "aimRange": d.aim_range, "hatch": hatches_json(&d.hatch), "hatchWant": hatches_json(&d.hatch_want), "contactT": d.contact_t,
        "binos": d.binos, "wantRun": d.want_run, "proc": { "t": d.proc.t, "pw": d.proc.pw, "off": d.proc.off, "calls": calls }, "asleep": d.asleep,
        "still": d.still, "unattended": d.unattended, "lowRange": d.low_range, "crank": d.crank, "wreckT": d.wreck_t, "sunkT": d.sunk_t, "why": d.why,
        "fireTap": d.fire_tap, "trigWas": d.trig_was, "loadReq": d.load_req, "slewAz": d.slew_az, "travelLock": d.travel_lock, "restT": d.rest_t,
        "restOff": d.rest_off, "chase": d.chase_p.map(|c| json!([c.x, c.y, c.z])), "burning": d.burning, "repSaid": d.rep_said,
        "IN": armin_json(&d.inp),
        "st": { "plat": st.plat, "loc": st.loc.map(|l| json!([l.x, l.y, l.z, l.wx, l.wy, l.wz, l.syaw, l.ly])),
                "carried": st.carried.map(|k| json!([k.dx, k.dy, k.dz, k.dyaw])) },
        "env": { "nearShip": d.env.near_ship, "nearPlat": d.env.near_plat, "nearBridge": d.env.near_bridge },
        "thrLast": d.thr_last, "hwThr": d.hw_thr, "padPrev": d.pad_prev, "insideCam": d.inside_cam,
    })
}

fn input_of(a: &Value, inn: &Value) -> ArmorInput {
    let keys: Vec<String> = inn["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
    let pad = if b(&a["keyboardOnly"]) || a["pad"].is_null() {
        None
    } else {
        let p = &a["pad"];
        Some(PadIn {
            axes: f64s(&p["axes"]),
            buttons: p["buttons"].as_array().unwrap().iter().map(|x| (b(&x[0]), f64_of(&x[1]))).collect(),
            xr: b(&p["xr"]),
        })
    };
    let st = &inn["ctl"];
    let hotas = if st.is_null() {
        None
    } else {
        Some(ArmHotas {
            source: st["source"].as_str().unwrap_or("").into(),
            stick: if st["stick"].is_null() { None } else { Some([f64_of(&st["stick"][0]), f64_of(&st["stick"][1])]) },
            has_pedals: b(&st["hasPedals"]),
            rudder: f64_of(&st["rudder"]),
            throttle: st["throttle"].as_f64(),
            brake_l: f64_of(&st["brakeL"]),
            brake_r: f64_of(&st["brakeR"]),
            fire: b(&st["fire"]),
            pickle: b(&st["pickle"]),
            missile: b(&st["missile"]),
        })
    };
    ArmorInput { keys, pad, fire: b(&a["fire"]), hotas, hw_on: true }
}
fn hud_json(h: &ArmorHud) -> Value {
    json!({ "line": h.line, "hint": h.hint, "weap": h.weap, "fuel": jn(h.fuel), "fuelLabel": h.fuel_label })
}
fn fold(total: &mut Acc, part: Acc, log: &mut Vec<String>) {
    total.n += part.n;
    total.exact += part.exact;
    total.bad += part.bad;
    if part.worst > total.worst || part.worst.is_nan() {
        total.worst = part.worst;
        total.worst_at = part.worst_at;
    }
    for m in part.mismatch {
        if total.mismatch.len() < 12 {
            total.mismatch.push(m.clone());
        }
        log.push(m);
    }
}

#[test]
fn armorplay_golden() {
    let g = Golden::load("ground/armorplay.json");
    let mut acc = Acc::new("armorcraft.js: the craft's state after one call", Tol::DEFAULT);
    let mut ret = Acc::new("armorcraft.js: returns (camera, HUD, keys, exit spots)", Tol::DEFAULT);
    let mut hk = Acc::new("armorcraft.js: host calls, dice, the armour's dice", Tol::DEFAULT);
    // the power control handles' commands (IN.trav / elev, the cupola's, the M113's .50): `handle(aim - cur)` of an aim
    // error that is the difference of two nearly equal angles; a last-bit difference of Math.sin / Math.cos in
    // m60a3.js turretDir (libm against V8's) moves `cur` by an ulp, and with the error at ~1e-9 rad the cancellation
    // makes that ~1e-7 relative, |r|^(1 / 1.6) keeps most of it (findings/native-ground.md, third pass: traced at
    // m60#345). Reported on their own line; only the traced records may differ, and the turret's state after the same
    // step is inside 1e-9 everywhere.
    let mut lay = Acc::new(
        "armorcraft.js: the handles' commands (IN.trav / elev, cupTrav / cupElev, mgTrav / mgElev)",
        Tol::DEFAULT,
    );
    let mut log = Vec::new();
    let mut n = 0;
    for c in g.cases() {
        let name_c = c["name"].as_str().unwrap();
        let ty = c["input"]["type"].as_str().unwrap();
        let mut aw = world();
        let mut h = Isle {
            ship: ShipFrame { p: Vector3::new(0.0, 0.0, 900.0), yaw: 0.0, att: None },
            hooks: Vec::new(),
            active: false,
            hover: None,
            cam: [0.0; 3],
        };
        {
            let d = ArmorPlay::new(ty, ty, SELF_ID, ngc_ground::wheeled::vehiclefm::seeded_rnd(1));
            let got: Vec<Value> = d
                .seats
                .iter()
                .map(|s| json!({ "id": s.id, "label": s.label, "role": s.role, "crew": s.crew, "door": s.door, "exit": s.exit, "hatch": s.hatch, "troop": s.troop }))
                .collect();
            acc.json(&Value::Array(got), &c["input"]["seats"], &format!("{name_c}.seats"));
        }
        let mut prev: Option<Value> = None;
        for (k, rec) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut r = rec.clone();
            let at = format!("{name_c}#{k} {}", r["fn"].as_str().unwrap());
            let before = match (&prev, r.get("before")) {
                (_, Some(bv)) => {
                    let mut bv = bv.clone();
                    apply_negz(&mut bv, &r["negzB"]);
                    bv
                }
                (Some(p), None) => p.clone(),
                (None, None) => panic!("{at}: no state to start from"),
            };
            let nz = r["negz"].clone();
            apply_negz(&mut r["after"], &nz);
            prev = Some(r["after"].clone());
            let inn = &r["in"];
            let a = &r["args"];
            let sh = f64s(&inn["ship"]);
            h.ship.p = Vector3::new(sh[0], sh[1], sh[2]);
            h.ship.yaw = sh[3];
            h.hooks.clear();
            h.active = b(&inn["active"]);
            h.hover = inn["hover"].as_str().map(String::from);
            let cp = f64s(&inn["cam"]);
            h.cam = [cp[0], cp[1], cp[2]];
            let (rnd, rep) = replay(f64s(&r["draws"]));
            let rr = rnd.clone();
            let mut dice = move || (rr.borrow_mut())();
            let mut d = load_play(ty, &before, rnd.clone());
            let mut cx = ArmCtx { aw: &mut aw };
            let got_ret: Value = match r["fn"].as_str().unwrap() {
                "frame" => {
                    let dt = f64_of(&a["dt"]);
                    let i = input_of(&a["input"], inn);
                    d.update(&mut cx, &mut h, dt, &i, &mut dice);
                    let active = h.active;
                    let cam = d.camera(&mut cx, &mut h, dt, b(&a["locked"]), &mut dice);
                    let hud = d.hud(&h, active);
                    json!({ "cam": { "pos": [cam.pos.x, cam.pos.y, cam.pos.z], "q": [cam.quat.x, cam.quat.y, cam.quat.z, cam.quat.w] },
                            "hud": hud_json(&hud), "fov": d.fov(active, 70.0) })
                }
                "idle" => {
                    let dt = f64_of(&a["dt"]);
                    d.idle(&mut cx, &mut h, dt, &mut dice);
                    d.after_war(&mut cx, &mut h);
                    Value::Null
                }
                "key" => json!(d.key(&mut h, a["code"].as_str().unwrap())),
                "click" => {
                    d.click(&mut h, a["id"].as_str().unwrap());
                    Value::Null
                }
                "look" => {
                    d.look(f64_of(&a["dx"]), f64_of(&a["dy"]));
                    Value::Null
                }
                "enter" => json!(d.enter(&mut h, a["seat"].as_u64().unwrap() as usize)),
                "exit" => {
                    d.exit();
                    Value::Null
                }
                "setSeat" => json!(d.set_seat(a["i"].as_u64().unwrap() as usize)),
                "canExit" => json!(d.can_exit()),
                "exitSpots" => Value::Array(
                    d.exit_spots().iter().map(|s| json!({ "x": s[0], "y": s[1], "z": s[2], "yaw": s[3] })).collect(),
                ),
                "hurt" => {
                    let o3 = |x: &Value| {
                        if x.is_null() {
                            None
                        } else {
                            let v = f64s(x);
                            Some([v[0], v[1], v[2]])
                        }
                    };
                    d.hurt(
                        &mut h,
                        f64_of(&a["amount"]),
                        a["why"].as_str().unwrap(),
                        o3(&a["at"]),
                        o3(&a["dir"]),
                        &mut dice,
                    );
                    Value::Null
                }
                "order" => {
                    let pts: Vec<[f64; 2]> =
                        a["pts"].as_array().unwrap().iter().map(|p| [f64_of(&p[0]), f64_of(&p[1])]).collect();
                    d.order(pts, a["speed"].as_f64(), None, false);
                    Value::Null
                }
                "spawnAt" => {
                    d.spawn_at(
                        &mut cx,
                        &mut h,
                        f64_of(&a["x"]),
                        f64_of(&a["z"]),
                        f64_of(&a["yaw"]),
                        b(&a["hot"]),
                        rnd.clone(),
                    );
                    Value::Null
                }
                f => panic!("{at}: {f}"),
            };
            let got = snap(&d);
            let mut a1 = Acc::new("", Tol::DEFAULT);
            let mut want = r["after"].clone();
            let rand_n = want["v"].as_object_mut().unwrap().remove("randN").unwrap().as_u64().unwrap();
            // `revFrom` is undefined in the JS until the driver first reverses (the port keeps a zero point there)
            want["drv"].as_object_mut().unwrap().remove("revFrom");
            for k in ["trav", "elev", "cupTrav", "cupElev", "mgTrav", "mgElev"] {
                let w = want["IN"].as_object_mut().unwrap().remove(k).unwrap();
                lay.val(got["IN"][k].as_f64().unwrap(), &w, || format!("{at}.IN.{k}"));
            }
            compare_tree(&mut a1, &got, &want, &at, &[]);
            fold(&mut acc, a1, &mut log);
            let mut a2 = Acc::new("", Tol::DEFAULT);
            compare_tree(&mut a2, &got_ret, &r["ret"], &format!("{at}.ret"), &[]);
            fold(&mut ret, a2, &mut log);
            let mut a3 = Acc::new("", Tol::DEFAULT);
            compare_tree(&mut a3, &Value::Array(h.hooks.clone()), &r["hooks"], &format!("{at}.hooks"), &[]);
            let rp = rep.borrow();
            a3.eq((rp.i, rp.over), (rp.draws.len(), 0), || format!("{at} dice drawn"));
            let seed = if ty == "m60" { 7 } else { 11 };
            let mut want_r = rand_after(seed, rand_n);
            let mut got_r = d.v.armor().rand.clone();
            a3.eq(got_r.next_f64(), want_r.next_f64(), || format!("{at} the armour's dice ({rand_n} drawn)"));
            fold(&mut hk, a3, &mut log);
            n += 1;
        }
    }
    println!("{n} calls");
    if let Ok(v) = std::env::var("AP_LOG") {
        for m in log.iter().take(v.parse().unwrap_or(60)) {
            println!("  | {m}");
        }
    }
    let ok = [acc.report(), ret.report(), hk.report()];
    lay.report();
    assert!(ok.iter().all(|&x| x));
    const TRACED: [&str; 2] = ["m60#345 frame.IN.trav", "m60#347 frame.IN.trav"];
    assert!(
        lay.mismatch.iter().all(|m| TRACED.iter().any(|t| m.starts_with(t))),
        "an untraced handle mismatch: {:?}",
        lay.mismatch
    );
    assert!(lay.bad <= TRACED.len());
}
