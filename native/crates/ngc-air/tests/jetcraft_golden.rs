//! ngc-air's HORNET craft (`craftjet::JetCraft`) against the JS: native/golden/air/jetcraft.json.gz (exporter
//! tools/golden/air/jetcraft.mjs: craftjet.js `createJetCraft` over the real jetplay.js). Every record is one call of
//! the craft's API from the recorded state (the player layer as jetplay.mjs records it, the park, G) with the recorded
//! host: the layer's world and the craft's own ctx hooks answered and checked in one list, in order. A launch that
//! the JS finishes through the craft host (`crafts.control` / `setActive`) is finished here the way the host does it.
//! `cargo test -p ngc-air --test jetcraft_golden -- --nocapture`
#![recursion_limit = "512"]

mod jetlayer;
mod pilotkit;
mod wingkit;
use jetlayer::play::RecWorld;
use jetlayer::*;
use ngc_air::airframe::Airframe;
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::craftjet::{Carried, JetCraft, JetCraftWorld, LaunchStep, Park, PlatLoc};
use ngc_air::pilot::{Pilot, PilotEnv};
use ngc_air::playkit::PlayWorld;
use ngc_golden::{Golden, Tol};

struct Jw {
    r: RecWorld,
    input: JetInput,
    now: f64,
    zarch: bool,
    carrier: bool,
    over: bool,
    jets: f64,
    mat: f64,
    jet_down_t: f64,
    /// the park the platform layer leaves (applied after the craft's call returns to it)
    park_after: Option<Park>,
    /// the wingman's world (`ctx.aiEnv`)
    wenv: wingkit::Wenv,
}
fn park_json(p: &Park) -> Value {
    json!({ "x": p.x, "y": p.y, "z": p.z, "yaw": p.yaw, "plat": p.plat,
        "loc": p.loc.map(|l| json!({ "x": l.x, "y": l.y, "z": l.z, "wx": l.wx, "wy": l.wy, "wz": l.wz, "syaw": l.syaw, "ly": l.ly })),
        "carried": p.carried.map(|c| json!({ "dx": c.dx, "dy": c.dy, "dz": c.dz, "dyaw": c.dyaw })),
        "on": p.on, "cat": p.cat, "dt": p.dt })
}
fn park_of(v: &Value) -> Park {
    let l = &v["loc"];
    let c = &v["carried"];
    Park {
        x: f64_of(&v["x"]),
        y: f64_of(&v["y"]),
        z: f64_of(&v["z"]),
        yaw: f64_of(&v["yaw"]),
        plat: v["plat"].as_u64(),
        loc: l.is_object().then(|| PlatLoc {
            x: f64_of(&l["x"]),
            y: f64_of(&l["y"]),
            z: f64_of(&l["z"]),
            wx: f64_of(&l["wx"]),
            wy: f64_of(&l["wy"]),
            wz: f64_of(&l["wz"]),
            syaw: f64_of(&l["syaw"]),
            ly: opt(&l["ly"]),
        }),
        carried: c.is_object().then(|| Carried {
            dx: f64_of(&c["dx"]),
            dy: f64_of(&c["dy"]),
            dz: f64_of(&c["dz"]),
            dyaw: f64_of(&c["dyaw"]),
        }),
        on: v["on"].as_bool().unwrap(),
        cat: v["cat"].as_bool(),
        dt: opt(&v["dt"]),
    }
}
impl Jw {
    fn check(&mut self, name: &str, got: Value) -> Option<Value> {
        let h = self.r.next(name)?;
        let want = Value::Array(h.as_array().unwrap()[1..].to_vec());
        let at = format!("{} {name}", self.r.at);
        self.r.acc.json(&got, &want, &at);
        Some(h)
    }
    fn platform(&mut self, name: &str, park: &mut Park, extra: Option<bool>) {
        let Some(h) = self.r.next(name) else { return };
        let at = format!("{} {name}", self.r.at);
        self.r.acc.json(&park_json(park), &h[1], &at);
        let after = if let Some(on) = extra {
            self.r.acc.eq(on, h[2] == true, || at.clone());
            &h[3]
        } else {
            &h[2]
        };
        *park = park_of(after);
    }
}
impl JetCraftWorld for Jw {
    fn play(&mut self) -> &mut dyn PlayWorld {
        &mut self.r
    }
    fn play_ref(&self) -> &dyn PlayWorld {
        &self.r
    }
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv) {
        (&mut self.r, &mut self.wenv)
    }
    fn jet_input(&self) -> JetInput {
        self.input.clone()
    }
    fn now(&self) -> f64 {
        self.now
    }
    fn zarch(&self) -> bool {
        self.zarch
    }
    fn carrier_ok(&self) -> bool {
        self.carrier
    }
    fn jets(&mut self) -> &mut f64 {
        &mut self.jets
    }
    fn mat(&mut self) -> &mut f64 {
        &mut self.mat
    }
    fn jet_down_t(&mut self) -> &mut f64 {
        &mut self.jet_down_t
    }
    fn over(&self) -> bool {
        self.over
    }
    fn cat_busy(&mut self) -> Option<String> {
        self.r.next("catBusy").and_then(|h| h[1].as_str().map(String::from))
    }
    fn heli_on_deck(&mut self) -> bool {
        self.r.next("heliOnDeck").is_some_and(|h| h[1] == true)
    }
    fn heli_stowed(&mut self) -> bool {
        self.r.next("heliStowed").is_some_and(|h| h[1] == true)
    }
    fn stow_heli(&mut self) {
        self.check("stowHeli", json!([]));
    }
    fn unstow_heli(&mut self) {
        self.check("unstowHeli", json!([]));
    }
    fn spot_heli(&mut self) {
        self.check("spotHeli", json!([]));
    }
    fn turn_into_clear(&mut self) {
        self.check("turnIntoClear", json!([]));
    }
    fn deck_cancel(&mut self) {
        self.check("deckCancel", json!([]));
    }
    fn settle(&mut self, park: &mut Park) {
        self.platform("settle", park, Some(true));
    }
    fn carry(&mut self, park: &mut Park) {
        self.platform("carry", park, None);
    }
    fn advise(&mut self, dt: f64) {
        self.check("advise", json!([dt]));
    }
    fn to_heli(&mut self, msg: &str) {
        self.check("toHeli", json!([msg]));
    }
    fn on_unit_lost(&mut self, id: &str, why: &str, mine: bool) {
        self.check("onUnitLost", json!([id, why, mine]));
    }
    fn ctl_toggle(&mut self) {
        self.check("ctlToggle", json!([]));
    }
    fn create_wingman(&mut self, j: &mut Airframe) -> Pilot {
        let h = self.r.next("createWingman").expect("createWingman");
        let at = format!("{} createWingman", self.r.at);
        self.r.acc.json(&json!([h[1], h[2]]), &json!(["HORNET", "HORNET"]), &at);
        wingkit::wing_made(j, "HORNET", &h[3])
    }
    fn recall(&mut self, p: &mut Pilot, j: &mut Airframe) {
        wingkit::recall(p, j)
    }
}

fn frame_json(f: ngc_air::craft::Frame) -> Value {
    json!({ "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw })
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/jetcraft.json");
    let mut acc = Acc::new("jetcraft (state after, results, avatar, host calls)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let b = &c["before"];
            let mut d = JetCraft::new(load(&b["P"]));
            if b["wing"].is_object() {
                d.wing = Some(wingkit::wing_load(&mut d.jp.j, "HORNET", &b["wing"]));
            }
            d.park = park_of(&b["park"]);
            let i = &c["in"];
            let mut w = Jw {
                r: RecWorld::new(c, false, acc, at.clone()),
                input: JetInput {
                    keys: play::keys(&i["keys"]),
                    hotas: play::hotas(&i["ctl"]),
                    fire: false,
                    now: f64_of(&i["now"]),
                    autopilot: None,
                },
                now: f64_of(&i["now"]),
                zarch: i["zarch"] == true,
                carrier: i["carrier"] == true,
                over: i["over"] == true,
                jets: f64_of(&b["G"]["jets"]),
                mat: f64_of(&b["G"]["mat"]),
                jet_down_t: f64_of(&b["G"]["jetDownT"]),
                park_after: None,
                wenv: wingkit::Wenv::of(i),
            };
            let active = i["active"].as_str();
            let h = HostInfo { active, seat: 0 };
            let zi = &i["z"];
            let fz = play::v3(&json!([zi["facing"][0], 0.0, zi["facing"][1]]));
            let mut z = Avatar {
                pos: play::v3(&zi["pos"]),
                vel: play::v3(&zi["vel"]),
                facing: (fz.x, fz.z),
                landed: zi["landed"] == true,
            };
            let args = c["args"].as_array().unwrap();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
            let mut active_after = active.map(String::from);
            let ret: Value = match f {
                "launch" => match d.launch(&mut w, h, arg(0)["command"] == true) {
                    LaunchStep::Done(v) => json!(v),
                    LaunchStep::SetActive => {
                        active_after = Some("jet".into());
                        Value::Null
                    }
                    s @ (LaunchStep::Control | LaunchStep::ControlThen) => {
                        // crafts.control('jet', 0, 'command'): enter, the previous craft's exit, the switch
                        let ok = Craft::enter(&mut d, &mut w, h, 0, From::Command).unwrap();
                        if ok {
                            if active == Some("heli") {
                                w.check("heliExit", json!(["jet"]));
                            }
                            active_after = Some("jet".into());
                        }
                        if s == LaunchStep::ControlThen {
                            json!(d.launch_after_control(&mut w, ok))
                        } else {
                            Value::Null
                        }
                    }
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
                "exit" => {
                    let a0 = arg(0);
                    let next = match a0.as_str() {
                        Some("self") => Some("jet"),
                        o => o,
                    };
                    Craft::exit(&mut d, &mut w, h, next).unwrap();
                    Value::Null
                }
                "canExit" => json!(d.can_exit_msg(&w)),
                "exitSpots" => json!(d.exit_spots().into_iter().map(frame_json).collect::<Vec<_>>()),
                "flying" => json!(d.flying_now(&w)),
                "status" => json!(d.status()),
                "idle" => {
                    Craft::idle(&mut d, &mut w, h, f64_of(&arg(0)));
                    Value::Null
                }
                "afterWar" => {
                    Craft::after_war(&mut d, &mut w, h);
                    Value::Null
                }
                "update" => {
                    Craft::update(&mut d, &mut w, h, f64_of(&arg(0)), &mut z);
                    Value::Null
                }
                "key" => json!(Craft::key(&mut d, &mut w, h, arg(0).as_str().unwrap(), false)),
                "writeOff" => {
                    d.write_off(&mut w);
                    Value::Null
                }
                "hurt" => {
                    Craft::hurt(&mut d, &mut w, h, f64_of(&arg(0)), arg(1).as_str().unwrap_or(""), None);
                    Value::Null
                }
                "bounds" => match d.bounds_of() {
                    Some(q) => {
                        json!({ "x": q.x, "z": q.z, "yaw": q.yaw, "hl": q.hl, "hw": q.hw, "y0": q.y0, "y1": q.y1, "def": null })
                    }
                    None => Value::Null,
                },
                "frame" => frame_json(d.frame_of()),
                "recall" => {
                    d.recall(&mut w);
                    Value::Null
                }
                "pl.alive" => json!(Craft::pl(&d, &w).alive.unwrap()),
                "pl.sources" => {
                    json!(
                        d.sources(&z)
                            .map(|v| v.iter().map(|s| json!({ "x": s.x, "z": s.z, "r": s.r })).collect::<Vec<_>>())
                    )
                }
                o => panic!("fn {o}"),
            };
            let _ = w.park_after;
            let (jets, mat, jdt) = (w.jets, w.mat, w.jet_down_t);
            acc = w.r.finish();
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            if f == "launch" {
                acc.json(&json!(active_after), &c["activeAfter"], &format!("{at} active"));
            }
            let a = &c["after"];
            let mut want = a["P"].clone();
            let wj = want.as_object_mut().unwrap().remove("J").unwrap();
            want.as_object_mut().unwrap().remove("autopilot");
            acc.json(&state_json(&d.jp), &want, &at);
            jet_cmp(&mut acc, &d.jp.j, &wj, &at);
            acc.json(&park_json(&d.park), &a["park"], &format!("{at} park"));
            acc.json(&json!({ "jets": jets, "mat": mat, "jetDownT": jdt }), &a["G"], &format!("{at} G"));
            acc.eq(d.wing.is_some(), a["wing"].is_object(), || format!("{at} wing"));
            if let (Some(p), true) = (&d.wing, a["wing"].is_object()) {
                wingkit::wing_cmp(&mut acc, p, &d.jp.j, "HORNET", &a["wing"], &at);
            }
            if f == "update" {
                acc.json(
                    &json!({ "pos": [z.pos.x, z.pos.y, z.pos.z], "vel": [z.vel.x, z.vel.y, z.vel.z], "facing": [z.facing.0, z.facing.1], "landed": z.landed }),
                    &c["z"],
                    &format!("{at} Z"),
                );
            }
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "jetcraft differs from the JS");
}
