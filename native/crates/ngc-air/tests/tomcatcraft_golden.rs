//! ngc-air's TOMCAT craft (`crafttomcat::TomcatCraft`) against the JS: native/golden/air/tomcatcraft.json.gz (exporter
//! tools/golden/air/tomcatcraft.mjs: crafttomcat.js `createTomcatCraft` over the real tomcatplay.js). Every record is
//! one call of the craft's API from the recorded state (the player layer as tomcatplay.mjs records it, the park, G)
//! with the recorded host: the layer's world and the craft's own ctx hooks answered and checked in one list, in order.
//! A launch that the JS finishes through the craft host (`crafts.control` / `setActive`) is finished here the way the
//! host does it.
//! `cargo test -p ngc-air --test tomcatcraft_golden -- --nocapture`
#![recursion_limit = "512"]

mod pilotkit;
mod tomcatlayer;
mod wingkit;
use ngc_air::airframe::Airframe;
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::craftjet::{Carried, LaunchStep, Park, PlatLoc};
use ngc_air::crafttomcat::{TomcatCraft, TomcatCraftWorld};
use ngc_air::pilot::{Pilot, PilotEnv};
use ngc_air::playkit::PlayWorld;
use ngc_golden::{Golden, Tol};
use tomcatlayer::play::RecWorld;
use tomcatlayer::*;

struct Tw {
    r: RecWorld,
    input: TomcatInput,
    now: f64,
    zarch: bool,
    carrier: bool,
    over: bool,
    tomcats: f64,
    mat: f64,
    down_t: f64,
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
impl Tw {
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
impl TomcatCraftWorld for Tw {
    fn play(&mut self) -> &mut dyn PlayWorld {
        &mut self.r
    }
    fn play_ref(&self) -> &dyn PlayWorld {
        &self.r
    }
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv) {
        (&mut self.r, &mut self.wenv)
    }
    fn tomcat_input(&self) -> TomcatInput {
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
    fn tomcats(&mut self) -> &mut f64 {
        &mut self.tomcats
    }
    fn mat(&mut self) -> &mut f64 {
        &mut self.mat
    }
    fn tomcat_down_t(&mut self) -> &mut f64 {
        &mut self.down_t
    }
    fn over(&self) -> bool {
        self.over
    }
    fn cat_busy(&mut self) -> Option<String> {
        self.r.next("catBusy").and_then(|h| h[1].as_str().map(String::from))
    }
    fn cat_fouled(&mut self) -> bool {
        self.r.next("catFouled").is_some_and(|h| h[1] == true)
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
    fn toggle_view(&mut self) {
        // (the exporter records the view's cockpit setter, the craft's toggleView being its only writer)
        self.r.toggle_view();
    }
    fn create_wingman(&mut self, a: &mut Airframe) -> Pilot {
        let h = self.r.next("createWingman").expect("createWingman");
        let at = format!("{} createWingman", self.r.at);
        self.r.acc.json(&json!([h[1], h[2]]), &json!(["TOMCAT", "TOMCAT"]), &at);
        wingkit::wing_made(a, "TOMCAT", &h[3])
    }
    fn recall(&mut self, p: &mut Pilot, a: &mut Airframe) {
        wingkit::recall(p, a)
    }
}

fn frame_json(f: ngc_air::craft::Frame) -> Value {
    json!({ "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw })
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/tomcatcraft.json");
    let mut acc = Acc::new("tomcatcraft (state after, results, avatar, host calls)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let b = &c["before"];
            let mut d = TomcatCraft::new(load(&b["P"]));
            if b["wing"].is_object() {
                d.wing = Some(wingkit::wing_load(&mut d.tp.a, "TOMCAT", &b["wing"]));
            }
            d.park = park_of(&b["park"]);
            let i = &c["in"];
            let mut w = Tw {
                r: RecWorld::new(c, false, acc, at.clone()),
                input: TomcatInput {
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
                tomcats: f64_of(&b["G"]["tomcats"]),
                mat: f64_of(&b["G"]["mat"]),
                down_t: f64_of(&b["G"]["tomcatDownT"]),
                wenv: wingkit::Wenv::of(i),
            };
            let active = i["active"].as_str();
            let seat = i["seat"].as_u64().unwrap() as usize;
            let h = HostInfo { active, seat };
            let zi = &i["z"];
            let mut z = Avatar {
                pos: play::v3(&zi["pos"]),
                vel: play::v3(&zi["vel"]),
                facing: (f64_of(&zi["facing"][0]), f64_of(&zi["facing"][1])),
                landed: zi["landed"] == true,
            };
            let args = c["args"].as_array().unwrap();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
            let mut active_after = active.map(String::from);
            let ret: Value = match f {
                "launch" => match d.launch(&mut w, h, arg(0)["command"] == true) {
                    LaunchStep::Done(v) => json!(v),
                    LaunchStep::SetActive => {
                        active_after = Some("tomcat".into());
                        Value::Null
                    }
                    s @ (LaunchStep::Control | LaunchStep::ControlThen) => {
                        // crafts.control('tomcat', 0, 'command'): enter, the previous craft's exit, the switch
                        let ok = Craft::enter(&mut d, &mut w, h, 0, From::Command).unwrap();
                        if ok {
                            if active == Some("heli") {
                                w.check("heliExit", json!(["tomcat"]));
                            }
                            active_after = Some("tomcat".into());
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
                "setSeat" => json!(Craft::set_seat(&mut d, &mut w, arg(0).as_u64().unwrap() as usize).unwrap()),
                "exit" => {
                    let a0 = arg(0);
                    let next = match a0.as_str() {
                        Some("self") => Some("tomcat"),
                        o => o,
                    };
                    Craft::exit(&mut d, &mut w, h, next).unwrap();
                    Value::Null
                }
                "canExit" => json!(d.can_exit_msg(&w)),
                "exitSpots" => json!(d.exit_spots(seat).into_iter().map(frame_json).collect::<Vec<_>>()),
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
            let (tomcats, mat, down_t) = (w.tomcats, w.mat, w.down_t);
            acc = w.r.finish();
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            if f == "launch" {
                acc.json(&json!(active_after), &c["activeAfter"], &format!("{at} active"));
            }
            let a = &c["after"];
            let mut want = a["P"].clone();
            let wj = want.as_object_mut().unwrap().remove("J").unwrap();
            want.as_object_mut().unwrap().remove("autopilot");
            acc.json(&state_json(&d.tp), &want, &at);
            jet_cmp(&mut acc, &d.tp.a, &wj, &at);
            acc.json(&park_json(&d.park), &a["park"], &format!("{at} park"));
            acc.json(&json!({ "tomcats": tomcats, "mat": mat, "tomcatDownT": down_t }), &a["G"], &format!("{at} G"));
            acc.eq(d.wing.is_some(), a["wing"].is_object(), || format!("{at} wing"));
            if let (Some(p), true) = (&d.wing, a["wing"].is_object()) {
                wingkit::wing_cmp(&mut acc, p, &d.tp.a, "TOMCAT", &a["wing"], &at);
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
    assert!(acc.report(), "tomcatcraft differs from the JS");
}
