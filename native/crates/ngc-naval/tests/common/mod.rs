//! Loaders shared by the naval golden tests: JS dumps (the exporters' `seaDump`, `shipSer`, `dmgDump`) into the
//! port's types, a replayed dice tape, and an empty war to put ships in.
#![allow(dead_code)]

use ngc_core::three::Vector3;
use ngc_golden::{Value, f64_of, f64s};
use ngc_naval::navaldamage::{self, DmgEvent, Fire, ShipDamage};
use ngc_naval::navy::{Att, NavalShip};
use ngc_naval::seamotion::{Comp, SEA_STATES, Sea, ShipMotion, ship_params};
use ngc_naval::ships::{Hull, ShipParts};
use ngc_war::dice::Dice;
use ngc_war::policy::ResearchPolicy;
use ngc_war::war::{Sky, Store, Tunables, Unit, War};

pub fn num(v: &Value) -> f64 {
    f64_of(v)
}
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(num(v)) }
}
pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}

/// A JS sea dump (`seaDump`).
pub fn sea_of(d: &Value) -> Sea {
    let all: Vec<Comp> = d["all"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Comp {
            i: c["i"].as_u64().unwrap() as usize,
            u: num(&c["u"]),
            th: num(&c["th"]),
            ph0: num(&c["ph0"]),
            ph: num(&c["ph"]),
            w: num(&c["w"]),
            k: num(&c["k"]),
            kg: num(&c["kg"]),
            a: num(&c["a"]),
            dir: num(&c["dir"]),
            dx: num(&c["dx"]),
            dz: num(&c["dz"]),
        })
        .collect();
    let live = d["live"].as_u64().unwrap() as usize;
    let name = SEA_STATES.iter().map(|r| r.name).find(|n| *n == d["name"].as_str().unwrap()).unwrap_or("");
    Sea {
        ss: num(&d["ss"]),
        hs: num(&d["hs"]),
        tp: num(&d["tp"]),
        name,
        dir: num(&d["dir"]),
        n: d["n"].as_u64().unwrap() as usize,
        all,
        live: live > 0,
        t: num(&d["t"]),
    }
}

/// Dice replayed from a recording: every value in order; drawing past the end panics.
pub struct Tape<'a> {
    pub v: &'a [Value],
    pub k: usize,
}
impl Dice for Tape<'_> {
    fn random(&mut self) -> f64 {
        let x = self.v.get(self.k).unwrap_or_else(|| panic!("a die past the {} the JS drew", self.v.len()));
        self.k += 1;
        num(x)
    }
}

pub fn event_of(e: &Value) -> DmgEvent {
    match e["e"].as_str().unwrap() {
        "plantOut" => DmgEvent::PlantOut(e["i"].as_u64().unwrap() as usize),
        "rudderJam" => DmgEvent::RudderJam(num(&e["dir"])),
        "holed" => DmgEvent::Holed(match e["comp"].as_str().unwrap() {
            "fwd" => "fwd",
            "aft" => "aft",
            _ => "mid",
        }),
        "fire" => {
            let a = f64s(&e["at"]);
            DmgEvent::Fire([a[0], a[1]])
        }
        "sinking" => DmgEvent::Sinking,
        "fireOut" => DmgEvent::FireOut,
        o => panic!("event {o}"),
    }
}
/// A JS damage model dump (`dmgDump`) on its spec.
pub fn dmg_of(d: &Value, ty: &str) -> ShipDamage {
    let mut n = ShipDamage::new(if ty == "carrier" { navaldamage::CARRIER } else { navaldamage::SHIP });
    n.plants = f64s(&d["plants"]);
    n.steering = num(&d["steering"]);
    n.jam_dir = num(&d["jamDir"]);
    for (c, w) in n.comp.iter_mut().zip(d["comp"].as_array().unwrap()) {
        c.water = num(&w["water"]);
        c.hole = num(&w["hole"]);
        c.side = num(&w["side"]);
    }
    n.fires = d["fires"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| Fire { x: num(&f["x"]), z: num(&f["z"]), k: num(&f["k"]), t: num(&f["t"]) })
        .collect();
    n.sunk = d["sunk"].as_bool().unwrap();
    n.speed_k = num(&d["speedK"]);
    n.steer_k = num(&d["steerK"]);
    n.jam = num(&d["jam"]);
    n.list = num(&d["list"]);
    n.trim = num(&d["trim"]);
    n.settle = num(&d["settle"]);
    n.events = d["events"].as_array().unwrap().iter().map(event_of).collect();
    n
}
pub fn sky_of(s: &Value) -> Option<Sky> {
    if s.is_null() {
        return None;
    }
    Some(Sky {
        refit: num(&s["refit"]),
        up: s["up"].as_bool().unwrap(),
        deploy: num(&s["deploy"]),
        spin: num(&s["spin"]),
        tel: num(&s["tel"]),
        helm_in: num(&s["helmIn"]),
        lift: num(&s["lift"]),
        tel_v: num(&s["telV"]),
        helm_v: num(&s["helmV"]),
        lift_v: num(&s["liftV"]),
        yaw_rate: num(&s["yawRate"]),
        vy: num(&s["vy"]),
        pitch: num(&s["pitch"]),
        roll: num(&s["roll"]),
        manual: s["manual"].as_bool().unwrap(),
        hold: num(&s["hold"]),
        scrape_t: num(&s["scrapeT"]),
        last_v: opt(&s["lastV"]),
        wash_t: opt(&s["washT"]),
        falling: s["falling"].as_bool().unwrap(),
        fallen: s["fallen"].as_bool().unwrap(),
    })
}
/// The war's record of a ship from a JS `shipSer`.
pub fn unit_of(s: &Value, l: f64) -> Unit {
    Unit {
        id: s["id"].as_u64().unwrap(),
        ty: s["type"].as_str().unwrap().into(),
        side: s["side"].as_u64().unwrap() as u8,
        p: v3(&s["p"]),
        v: v3(&s["v"]),
        yaw: num(&s["yaw"]),
        hp: num(&s["hp"]),
        hp_max: num(&s["hpMax"]),
        sinking: opt(&s["sinking"]),
        gone: s["gone"].as_bool().unwrap(),
        ext: s["ext"].as_bool().unwrap(),
        last_hit: opt(&s["lastHit"]),
        path: s["path"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect(),
        sky: sky_of(&s["sky"]),
        dims: true,
        dims_l: l,
        ..Default::default()
    }
}
/// The naval half of a ship from a JS `shipSer` on the sea it rides.
pub fn naval_of(s: &Value, sea: &Sea) -> NavalShip {
    let ty: &'static str = match s["type"].as_str().unwrap() {
        "carrier" => "carrier",
        "freighter" => "freighter",
        _ => "battleship",
    };
    let side = s["side"].as_u64().unwrap() as u8;
    let mut parts = ShipParts::for_type(ty, side);
    if let Some(a) = parts.albatross_mut() {
        for (l, w) in a.lifts.iter_mut().zip(s["lifts"].as_array().unwrap()) {
            l.y = num(&w["y"]);
            l.target = num(&w["target"]);
            l.moving = w["moving"].as_bool().unwrap();
        }
        a.jbd_k = num(&s["jbd"]);
    }
    if let Hull::Leviathan(t) = &mut parts.hull {
        for (t, w) in t.iter_mut().zip(s["turrets"].as_array().unwrap()) {
            t.heat = num(&w["heat"]);
            t.cradle_z = num(&w["cz"]);
        }
    }
    let mut mo = ShipMotion::new(ship_params(parts.motion).unwrap(), sea, 1.0);
    let m = &s["mo"];
    mo.heave = num(&m["heave"]);
    mo.pitch = num(&m["pitch"]);
    mo.roll = num(&m["roll"]);
    mo.v_heave = num(&m["vHeave"]);
    mo.v_pitch = num(&m["vPitch"]);
    mo.v_roll = num(&m["vRoll"]);
    mo.heel = num(&m["heel"]);
    mo.trim = num(&m["trim"]);
    mo.t = num(&m["t"]);
    mo.ph = f64s(&m["ph"]);
    let a = &s["att"];
    NavalShip {
        id: s["id"].as_u64().unwrap(),
        ty,
        parts,
        mo,
        att: Att {
            heave: num(&a["heave"]),
            pitch: num(&a["pitch"]),
            roll: num(&a["roll"]),
            v_heave: num(&a["vHeave"]),
            v_pitch: num(&a["vPitch"]),
            v_roll: num(&a["vRoll"]),
        },
        speed: num(&s["speed"]),
        w: num(&s["w"]),
        max: num(&s["max"]),
        guns: Vec::new(),
        wake_t: num(&s["wakeT"]),
        launch_t: num(&s["launchT"]),
        dmg: if s["dmg"].is_null() { None } else { Some(dmg_of(&s["dmg"], ty)) },
        frame_p: if s["frameP"].is_null() { None } else { Some(v3(&s["frameP"])) },
    }
}

/// An empty war (no islands, no tech) to put ships in.
pub fn empty_war(time: f64) -> War {
    let st = || Store { mat: 0.0, fuel: 0.0, fuel_max: None, bship: 0.0 };
    War {
        time,
        econ_t: 0.0,
        think_t: 0.0,
        raid_t: 0.0,
        trans_t: None,
        freight_t: None,
        over: None,
        p: st(),
        e: st(),
        research_hold: [0.0; 3],
        doctrine: [None, None, None],
        tech: [None, None, None],
        research_policy: [ResearchPolicy::None, ResearchPolicy::None, ResearchPolicy::None],
        islands: Vec::new(),
        units: Vec::new(),
        ghosts: Vec::new(),
        gone: Vec::new(),
        proj: Vec::new(),
        carrier: None,
        enemy_carrier: None,
        battleship: None,
        tun: Tunables::default(),
        defence: ngc_war::defence::brain::Defence::new(),
        next_def: 0,
        carrier_start: [0.0; 3],
        enemy_start: [0.0; 3],
        fx: Vec::new(),
        shots: 0,
        aams_gone: Vec::new(),
        cause: None,
        locked: Default::default(),
        objective: [None, None],
        player_proj: Default::default(),
    }
}
