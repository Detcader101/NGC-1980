//! The F-14A cockpit's update arguments as tools/golden/models/_support/tomcatcockpit-script.mjs records them
//! (`A` with its quaternion, `ctl`, `S`), read into the port's input types; shared by tests/tomcatupdate.rs and
//! tests/canvas_tomcatcockpit.rs.
#![allow(dead_code)]

use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Value, f64s};
use ngc_models_air::tomcatupdate::{
    TcAirframe, TcCarrier, TcControls, TcEngine, TcRwr, TcSeeker, TcStart, TcSweep, TcTarget, TcTrack, TcWpt,
    TomcatPanel,
};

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
fn bools<const N: usize>(v: &Value) -> [bool; N] {
    let a: Vec<bool> = v.as_array().unwrap().iter().map(|x| x.as_bool().unwrap()).collect();
    a.try_into().unwrap()
}

pub fn airframe(a: &Value) -> TcAirframe {
    let q = f64s(&a["q"]);
    let eng = |e: &Value| TcEngine {
        n: f(e, "n"),
        egt: f(e, "egt"),
        ff: f(e, "ff"),
        ab: f(e, "ab"),
        nozzle: f(e, "nozzle"),
        oil: f(e, "oil"),
    };
    TcAirframe {
        q: Quaternion::new(q[0], q[1], q[2], q[3]),
        pos: v3(&a["pos"]),
        vel: v3(&a["vel"]),
        tas: f(a, "tas"),
        eas: f(a, "eas"),
        mach: f(a, "mach"),
        nz: f(a, "nz"),
        alpha: f(a, "alpha"),
        sweep: f(a, "sweep"),
        flap: f(&a["surf"], "flap"),
        lef: f(&a["surf"], "lef"),
        eng: [eng(&a["eng"][0]), eng(&a["eng"][1])],
        gear: f(a, "gear"),
        gear_cmd: b(a, "gearCmd"),
        hook_cmd: b(a, "hookCmd"),
        hook: f(a, "hook"),
        flap_sel: b(a, "flapSel"),
        canopy: f(a, "canopy"),
        canopy_cmd: b(a, "canopyCmd"),
        on_ground: b(a, "onGround"),
        wire: b(a, "wire"),
        trap_wire: f(a, "trapWire"),
        cat: a["cat"].as_str().map(str::to_string),
        fuel: f(a, "fuel"),
    }
}

pub fn controls(c: &Value) -> TcControls {
    TcControls {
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

pub fn panel(v: &Value) -> TomcatPanel {
    let opt = |k: &str| (!v[k].is_null()).then(|| &v[k]);
    TomcatPanel {
        seat: v["seat"].as_u64().unwrap() as usize,
        power: b(v, "power"),
        ess: b(v, "ess"),
        ss: TcStart { thr_off: bools(&v["ss"]["thrOff"]), crank: s(&v["ss"], "crank"), gen_on: bools(&v["ss"]["gen"]) },
        sas_ch: bools(&v["sasCh"]),
        dump: b(v, "dump"),
        flicker: b(v, "flicker"),
        avionics: f(v, "avionics"),
        mode: s(v, "mode"),
        arm: b(v, "arm"),
        wpn: s(v, "wpn"),
        count: f(v, "count"),
        agl: f(v, "agl"),
        bingo: f(v, "bingo"),
        tgt: opt("tgt").map(|t| TcTarget {
            pos: v3(&t["pos"]),
            range: f(t, "range"),
            lock: b(t, "lock"),
            shoot: t["shoot"].as_bool(),
        }),
        seeker: opt("seeker").map(|t| TcSeeker { dir: v3(&t["dir"]), locked: b(t, "locked") }),
        pipper: opt("pipper").map(v3),
        carrier: opt("carrier").map(|c| TcCarrier {
            pos: v3(&c["pos"]),
            dist: f(c, "dist"),
            brg: f(c, "brg"),
            icls: (!c["icls"].is_null()).then(|| [f(&c["icls"], "gs"), f(&c["icls"], "loc")]),
        }),
        tracks: v["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| TcTrack {
                n: f(t, "n"),
                brg: f(t, "brg"),
                range: f(t, "range"),
                az: f(t, "az"),
                ship: b(t, "ship"),
                vrel_hdg: f(&t["vrel"], "hdg"),
                vrel_spd: f(&t["vrel"], "spd"),
                alt: s(t, "alt"),
                name: s(t, "name"),
                hooked: b(t, "hooked"),
                locked: b(t, "locked"),
            })
            .collect(),
        lock: b(v, "lock"),
        tid_range: f(v, "tidRange"),
        wpt: opt("wpt").map(|w| TcWpt { name: s(w, "name"), brg: f(w, "brg"), dist: f(w, "dist") }),
        cautions: v["cautions"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect(),
        master_caution: b(v, "masterCaution"),
        fire: bools(&v["fire"]),
        lights: b(v, "lights"),
        pbrake: b(v, "pbrake"),
        hover: v["hover"].as_str().map(str::to_string),
        sweep: TcSweep {
            mode: s(&v["sweep"], "mode"),
            cmd: f(&v["sweep"], "cmd"),
            handle: f(&v["sweep"], "handle"),
            thumb: f(&v["sweep"], "thumb"),
        },
        afcs: s(v, "afcs"),
        hsd_mode: s(v, "hsdMode"),
        gmax: v["gmax"].as_f64(),
        gmin: v["gmin"].as_f64(),
        rwr: v["rwr"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| TcRwr {
                brg: f(t, "brg"),
                r: f(t, "r"),
                sym: s(t, "sym"),
                lock: b(t, "lock"),
                launch: b(t, "launch"),
            })
            .collect(),
        rwr_launch: b(v, "rwrLaunch"),
        cm: opt("cm").map(|c| [f(c, "flare"), f(c, "chaff")]),
        wheels: b(v, "wheels"),
        alt_low: b(v, "altLow"),
        shaker: f(v, "shaker"),
        stall_cue: v["stallCue"].as_str().map(str::to_string),
        stby_off: b(v, "stbyOff"),
        cmd_sel: v["cmdSel"].as_str().map(str::to_string),
    }
}
