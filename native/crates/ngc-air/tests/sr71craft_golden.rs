//! ngc-air's SR-71A craft and base craft (`base::sr71base::Sr71Craft`) against the JS: native/golden/air/sr71craft.json.gz
//! (exporter tools/golden/air/sr71craft.mjs: craftsr71.js `createSR71Craft` + basesr71.js `attachSR71` on the real air
//! base). Every record is one call of the craft's API from the recorded state (the layer, the sim with its generator,
//! the damage model, the craft, the base) with the recorded keys, HOTAS, avatar and host: the test compares the state
//! after it, the result, the avatar, every host call in order with its arguments, and the dice drawn. The layer's
//! loaders are tests/sr71layer's. `cargo test -p ngc-air --test sr71craft_golden -- --nocapture`
#![recursion_limit = "512"]
#![allow(dead_code)]

mod sr71layer;
use ngc_air::base::ops::{BaseCraft, Mode, Sortie};
use ngc_air::base::sr71base::{Sr71Craft, Sr71CraftWorld};
use ngc_air::base::{BaseLayout, Spot};
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::heli::HotasState;
use ngc_air::sr71play::{PassInfo, ReconTarget, SamSite, Sr71Keys};
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_world::airbase::{airbase, raw_h};
use serde_json::json;
use sr71layer::play;
use sr71layer::*;
use std::collections::VecDeque;

/// The host of one record: the hooks answered and checked from the record in order, the dice, the input.
struct Host {
    keys: Sr71Keys,
    hotas: HotasState,
    quick: bool,
    now: f64,
    hooks: VecDeque<Value>,
    draws: VecDeque<f64>,
    acc: Acc,
    at: String,
}
impl Host {
    fn bad(&mut self, what: String) {
        let at = self.at.clone();
        self.acc.eq(what.as_str(), "", || at.clone());
    }
    fn next(&mut self, name: &str) -> Option<Value> {
        let Some(h) = self.hooks.pop_front() else {
            self.bad(format!("the port called {name}, the JS made no more calls"));
            return None;
        };
        if h[0] != name {
            self.bad(format!(
                "the port called {name}, the JS called {}",
                h.to_string().chars().take(200).collect::<String>()
            ));
            return None;
        }
        Some(h)
    }
    fn check(&mut self, name: &str, got: Value) -> Option<Value> {
        let h = self.next(name)?;
        let want = Value::Array(h.as_array().unwrap()[1..].to_vec());
        let at = format!("{} {name}", self.at);
        self.acc.json(&got, &want, &at);
        Some(h)
    }
}
impl Sr71CraftWorld for Host {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        raw_h(x, z)
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        raw_h(x, z) < 0.0
    }
    fn keys(&self) -> Sr71Keys {
        self.keys
    }
    fn hotas(&self) -> Option<HotasState> {
        Some(self.hotas.clone())
    }
    fn rnd(&mut self) -> f64 {
        match self.draws.pop_front() {
            Some(r) => r,
            None => {
                self.bad("the port drew a die the JS did not".into());
                0.5
            }
        }
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.check("say", json!([text, secs]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.check("feed", json!([text, kind]));
    }
    fn recon_targets(&mut self) -> Vec<ReconTarget> {
        match self.next("reconTargets") {
            Some(h) => h[1].as_array().unwrap().iter().map(tgt_of).collect(),
            None => vec![],
        }
    }
    fn sam_sites(&mut self) -> Vec<SamSite> {
        match self.next("samSites") {
            Some(h) => h[1].as_array().unwrap().iter().map(site_of).collect(),
            None => vec![],
        }
    }
    fn sam_launch(&mut self, site: &SamSite, pos: Vector3, boost: f64, sustain: f64) -> Option<(Vector3, Vector3)> {
        let h = self.next("samLaunch")?;
        let at = format!("{} samLaunch", self.at);
        self.acc.json(&json!([site.id, vj(pos), boost, sustain]), &json!([h[1], h[2], h[3], h[4]]), &at);
        if h[5].is_object() { Some((v3(&h[5]["p"]), v3(&h[5]["dir"]))) } else { None }
    }
    fn recon_pass(&mut self, found: &[ReconTarget], pass: &PassInfo) {
        self.check(
            "onRecon",
            json!([found.iter().map(tgt_json).collect::<Vec<_>>(), { "from": pass.from, "to": pass.to, "swath": pass.swath, "t": pass.t }]),
        );
    }
    fn now(&self) -> f64 {
        self.now
    }
    fn intel(&mut self, x: f64, z: f64, r: f64, until: f64) {
        self.check("intel", json!([x, z, r, until]));
    }
    fn boom(&mut self, x: f64, y: f64, z: f64, size: f64) {
        self.check("boom", json!([x, y, z, size]));
    }
    fn on_unit_lost(&mut self, id: &str, why: &str, mine: bool) {
        self.check("onUnitLost", json!([id, why, mine]));
    }
    fn auto_next(&mut self) {
        self.check("autoNext", json!([]));
    }
    fn shake(&mut self, k: f64) {
        self.check("shake", json!([k]));
    }
    fn on_landed(&mut self, id: &str) {
        self.check("onLanded", json!([id]));
    }
    fn on_sortie_end(&mut self, id: &str, mine: bool) {
        self.check("onSortieEnd", json!([id, mine]));
    }
    fn quick(&self) -> bool {
        self.quick
    }
    fn hawk_engage(&mut self, _id: u64, index: usize) -> bool {
        let Some(h) = self.next("hawkEngage") else { return false };
        let at = format!("{} hawkEngage", self.at);
        self.acc.json(&json!(index), &h[1], &at);
        h[2] == true
    }
}

fn sortie_json(s: &Sortie) -> Value {
    json!({ "airborne": s.airborne, "onBase": s.on_base, "stopped": s.stopped, "done": s.done, "stopT": s.stop_t })
}
fn load_craft(s: &Value, base: bool, hawk: bool) -> Sr71Craft {
    let mut d = Sr71Craft::new(&geo(), 0, Some(3000.0));
    if base {
        d.attach(airbase(), hawk);
    }
    d.p = load(s);
    d.p.bound = 3000.0;
    for (i, (m, x)) in d.p.sams.iter_mut().zip(s["samsX"].as_array().unwrap()).enumerate() {
        m.id = i as u64 + 1;
        m.hawk = b(&x["hawk"]);
        m.hawk_t = opt(&x["hawkT"]);
    }
    d.p.sam_seq = d.p.sams.len() as u64;
    d.parked = b(&s["craft"]["parked"]);
    d.down_t = f64_of(&s["craft"]["downT"]);
    d.was_ground = b(&s["craft"]["wasGround"]);
    if let Some(bs) = d.base.as_mut() {
        let v = &s["base"];
        bs.out = b(&v["out"]);
        bs.crew = b(&v["crew"]);
        bs.last_dt = opt(&v["lastDt"]);
        let so = &v["sortie"];
        bs.sortie = Sortie {
            airborne: b(&so["airborne"]),
            on_base: b(&so["onBase"]),
            stopped: b(&so["stopped"]),
            done: b(&so["done"]),
            t: 0.0,
            stop_t: f64_of(&so["stopT"]),
        };
        bs.home = if v["home"].is_object() {
            let h = &v["home"];
            Some(ngc_air::base::home::Sr71HomeState {
                end: h["end"].as_u64().map(|e| e as usize),
                thr: opt(&h["thr"]),
                dumping: b(&h["dumping"]),
                final_: b(&h["final"]),
                flare: b(&h["flare"]),
                rollout: b(&h["rollout"]),
                phase: h["phase"].as_str().map(|p| match p {
                    "enroute" => "enroute",
                    "final" => "final",
                    "flare" => "flare",
                    "rollout" => "rollout",
                    o => panic!("phase {o}"),
                }),
            })
        } else {
            None
        };
    }
    d
}
fn extra_json(d: &Sr71Craft) -> Value {
    let mut v = json!({
        "samsX": d.p.sams.iter().map(|m| json!({ "hawk": m.hawk, "hawkT": m.hawk_t })).collect::<Vec<_>>(),
        "craft": { "parked": d.parked, "downT": d.down_t, "wasGround": d.was_ground },
    });
    if let Some(bs) = &d.base {
        v["base"] = json!({ "out": bs.out, "crew": bs.crew, "lastDt": bs.last_dt, "sortie": sortie_json(&bs.sortie),
            "home": bs.home.map(|h| json!({ "end": h.end, "thr": h.thr, "dumping": h.dumping, "final": h.final_, "flare": h.flare,
                "rollout": h.rollout, "phase": h.phase })) });
    }
    v
}
fn avatar_of(z: &Value) -> Avatar {
    let f = arr::<2>(&z["facing"]);
    Avatar { pos: v3(&z["pos"]), vel: v3(&z["vel"]), facing: (f[0], f[1]), landed: b(&z["landed"]) }
}
fn spot_of(v: &Value) -> Spot {
    Spot { x: f64_of(&v["x"]), z: f64_of(&v["z"]), y: f64_of(&v["y"]), yaw: f64_of(&v["yaw"]) }
}
fn frame_json(f: ngc_air::craft::Frame) -> Value {
    json!({ "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw })
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/sr71craft.json");
    let mut acc = Acc::new("sr71craft (state after, results, avatar, host calls)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    // the field's pavement as strips, as attachSR71 adds them
    let mut probe = Sr71Craft::new(&geo(), 0, None);
    probe.attach(airbase(), true);
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let (base, hawk) = (b(&input["base"]), b(&input["hawk"]));
        if base {
            let got: Vec<Value> = probe.strips.iter().map(|s| json!([s.x, s.z, s.len, s.wid, s.y])).collect();
            let want: Vec<Value> = input["strips"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| json!([s["x"], s["z"], s["len"], s["wid"], s["y"]]))
                .collect();
            acc.json(&json!(got), &json!(want), &format!("{name} strips"));
            let yaw = ngc_core::jsmath::atan2(airbase().axis().0, airbase().axis().1);
            acc.num(ngc_core::jsmath::cos(yaw), probe.strips[0].c, || format!("{name} strip yaw"));
            acc.num(f64_of(&input["strips"][0]["yaw"]), yaw, || format!("{name} strip yaw"));
        }
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let mut d = load_craft(&c["before"], base, hawk);
            let inp = &c["in"];
            let held: Vec<&str> = inp["keys"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            let mut w = Host {
                keys: Sr71Keys::from_codes(&held),
                hotas: play::hotas(&inp["ctl"]),
                quick: b(&input["quick"]),
                now: f64_of(&input["now"]),
                hooks: c["hooks"].as_array().unwrap().iter().cloned().collect(),
                draws: f64s(&c["draws"]).into(),
                acc,
                at: at.clone(),
            };
            let mine = b(&c["mine"]);
            let h = HostInfo {
                active: if mine { Some("sr71") } else { Some("heli") },
                seat: c["seat"].as_u64().unwrap() as usize,
            };
            let mut z = avatar_of(&inp["z"]);
            let args = c["args"].as_array().unwrap();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
            let round = |d: &Sr71Craft| {
                arg(1).as_i64().filter(|&i| i >= 0).map(|i| d.p.sams[i as usize].id).unwrap_or(u64::MAX)
            };
            let ret: Value = match f {
                "update" => {
                    Craft::update(&mut d, &mut w, h, f64_of(&arg(0)), &mut z);
                    Value::Null
                }
                "idle" => {
                    Craft::idle(&mut d, &mut w, h, f64_of(&arg(0)));
                    Value::Null
                }
                "key" => json!(Craft::key(&mut d, &mut w, h, arg(0).as_str().unwrap(), arg(1)["shiftKey"] == true)),
                "hurt" => {
                    let a = arg(2);
                    let at = if a.is_object() {
                        Some(Vector3::new(opt(&a["x"]).unwrap_or(f64::NAN), f64_of(&a["y"]), f64_of(&a["z"])))
                    } else {
                        None
                    };
                    d.hurt_at(&mut w, h, f64_of(&arg(0)), arg(1).as_str().filter(|s| !s.is_empty()), at);
                    Value::Null
                }
                "placeOnGround" => {
                    d.place_on_ground(
                        &w,
                        f64_of(&arg(0)),
                        opt(&arg(1)),
                        f64_of(&arg(2)),
                        opt(&arg(3)).unwrap_or(0.0),
                        &place_opts(&arg(4)),
                    );
                    json!("self")
                }
                "placeInAir" => {
                    d.place_in_air(
                        f64_of(&arg(0)),
                        f64_of(&arg(1)),
                        f64_of(&arg(2)),
                        opt(&arg(3)).unwrap_or(0.0),
                        &place_opts(&arg(4)),
                    );
                    json!("self")
                }
                "stow" => {
                    d.stow(&mut w, h);
                    Value::Null
                }
                "towTo" => json!(d.tow_to(&w, f64_of(&arg(0)), f64_of(&arg(1)), f64_of(&arg(2)))),
                "status" => json!(d.status()),
                "frame" => frame_json(d.frame_of()),
                "bounds" => match d.bounds_of() {
                    Some(q) => {
                        json!({ "x": q.x, "z": q.z, "yaw": q.yaw, "hl": q.hl, "hw": q.hw, "y0": q.y0, "y1": q.y1, "def": null })
                    }
                    None => Value::Null,
                },
                "enter" => json!(
                    Craft::enter(
                        &mut d,
                        &mut w,
                        h,
                        arg(0).as_u64().unwrap() as usize,
                        From::parse(arg(1).as_str().unwrap())
                    )
                    .unwrap()
                ),
                "setSeat" => json!(Craft::set_seat(&mut d, &mut w, arg(0).as_u64().unwrap() as usize)),
                "canExit" => json!(d.can_exit_msg()),
                "exitSpots" => json!(d.exit_spots(h.seat).into_iter().map(frame_json).collect::<Vec<_>>()),
                "exit" => {
                    Craft::exit(&mut d, &mut w, h, arg(0).as_str()).unwrap();
                    Value::Null
                }
                "spawnAt" => {
                    json!(d.spawn_at_base(&w, spot_of(&arg(0)), Mode::parse(arg(1).as_str().unwrap_or("cold"))))
                }
                "parkAt" => match BaseCraft::park_at(
                    &mut d,
                    &mut w,
                    if arg(0).is_object() { Some(spot_of(&arg(0))) } else { None },
                ) {
                    Ok(()) => Value::Null,
                    Err(e) => json!({ "throw": e }),
                },
                "lineUp" => {
                    d.line_up_base(&mut w);
                    Value::Null
                }
                "handIn" => json!(d.hand_in(&mut w, mine)),
                "flying" => json!(d.flying_now()),
                "present" => json!(d.is_present()),
                "menuNote" => json!(d.menu_note()),
                "defaultMode" => json!(BaseCraft::default_mode(&d, &w).unwrap().as_str()),
                "pl.alive" => json!(d.pl_of().alive.unwrap()),
                "pl.landed" => json!(d.pl_of().landed.unwrap()),
                "pl.sight" => json!(d.pl_of().sight.unwrap()),
                "pl.detect" => json!(d.pl_of().detect.unwrap()),
                "pl.sources" => json!(
                    d.pl_of()
                        .sources
                        .unwrap()
                        .map(|v| v.iter().map(|s| json!({ "x": s.x, "z": s.z, "r": s.r })).collect::<Vec<_>>())
                ),
                "hawkHit" => {
                    let id = round(&d);
                    d.hawk_hit(&mut w, h, id);
                    Value::Null
                }
                "hawkPos" => json!(d.hawk_pos(round(&d)).map(vj)),
                o => panic!("fn {o}"),
            };
            if !w.hooks.is_empty() {
                let left: Vec<String> = w.hooks.iter().map(|h| h.to_string()).collect();
                w.bad(format!(
                    "the JS made {} more host calls: {}",
                    left.len(),
                    left.join(" ").chars().take(300).collect::<String>()
                ));
            }
            if !w.draws.is_empty() {
                w.bad(format!("the JS drew {} more dice", w.draws.len()));
            }
            acc = w.acc;
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            let mut want = c["after"].clone();
            let o = want.as_object_mut().unwrap();
            let wa = o.remove("A").unwrap();
            let wd = o.remove("D").unwrap();
            let mut wx = json!({ "samsX": o.remove("samsX").unwrap(), "craft": o.remove("craft").unwrap() });
            if let Some(bs) = o.remove("base") {
                wx["base"] = bs;
            }
            // (the war's targets have no y: undefined in the JS state, NaN here)
            if let Some(found) = want.pointer_mut("/recon/pass/found").and_then(Value::as_array_mut) {
                for t in found {
                    t.as_object_mut().unwrap().entry("y").or_insert(Value::Null);
                }
            }
            acc.json(&state_json(&d.p), &want, &at);
            acc.json(&dstate_json(&d.p.dmg), &wd, &format!("{at} D"));
            acc.json(&extra_json(&d), &wx, &format!("{at} craft"));
            sim_cmp(&mut acc, &d.p.a, &wa, &at);
            if f == "update" {
                acc.json(
                    &json!({ "pos": vj(z.pos), "vel": vj(z.vel), "facing": [z.facing.0, z.facing.1], "landed": z.landed }),
                    &c["z"],
                    &format!("{at} Z"),
                );
            }
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "sr71craft differs from the JS");
}
