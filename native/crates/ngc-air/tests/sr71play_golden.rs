//! ngc-air's player SR-71A (`sr71play`) against the JS: native/golden/air/sr71play.json.gz (exporter
//! tools/golden/air/sr71play.mjs). Every record is one call of the layer's API from the recorded state (the layer, the
//! sim with its generator, the damage model) with the recorded keys, HOTAS and host: the test compares the state
//! after it, the result, every host call in order with its arguments, the dice drawn, and after a kept update what
//! `render` hands the cockpit. The sim's and the damage model's loaders are sr71_golden.rs's and
//! sr71damage_golden.rs's. `cargo test -p ngc-air --test sr71play_golden -- --nocapture`
#![recursion_limit = "512"]
#![allow(dead_code)]

mod sr71layer;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use serde_json::json;
use sr71layer::play;
use sr71layer::*;
use std::collections::VecDeque;

/// The host of one record: the ground, the hooks answered from the record in order, the dice.
struct Host {
    g: f64,
    water: bool,
    hooks: VecDeque<Value>,
    draws: VecDeque<f64>,
    names: Vec<String>,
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
            self.bad(format!("the port called {name}, the JS called {h}"));
            return None;
        }
        Some(h)
    }
    fn json(&mut self, got: &Value, want: &Value, what: &str) {
        let at = format!("{} {what}", self.at);
        self.acc.json(got, want, &at);
    }
}
impl Sr71World for Host {
    fn ground_y(&self, _x: f64, _z: f64) -> f64 {
        self.g
    }
    fn water(&self, _x: f64, _z: f64) -> bool {
        self.water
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
        if let Some(h) = self.next("say") {
            self.json(&json!([text, secs]), &json!([h[1], h[2]]), "say");
        }
    }
    fn feed(&mut self, text: &str, kind: &str) {
        if let Some(h) = self.next("feed") {
            self.json(&json!([text, kind]), &json!([h[1], h[2]]), "feed");
        }
    }
    fn recon_targets(&mut self) -> Option<Vec<ReconTarget>> {
        if !self.names.iter().any(|n| n == "reconTargets") {
            return None;
        }
        let h = self.next("reconTargets")?;
        Some(h[1].as_array().unwrap().iter().map(tgt_of).collect())
    }
    fn on_recon(&mut self, found: &[ReconTarget], pass: &PassInfo) {
        if let Some(h) = self.next("onRecon") {
            let got = json!([found.iter().map(tgt_json).collect::<Vec<_>>(),
                { "from": pass.from, "to": pass.to, "swath": pass.swath, "t": pass.t }]);
            self.json(&got, &json!([h[1], h[2]]), "onRecon");
        }
    }
    fn sam_sites(&mut self) -> Option<Vec<SamSite>> {
        if !self.names.iter().any(|n| n == "samSites") {
            return None;
        }
        let h = self.next("samSites")?;
        Some(h[1].as_array().unwrap().iter().map(site_of).collect())
    }
    fn sam_launch(&mut self, site: &SamSite, pos: Vector3, boost: f64, sustain: f64) -> Launch {
        if !self.names.iter().any(|n| n == "samLaunch") {
            return Launch::NoHook;
        }
        let Some(h) = self.next("samLaunch") else { return Launch::Refused };
        self.json(&json!([site.id, vj(pos), boost, sustain]), &json!([h[1], h[2], h[3], h[4]]), "samLaunch");
        if h[5].is_object() { Launch::Fired { p: v3(&h[5]["p"]), dir: v3(&h[5]["dir"]) } } else { Launch::Refused }
    }
    fn on_lost(&mut self, why: &str) {
        if let Some(h) = self.next("onLost") {
            self.json(&json!(why), &h[1], "onLost");
        }
    }
    fn on_event(&mut self, e: &Event) {
        if let Some(h) = self.next("onEvent") {
            self.json(&json!([e.e, e.k]), &json!([h[1], h[2]]), "onEvent");
        }
    }
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/sr71play.json");
    let mut acc = Acc::new("sr71play (state after, results, host calls, cockpit data)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let names: Vec<String> =
            case["input"]["hooks"].as_array().unwrap().iter().map(|h| h.as_str().unwrap().into()).collect();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let mut p = load(&c["before"]);
            let inp = &c["in"];
            let mut w = Host {
                g: f64_of(&inp["world"]["g"]),
                water: b(&inp["world"]["water"]),
                hooks: c["hooks"].as_array().unwrap().iter().cloned().collect(),
                draws: f64s(&c["draws"]).into(),
                names: names.clone(),
                acc,
                at: at.clone(),
            };
            let args = c["args"].as_array().unwrap();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
            let ret: Value = match f {
                "update" => {
                    let held: Vec<&str> = inp["keys"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                    let si = Sr71Input {
                        keys: Sr71Keys::from_codes(&held),
                        hotas: if inp["ctl"].is_null() { None } else { Some(play::hotas(&inp["ctl"])) },
                        inactive: arg(1)["active"] == false,
                        override_ctl: if c["override"].is_object() { Some(ctl_of(&c["override"])) } else { None },
                    };
                    p.update(&mut w, f64_of(&arg(0)), &si);
                    Value::Null
                }
                "cmd" => {
                    p.cmd(&mut w, arg(0).as_str().unwrap());
                    Value::Null
                }
                "key" => json!(p.key(&mut w, arg(0).as_str().unwrap(), arg(1)["shiftKey"] == true)),
                "hurt" => {
                    let at = if arg(2).is_array() { Some(arr::<3>(&arg(2))) } else { None };
                    let why = arg(1);
                    json!(p.hurt(&mut w, f64_of(&arg(0)), why.as_str(), at))
                }
                "placeOnGround" => {
                    p.place_on_ground(
                        f64_of(&arg(0)),
                        f64_of(&arg(1)),
                        f64_of(&arg(2)),
                        opt(&arg(3)).unwrap_or(0.0),
                        &place_opts(&arg(4)),
                    );
                    json!("P")
                }
                "placeInAir" => {
                    p.place_in_air(
                        f64_of(&arg(0)),
                        f64_of(&arg(1)),
                        f64_of(&arg(2)),
                        opt(&arg(3)).unwrap_or(0.0),
                        &place_opts(&arg(4)),
                    );
                    json!("P")
                }
                "reconStatus" => json!(p.recon_status()),
                "reconSources" => json!(p.recon_sources()),
                "samSoon" => {
                    p.sam_soon();
                    Value::Null
                }
                "lose" => {
                    p.lose(&mut w, arg(0).as_str().unwrap());
                    Value::Null
                }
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
            let wa = want.as_object_mut().unwrap().remove("A").unwrap();
            let wd = want.as_object_mut().unwrap().remove("D").unwrap();
            acc.json(&state_json(&p), &want, &at);
            acc.json(&dstate_json(&p.dmg), &wd, &format!("{at} D"));
            sim_cmp(&mut acc, &p.a, &wa, &at);
            if c["extra"].is_object() {
                let x = p.extra();
                let got = json!({ "brg": x.brg, "wptNm": x.wpt_nm, "wptRel": x.wpt_rel, "time": x.time, "sched": x.sched, "recon": x.recon,
                    "reconOk": x.recon_ok, "film": x.film, "filmRemain": x.film_remain, "caution": x.caution,
                    "map": { "x": x.map_x, "z": x.map_z, "bound": x.map_bound, "range": x.map_range, "swath": x.swath } });
                acc.json(&got, &c["extra"], &format!("{at} extra"));
            }
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "sr71play differs from the JS");
}
