//! ngc-air's AI transport brain and hands against the JS: native/golden/air/transportai.json (exporter
//! tools/golden/air/transportai.mjs). Every AI record is one `AI.step` from a recorded state in the recorded dev world,
//! the hooks answering as they answered; every hands record one `flyCH46` / `flyMV22` call.
//! `cargo test -p ngc-air --test transportai_golden -- --nocapture`

mod devworld;

use devworld::DevWorld;
use ngc_air::rotary::ch46::Ch46;
use ngc_air::rotary::ch46ai::{CH46_AI, fly_ch46};
use ngc_air::rotary::mv22::{MV22_PILOT, Mv22};
use ngc_air::rotary::mv22ai::{MV22_AI, fly_mv22, tilt_cmd};
use ngc_air::rotary::pilot::{CH46_PILOT, Integrators, Pilot, State, Stick};
use ngc_air::rotary::tiltpilot::{TiltCtl, TiltI, TiltPilot};
use ngc_air::rotary::transportai::{
    LandedAt, Phase, SimView, Spot, TCmd, Target, Track, TransportAi, TransportHooks, WaveoffLine,
};
use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use std::collections::VecDeque;

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn state(s: &Value) -> State {
    let n = |k: &str| f64_of(&s[k]);
    State {
        yaw: n("yaw"),
        pitch: n("pitch"),
        roll: n("roll"),
        vx: n("vx"),
        vy: n("vy"),
        vz: n("vz"),
        vf: n("vf"),
        vr: n("vr"),
        p: n("p"),
        q: n("q"),
        r: n("r"),
        x: n("x"),
        y: n("y"),
        z: n("z"),
    }
}
fn target(t: &Value) -> Option<Target> {
    if t.is_null() {
        return None;
    }
    Some(Target {
        x: f64_of(&t["x"]),
        y: opt(&t["y"]).unwrap_or(f64::NAN),
        z: f64_of(&t["z"]),
        hdg: opt(&t["hdg"]),
        vx: opt(&t["vx"]),
        vz: opt(&t["vz"]),
        vy: opt(&t["vy"]),
        vx0: opt(&t["vx0"]),
        vz0: opt(&t["vz0"]),
    })
}
fn tcmd(c: &Value) -> TCmd {
    let o = |k: &str| opt(&c[k]);
    TCmd {
        vx: o("vx"),
        vz: o("vz"),
        vy: o("vy"),
        hdg: o("hdg"),
        ax: o("ax"),
        az: o("az"),
        speed: o("speed"),
        dist: o("dist"),
        closing: o("closing"),
        h_des: o("hDes"),
        tilt: o("tilt"),
        a_max: o("aMax"),
        coll_fix: o("collFix"),
        pitch: o("pitch"),
        roll: o("roll"),
        ground: c["ground"].as_bool().unwrap_or(false),
        turning: c["turning"].as_bool().unwrap_or(false),
    }
}
fn cmd_nums(c: &TCmd, v: &mut Vec<f64>, f: &mut Vec<String>) {
    let all = [
        c.vx, c.vz, c.vy, c.hdg, c.ax, c.az, c.speed, c.dist, c.closing, c.h_des, c.tilt, c.a_max, c.coll_fix, c.pitch,
        c.roll,
    ];
    f.push(format!("cmd {:?} ground {} turning {}", all.map(|x| x.is_some()), c.ground, c.turning));
    v.extend(all.into_iter().flatten());
}
fn load_ai(s: &Value, kind: &str) -> TransportAi {
    let mut ai = TransportAi::new(if kind == "ch46" { CH46_AI } else { MV22_AI });
    ai.phase = Phase::parse(s["phase"].as_str().unwrap());
    ai.t = f64_of(&s["t"]);
    ai.t_all = f64_of(&s["tAll"]);
    ai.cmd = tcmd(&s["cmd"]);
    let ta = &s["ta"];
    ai.ta = Track {
        vx: f64_of(&ta["vx"]),
        vz: f64_of(&ta["vz"]),
        ax: f64_of(&ta["ax"]),
        az: f64_of(&ta["az"]),
        ok: ta["ok"].as_bool().unwrap(),
    };
    ai.log =
        s["log"].as_array().unwrap().iter().map(|l| (f64_of(&l[0]), Phase::parse(l[1].as_str().unwrap()))).collect();
    ai.gate_off = s["gateOff"].as_bool().unwrap();
    ai.wo_log = s["woLog"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| WaveoffLine {
            why: why(l[0].as_str().unwrap()),
            dist: f64_of(&l[1]),
            rel: f64_of(&l[2]),
            closing: f64_of(&l[3]),
            high: f64_of(&l[4]),
        })
        .collect();
    ai.chk = opt(&s["chk"]);
    ai.waveoffs = opt(&s["waveoffs"]);
    ai.wo_hdg = opt(&s["woHdg"]);
    ai.c0 = opt(&s["c0"]);
    ai.why = s["why"].as_str().map(why);
    ai.spot = if s["spot"].is_object() {
        Some(Spot { x: f64_of(&s["spot"]["x"]), z: f64_of(&s["spot"]["z"]), hdg: opt(&s["spot"]["hdg"]) })
    } else {
        None
    };
    ai.landed_at = if s["landedAt"].is_object() {
        let l = &s["landedAt"];
        Some(LandedAt { x: f64_of(&l["x"]), z: f64_of(&l["z"]), off: f64_of(&l["off"]), t: f64_of(&l["t"]) })
    } else {
        None
    };
    ai
}
fn why(s: &str) -> &'static str {
    match s {
        "high" => "high",
        "fast" => "fast",
        "fouled" => "fouled",
        o => panic!("why {o}"),
    }
}
fn ai_nums(a: &TransportAi) -> (Vec<f64>, Vec<String>) {
    let mut v = vec![a.t, a.t_all, a.ta.vx, a.ta.vz, a.ta.ax, a.ta.az];
    let mut f = vec![format!("{:?} gate {} why {:?} ok {}", a.phase, a.gate_off, a.why, a.ta.ok)];
    cmd_nums(&a.cmd, &mut v, &mut f);
    for (t, p) in &a.log {
        v.push(*t);
        f.push(format!("{p:?}"));
    }
    for w in &a.wo_log {
        v.extend([w.dist, w.rel, w.closing, w.high]);
        f.push(w.why.into());
    }
    let os = [a.chk, a.waveoffs, a.wo_hdg, a.c0];
    f.push(format!("opt {:?}", os.map(|x| x.is_some())));
    v.extend(os.into_iter().flatten());
    if let Some(s) = a.spot {
        v.extend([s.x, s.z]);
        f.push(format!("spot hdg {}", s.hdg.is_some()));
        v.extend(s.hdg);
    }
    if let Some(l) = a.landed_at {
        v.extend([l.x, l.z, l.off, l.t]);
    }
    f.push(format!("spot {} landed {}", a.spot.is_some(), a.landed_at.is_some()));
    (v, f)
}

/// The hooks answering as the JS's answered, in order.
struct RecHooks {
    q: VecDeque<(String, Value)>,
}
impl RecHooks {
    fn take(&mut self, name: &str) -> Option<Value> {
        if self.q.front().is_some_and(|x| x.0 == name) { self.q.pop_front().map(|x| x.1) } else { None }
    }
}
impl TransportHooks for RecHooks {
    fn lz(&mut self) -> Option<Target> {
        target(&self.take("lz").expect("lz() not called by the JS here"))
    }
    fn home(&mut self) -> Option<Target> {
        self.take("home").and_then(|t| target(&t))
    }
    fn board(&mut self, _ai: &TransportAi, _dt: f64) -> Option<bool> {
        self.take("board").map(|v| v.as_bool().unwrap())
    }
    fn unload(&mut self, _ai: &TransportAi, _dt: f64) -> bool {
        self.take("unload").expect("unload() not called by the JS here").as_bool().unwrap()
    }
    fn parked(&mut self, _ai: &TransportAi) {
        self.take("parked");
    }
    fn fouled(&mut self) -> bool {
        self.take("fouled").is_some_and(|v| v.as_bool().unwrap())
    }
    fn waveoff(&mut self, _ai: &TransportAi) {
        self.take("waveoff");
    }
}

#[test]
fn every_recorded_ai_step() {
    let g = Golden::load("air/transportai.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut hook_calls) = (0, 0);
    let mut phases = std::collections::BTreeMap::new();
    for case in g.cases() {
        let kind = case["input"]["kind"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        for (k, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{name}#{k}");
            let d: Vec<[f64; 5]> = s["decks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| ["x", "z", "yaw", "sp", "w"].map(|k| f64_of(&d[k])))
                .collect();
            let world = DevWorld::with_decks([d[0], d[1]]);
            let st = state(&s["st"]);
            let sv = &s["sim"];
            let sim = SimView {
                agl: f64_of(&sv["agl"]),
                landed: sv["landed"].as_bool().unwrap(),
                contacts: f64_of(&sv["contacts"]),
                coll: opt(&sv["coll"]),
            };
            let mut ai = load_ai(&s["before"], kind);
            *phases.entry(ai.phase.as_str()).or_insert(0) += 1;
            let q: VecDeque<(String, Value)> = s["hooks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| (h[0].as_str().unwrap().to_string(), h[1].clone()))
                .collect();
            hook_calls += q.len();
            let mut hooks = RecHooks { q };
            let cmd = ai.step(&st, &sim, f64_of(&s["dt"]), &world, &mut hooks);
            assert!(hooks.q.is_empty(), "{at}: hooks the JS called and the port did not: {:?}", hooks.q);
            let wa = load_ai(&s["after"], kind);
            let (gv, gf) = ai_nums(&ai);
            let (wv, wf) = ai_nums(&wa);
            assert_eq!(gf, wf, "{at}: AI flags");
            got.extend(gv);
            want.extend(wv);
            let (mut gv, mut gf, mut wv, mut wf) = (vec![], vec![], vec![], vec![]);
            cmd_nums(&cmd, &mut gv, &mut gf);
            cmd_nums(&tcmd(&s["cmd"]), &mut wv, &mut wf);
            assert_eq!(gf, wf, "{at}: command flags");
            got.extend(gv);
            want.extend(wv);
        }
    }
    println!("{n} AI steps ({hook_calls} hook calls), from phases {phases:?}");
    compare("transport AI steps (state after, command)", &got, &want, Tol::DEFAULT).assert_ok();
}

fn integrators(i: &Value) -> Integrators {
    let n = |k: &str| f64_of(&i[k]);
    Integrators { lon: n("lon"), lat: n("lat"), ped: n("ped"), coll: n("coll"), th: n("th"), ph: n("ph") }
}
fn stick(c: &Value) -> Stick {
    Stick { coll: f64_of(&c["coll"]), lon: f64_of(&c["lon"]), lat: f64_of(&c["lat"]), ped: f64_of(&c["ped"]) }
}
fn tilt_i(i: &Value) -> TiltI {
    let n = |k: &str| f64_of(&i[k]);
    TiltI {
        lon: n("lon"),
        lat: n("lat"),
        ped: n("ped"),
        tcl: n("tcl"),
        th: n("th"),
        ph: n("ph"),
        aoa: n("aoa"),
        tcl_a: n("tclA"),
    }
}
fn tilt_ctl(c: &Value) -> TiltCtl {
    let n = |k: &str| f64_of(&c[k]);
    TiltCtl {
        tcl: n("tcl"),
        lon: n("lon"),
        lat: n("lat"),
        ped: n("ped"),
        nac: n("nac"),
        gear: n("gear"),
        flap: n("flap"),
    }
}

#[test]
fn every_recorded_hands_call() {
    let g = Golden::load("air/transportai.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut ground) = (0, 0);
    for case in g.cases() {
        let kind = case["input"]["kind"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        for (k, r) in case["fly"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let g0 = got.len();
            let at = format!("{name}#{k}");
            let st = state(&r["st"]);
            let cmd = tcmd(&r["cmd"]);
            ground += cmd.ground as usize;
            let dt = f64_of(&r["dt"]);
            let (b, a, sf) = (&r["before"], &r["after"], &r["sim"]);
            let mut c_max = opt(&b["cMax"]);
            if kind == "ch46" {
                let mut s = Ch46::new(9.81);
                s.body.contacts = f64_of(&sf["contacts"]);
                s.c.coll = f64_of(&sf["coll"]);
                s.rf.power = f64_of(&sf["rf"]);
                s.ra.power = f64_of(&sf["ra"]);
                s.xmsn = f64_of(&sf["xmsn"]);
                let mut p = Pilot::new(CH46_PILOT);
                p.i = integrators(&b["i"]);
                p.ctl = stick(&b["ctl"]);
                p.th_t = f64_of(&b["thT"]);
                p.ph_t = f64_of(&b["phT"]);
                p.r_t = f64_of(&b["rT"]);
                let out = fly_ch46(&s, &mut p, &mut c_max, &st, &cmd, dt);
                let w = stick(&r["ctl"]);
                let wi = integrators(&a["i"]);
                let wc = stick(&a["ctl"]);
                assert_eq!(c_max.is_some(), !a["cMax"].is_null(), "{at}: cMax");
                for (x, y) in [
                    (out.coll, w.coll),
                    (out.lon, w.lon),
                    (out.lat, w.lat),
                    (out.ped, w.ped),
                    (p.i.lon, wi.lon),
                    (p.i.lat, wi.lat),
                    (p.i.ped, wi.ped),
                    (p.i.coll, wi.coll),
                    (p.i.th, wi.th),
                    (p.i.ph, wi.ph),
                    (p.ctl.coll, wc.coll),
                    (p.ctl.lon, wc.lon),
                    (p.ctl.lat, wc.lat),
                    (p.ctl.ped, wc.ped),
                    (p.th_t, f64_of(&a["thT"])),
                    (p.ph_t, f64_of(&a["phT"])),
                    (p.r_t, f64_of(&a["rT"])),
                    (c_max.unwrap_or(-9.0), opt(&a["cMax"]).unwrap_or(-9.0)),
                ] {
                    got.push(x);
                    want.push(y);
                }
            } else {
                let mut s = Mv22::new(9.81);
                s.body.contacts = f64_of(&sf["contacts"]);
                s.c.tcl = f64_of(&sf["tcl"]);
                s.r_r.power = f64_of(&sf["rR"]);
                s.r_l.power = f64_of(&sf["rL"]);
                s.live = opt(&sf["live"]);
                s.ias = f64_of(&sf["ias"]);
                s.nac = f64_of(&sf["nac"]);
                s.beta = f64_of(&sf["beta"]);
                s.fuel_kg = f64_of(&sf["fuelKg"]);
                s.payload = f64_of(&sf["payload"]);
                s.rho = f64_of(&sf["rho"]);
                let agl = f64_of(&sf["agl"]);
                let mut p = TiltPilot::new(MV22_PILOT);
                p.i = tilt_i(&b["i"]);
                p.ctl = tilt_ctl(&b["ctl"]);
                p.th_t = f64_of(&b["thT"]);
                p.ph_t = f64_of(&b["phT"]);
                p.nac_t = f64_of(&b["nacT"]);
                p.k = f64_of(&b["k"]);
                let out = fly_mv22(&s, &mut p, &mut c_max, &st, &cmd, dt, agl, false);
                if !cmd.ground {
                    // what the JS wrote on the command for the pilot
                    let tc = tilt_cmd(&cmd, agl);
                    let ca = &r["cmdAfter"];
                    assert_eq!(
                        (tc.nac.is_some(), tc.gear.is_some()),
                        (!ca["nac"].is_null(), !ca["gear"].is_null()),
                        "{at}"
                    );
                    got.extend([tc.nac.unwrap_or(-9.0), tc.gear.unwrap_or(-9.0), tc.agl.unwrap()]);
                    want.extend([
                        opt(&ca["nac"]).unwrap_or(-9.0),
                        opt(&ca["gear"]).unwrap_or(-9.0),
                        f64_of(&ca["agl"]),
                    ]);
                }
                let w = tilt_ctl(&r["ctl"]);
                let wi = tilt_i(&a["i"]);
                let wc = tilt_ctl(&a["ctl"]);
                assert_eq!(c_max.is_some(), !a["cMax"].is_null(), "{at}: cMax");
                let tn = |c: &TiltCtl| [c.tcl, c.lon, c.lat, c.ped, c.nac, c.gear, c.flap];
                let inn = |i: &TiltI| [i.lon, i.lat, i.ped, i.tcl, i.th, i.ph, i.aoa, i.tcl_a];
                got.extend(tn(&out));
                want.extend(tn(&w));
                got.extend(tn(&p.ctl));
                want.extend(tn(&wc));
                got.extend(inn(&p.i));
                want.extend(inn(&wi));
                got.extend([p.th_t, p.ph_t, p.nac_t, p.k, c_max.unwrap_or(-9.0)]);
                want.extend([
                    f64_of(&a["thT"]),
                    f64_of(&a["phT"]),
                    f64_of(&a["nacT"]),
                    f64_of(&a["k"]),
                    opt(&a["cMax"]).unwrap_or(-9.0),
                ]);
            }
            if std::env::var("TDEBUG").is_ok() {
                for i in g0..got.len() {
                    if !Tol::DEFAULT.ok(got[i], want[i]) {
                        println!("{at} ground {} [{}] got {} want {}", cmd.ground, i - g0, got[i], want[i]);
                        break;
                    }
                }
            }
        }
    }
    println!("{n} hands calls ({ground} on the ground)");
    compare("flyCH46 / flyMV22", &got, &want, Tol::DEFAULT).assert_ok();
}
