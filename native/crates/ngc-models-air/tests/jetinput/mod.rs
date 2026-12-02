//! The F/A-18A cockpit's update arguments as tools/golden/models/_support/jetcockpit-script.mjs records them (`J` with
//! its quaternion, `ctl`, `S`), read into the port's input types; shared by tests/jetupdate.rs and
//! tests/canvas_jetcockpit.rs.
#![allow(dead_code)]

use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Value, f64s};
use ngc_models_air::jetupdate::{
    JetAirframe, JetCarrier, JetContact, JetControls, JetEngine, JetPanel, JetRwr, JetSeeker, JetSurf, JetTarget,
    JetWpt,
};
use ngc_models_air::rwrscope::RwrThreat;

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("{k}: a number"))
}
fn b(v: &Value, k: &str) -> bool {
    v[k].as_bool().unwrap_or_else(|| panic!("{k}: a boolean"))
}
fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_else(|| panic!("{k}: a string")).to_string()
}
fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}
fn bools(v: &Value) -> Vec<bool> {
    v.as_array().unwrap().iter().map(|x| x.as_bool().unwrap()).collect()
}

pub fn airframe(a: &Value) -> JetAirframe {
    let q = f64s(&a["q"]);
    let eng = |e: &Value| JetEngine {
        n: f(e, "n"),
        egt: f(e, "egt"),
        ff: f(e, "ff"),
        nozzle: f(e, "nozzle"),
        oil: f(e, "oil"),
        thrust: f(e, "thrust"),
    };
    let sf = &a["surf"];
    JetAirframe {
        q: Quaternion::new(q[0], q[1], q[2], q[3]),
        pos: v3(&a["pos"]),
        vel: v3(&a["vel"]),
        tas: f(a, "tas"),
        eas: f(a, "eas"),
        mach: f(a, "mach"),
        nz: f(a, "nz"),
        nz_max: a["nzMax"].as_f64(),
        alpha: f(a, "alpha"),
        canopy: f(a, "canopy"),
        canopy_cmd: b(a, "canopyCmd"),
        gear: f(a, "gear"),
        gear_cmd: b(a, "gearCmd"),
        hook_cmd: b(a, "hookCmd"),
        hook: f(a, "hook"),
        flap_sel: a["flapSel"].as_u64().unwrap() as usize,
        cas: b(a, "cas"),
        cas_active: b(a, "casActive"),
        pa: b(a, "pa"),
        limiter: b(a, "limiter"),
        on_ground: b(a, "onGround"),
        wire: b(a, "wire"),
        trap_wire: f(a, "trapWire"),
        cat: a["cat"].as_str().map(str::to_string),
        surf: JetSurf {
            lef: f(sf, "lef"),
            flap: f(sf, "flap"),
            ail: f(sf, "ail"),
            rud: f(sf, "rud"),
            stab: f(sf, "stab"),
            brake: f(sf, "brake"),
        },
        eng: [eng(&a["eng"][0]), eng(&a["eng"][1])],
        fuel: f(a, "fuel"),
        mass: f(a, "mass"),
        aam: bools(&a["stores"]["aam"]),
        bomb: bools(&a["stores"]["bomb"]),
        gun: f(a, "gun"),
        launch_bar: b(a, "launchBar"),
    }
}

pub fn controls(c: &Value) -> JetControls {
    JetControls {
        pitch: f(c, "pitch"),
        roll: f(c, "roll"),
        yaw: f(c, "yaw"),
        throttle: (!c["throttle"].is_null()).then(|| {
            let t = f64s(&c["throttle"]);
            [t[0], t[1]]
        }),
        brake_l: f(c, "brakeL"),
        brake_r: f(c, "brakeR"),
    }
}

pub fn panel(v: &Value) -> JetPanel {
    let opt = |k: &str| (!v[k].is_null()).then(|| &v[k]);
    JetPanel {
        power: b(v, "power"),
        batt_power: b(v, "battPower"),
        batt: b(v, "batt"),
        apu: s(v, "apu"),
        crank: f(v, "crank"),
        caut_lights: strs(&v["cautLights"]),
        ddi_cautions: strs(&v["ddiCautions"]),
        ufc_opt: strs(&v["ufcOpt"]),
        flicker: b(v, "flicker"),
        mode: s(v, "mode"),
        arm: b(v, "arm"),
        agl: f(v, "agl"),
        bingo: f(v, "bingo"),
        fcs_ok: b(&v["dmg"], "fcsOk"),
        tgt: opt("tgt").map(|t| JetTarget {
            name: s(t, "name"),
            pos: v3(&t["pos"]),
            range: f(t, "range"),
            lock: b(t, "lock"),
            shoot: t["shoot"].as_bool(),
        }),
        seeker: opt("seeker").map(|t| JetSeeker { dir: v3(&t["dir"]), locked: b(t, "locked") }),
        pipper: opt("pipper").map(v3),
        ccip: opt("ccip").map(v3),
        carrier: opt("carrier").map(|c| JetCarrier {
            pos: v3(&c["pos"]),
            dist: f(c, "dist"),
            brg: f(c, "brg"),
            icls: (!c["icls"].is_null()).then(|| [f(&c["icls"], "gs"), f(&c["icls"], "loc")]),
        }),
        radar_range: f(&v["radar"], "range"),
        contacts: v["radar"]["contacts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| JetContact {
                az: f(k, "az"),
                range: f(k, "range"),
                ship: b(k, "ship"),
                locked: b(k, "locked"),
                alt: s(k, "alt"),
            })
            .collect(),
        wpt: opt("wpt").map(|w| JetWpt { name: s(w, "name"), brg: f(w, "brg"), dist: f(w, "dist") }),
        master_caution: b(v, "masterCaution"),
        fire: [v["fire"][0].as_bool().unwrap(), v["fire"][1].as_bool().unwrap()],
        lights: b(v, "lights"),
        pbrake: b(v, "pbrake"),
        warn: v["warn"].as_str().map(str::to_string),
        hover: v["hover"].as_str().map(str::to_string),
        rwr: opt("rwr").map(|r| JetRwr {
            threats: r["threats"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| RwrThreat {
                    kind: s(t, "kind"),
                    brg: f(t, "brg"),
                    lock: f(t, "lock"),
                    locked: b(t, "locked"),
                    firing: b(t, "firing"),
                })
                .collect(),
            locked: b(r, "locked"),
            launch: b(r, "launch"),
            laser: b(r, "laser"),
        }),
        cm: opt("cm").map(|c| (f(c, "flare"), f(c, "chaff"), c["queue"].as_u64().unwrap() as usize)),
        ufc: v["ufc"].as_str().map(str::to_string),
    }
}
