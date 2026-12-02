//! ngc-fx against the JS: native/golden/fx/fx.look.json (the RenderKit build) and fx.classic.json (?rk=0), exporters
//! tools/golden/fx/fx.mjs and fxclassic.mjs. Each case is a script of calls on createFx's object; `steps[k].state` is
//! the whole state after `steps[k].op`. The test loads `steps[k-1].state` (the JS's), positions the dice at the JS's
//! draw count, replays `steps[k].op` and compares with `steps[k].state`: one step from each recorded state.
//!
//! Tolerances: the `Float32Array` buffers `Tol::F32` (sines, cosines and exp are upstream of positions and velocities);
//! the `f64` state (decals, debris, emitters, the GPU slots, wind, shake) `Tol::DEFAULT`; counts, indices, flags and
//! the number of dice drawn exactly. `cargo test -p ngc-fx -- --nocapture` prints the bit-identical shares.

use ngc_core::dice::{Counted, Dice};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_fx::gamefx::{BurstSlot, FireSlot, Sys, Wash};
use ngc_fx::{
    Debris, Decal, DecalSpec, Decals, Emitter, EmitterId, ExplodeOpts, Follow, Fx, GameParticles, Host, Impact, Piece,
    Pool, Streaks,
};
use ngc_golden::{Acc, Golden, Tol};
use serde_json::Value;

// ---------------------------------------------------------------------------------------------------- the world

struct World {
    sea_x: f64,
    follows: Vec<Follow>,
    wash_t: f64,
}

impl Host for World {
    // tools/golden/fx/_support/run.mjs groundY / isWater / normalAt
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        if x < self.sea_x { -3.0 } else { 0.5 + x * 0.01 + z * 0.005 }
    }
    fn is_water(&self, x: f64, _z: f64) -> bool {
        x < self.sea_x
    }
    fn normal_at(&self, _x: f64, _z: f64) -> Vector3 {
        Vector3::new(-0.01, 1.0, -0.005).normalize()
    }
    fn follow(&self, key: u64) -> Option<Follow> {
        self.follows.get(key as usize).copied()
    }
}

// ---------------------------------------------------------------------------------------------------- reading a state

fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(s) if s == "Infinity" => f64::INFINITY,
        Value::String(s) if s == "-Infinity" => f64::NEG_INFINITY,
        Value::Null => f64::NAN,
        Value::Bool(b) => f64::from(u8::from(*b)),
        o => panic!("not a number: {o}"),
    }
}
fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(num(v)) }
}
fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn us(v: &Value) -> usize {
    v.as_u64().unwrap_or_else(|| panic!("not a count: {v}")) as usize
}
fn v3(v: &Value) -> [f64; 3] {
    [num(&v[0]), num(&v[1]), num(&v[2])]
}
fn hex(v: &Value) -> Vec<f32> {
    let s = v.as_str().unwrap_or_else(|| panic!("not hex: {v}")).as_bytes();
    let nib = |c: u8| (c as char).to_digit(16).unwrap() as u8;
    let bytes: Vec<u8> = s.chunks(2).map(|p| nib(p[0]) << 4 | nib(p[1])).collect();
    bytes.chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}
fn put(dst: &mut [f32], src: &[f32]) {
    dst[..src.len()].copy_from_slice(src);
}

fn load_pool(v: &Value, max: usize, additive: bool) -> Pool {
    let mut p = Pool::new(max, additive);
    p.n = us(&v["n"]);
    put(&mut p.p, &hex(&v["p"]));
    put(&mut p.v, &hex(&v["v"]));
    put(&mut p.col, &hex(&v["col"]));
    put(&mut p.size, &hex(&v["size"]));
    put(&mut p.life, &hex(&v["life"]));
    put(&mut p.l, &hex(&v["L"]));
    put(&mut p.s0, &hex(&v["s0"]));
    put(&mut p.s1, &hex(&v["s1"]));
    put(&mut p.rgb, &hex(&v["rgb"]));
    put(&mut p.a, &hex(&v["a"]));
    put(&mut p.grav, &hex(&v["grav"]));
    put(&mut p.drag, &hex(&v["drag"]));
    put(&mut p.wind, &hex(&v["wind"]));
    put(&mut p.heat, &hex(&v["heat"]));
    put(&mut p.hd, &hex(&v["hd"]));
    p
}

fn load_decal(v: &Value) -> Option<Decal> {
    if v.is_null() {
        return None;
    }
    Some(Decal {
        x: num(&v["x"]),
        y: num(&v["y"]),
        z: num(&v["z"]),
        size: num(&v["size"]),
        grow: num(&v["grow"]),
        a0: num(&v["a0"]),
        life: num(&v["life"]),
        tile: num(&v["tile"]),
        yaw: num(&v["yaw"]),
        n: (!v["n"].is_null()).then(|| {
            let n = v3(&v["n"]);
            Vector3::new(n[0], n[1], n[2])
        }),
        t: num(&v["t"]),
        fade_in: opt(&v["fadeIn"]),
        pow: opt(&v["pow"]),
        follow: v["follow"].as_u64(),
    })
}

fn load_decals(v: &Value, max: usize) -> Decals {
    let mut d = Decals::new(max);
    d.n = us(&v["n"]);
    d.next = us(&v["next"]);
    d.count = us(&v["count"]);
    d.items = v["items"].as_array().unwrap().iter().map(load_decal).collect();
    put(&mut d.ad, &hex(&v["ad"]));
    put(&mut d.m, &hex(&v["m"]));
    d
}

fn load_debris(v: &Value, max: usize) -> Debris {
    let mut d = Debris::new(max);
    d.next = us(&v["next"]);
    d.count = us(&v["count"]);
    d.items = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (!p.is_null()).then(|| Piece {
                x: num(&p["x"]),
                y: num(&p["y"]),
                z: num(&p["z"]),
                vx: num(&p["vx"]),
                vy: num(&p["vy"]),
                vz: num(&p["vz"]),
                rx: num(&p["rx"]),
                ry: num(&p["ry"]),
                rz: num(&p["rz"]),
                wx: num(&p["wx"]),
                wy: num(&p["wy"]),
                wz: num(&p["wz"]),
                sx: num(&p["sx"]),
                sy: num(&p["sy"]),
                sz: num(&p["sz"]),
                moving: flag(&p["moving"]),
                sink: num(&p["sink"]),
                smoky: flag(&p["smoky"]),
                sinking: flag(&p["sinking"]),
            })
        })
        .collect();
    put(&mut d.m, &hex(&v["m"]));
    put(&mut d.c, &hex(&v["c"]));
    d
}

fn load_streaks(v: &Value) -> Streaks {
    let mut s = Streaks::new(900);
    s.n = us(&v["n"]);
    put(&mut s.p, &hex(&v["p"]));
    put(&mut s.d, &hex(&v["d"]));
    put(&mut s.col, &hex(&v["col"]));
    put(&mut s.w, &hex(&v["w"]));
    put(&mut s.v, &hex(&v["v"]));
    put(&mut s.life, &hex(&v["life"]));
    put(&mut s.l, &hex(&v["L"]));
    put(&mut s.a0, &hex(&v["a0"]));
    put(&mut s.grav, &hex(&v["grav"]));
    put(&mut s.fade, &hex(&v["fade"]));
    s
}

/// A slot's emitter in the dump is its index in fx.emitters (-2: no longer in the list); ids here are indices.
const STALE: u64 = u64::MAX;
fn slot_ref(v: &Value) -> Option<EmitterId> {
    match v.as_i64() {
        None => None,
        Some(-2) => Some(EmitterId(STALE)),
        Some(i) => Some(EmitterId(i as u64)),
    }
}

fn load_sys(v: &Value) -> Sys {
    Sys {
        visible: flag(&v["visible"]),
        pos: v3(&v["pos"]),
        scale: num(&v["scale"]),
        size: num(&v["size"]),
        opacity: num(&v["opacity"]),
        time: num(&v["time"]),
    }
}

fn load_rk(v: &Value, reduced: bool) -> GameParticles {
    let mut g = GameParticles::new(reduced);
    g.t = num(&v["T"]);
    let c = v3(&v["cam"]);
    g.cam = Vector3::new(c[0], c[1], c[2]);
    g.fog_near = num(&v["fog"][0]);
    g.fog_far = num(&v["fog"][1]);
    g.next_burst = us(&v["nextBurst"]);
    for (i, f) in v["fires"].as_array().unwrap().iter().enumerate() {
        g.fires[i] = FireSlot {
            e: slot_ref(&f["e"]),
            op: num(&f["op"]),
            fire: load_sys(&f["fire"]),
            embers: load_sys(&f["embers"]),
        };
    }
    for (i, b) in v["bursts"].as_array().unwrap().iter().enumerate() {
        g.bursts[i] = BurstSlot { t0: num(&b["t0"]), life: num(&b["life"]), op: num(&b["op"]), s: load_sys(&b["s"]) };
    }
    let w = &v["wash"];
    g.wash = Wash {
        k: num(&w["k"]),
        level: num(&w["level"]),
        wet: flag(&w["wet"]),
        fed: flag(&w["fed"]),
        x: num(&w["x"]),
        y: num(&w["y"]),
        z: num(&w["z"]),
        dust: load_sys(&w["dust"]),
        spray: load_sys(&w["spray"]),
    };
    g
}

fn load_emitter(i: usize, e: &Value) -> Emitter {
    let chimney = e["kind"].as_str() == Some("chimney");
    Emitter {
        id: EmitterId(i as u64),
        x: num(&e["x"]),
        y: num(&e["y"]),
        z: num(&e["z"]),
        t: num(&e["t"]),
        smoulder: if e["smoulder"].is_null() { f64::NAN } else { num(&e["smoulder"]) },
        s: num(&e["s"]),
        acc: num(&e["acc"]),
        follow: e["follow"].as_u64(),
        ox: opt(&e["ox"]).unwrap_or(0.0),
        oy: opt(&e["oy"]).unwrap_or(0.0),
        oz: opt(&e["oz"]).unwrap_or(0.0),
        chimney,
        off: flag(&e["off"]),
        rk: e["rk"].as_u64().map(|r| r as usize),
        rk_d: opt(&e["rkD"]),
    }
}

/// The JS state as the port's structures, with what the comparison needs besides.
struct State {
    fx: Fx,
    calls: u64,
    hw_add: usize,
    hw_mix: usize,
    follows: Vec<Follow>,
    /// main.js Z.washT (absent = undefined, which the port's 0 stands for)
    wash_t: Option<f64>,
}

fn load(v: &Value, look: bool) -> State {
    let reduced = flag(&v["reducedMotion"]);
    let mut fx = Fx::new(look, reduced);
    fx.add = load_pool(&v["add"], 5000, true);
    fx.mix = load_pool(&v["mix"], 6000, false);
    fx.scorch = load_decals(&v["scorch"], 450);
    fx.water = load_decals(&v["water"], 900);
    fx.debris = load_debris(&v["debris"], 700);
    if look {
        fx.streaks = Some(load_streaks(&v["streaks"]));
        fx.casings = Some(load_debris(&v["casings"], 160));
        fx.rk = Some(load_rk(&v["rk"], reduced));
    }
    fx.emitters = v["emitters"].as_array().unwrap().iter().enumerate().map(|(i, e)| load_emitter(i, e)).collect();
    fx.next_id = fx.emitters.len() as u64;
    fx.time = num(&v["time"]);
    fx.dt_last = num(&v["dtLast"]);
    fx.shake = num(&v["shake"]);
    fx.wind = [num(&v["wind"][0]), num(&v["wind"][1])];
    let e = v3(&v["ear"]);
    fx.ear = Vector3::new(e[0], e[1], e[2]);
    let follows = v["follows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| Follow {
            x: num(&f["x"]),
            y: num(&f["y"]),
            z: num(&f["z"]),
            vx: num(&f["vx"]),
            vz: num(&f["vz"]),
            gone: flag(&f["gone"]),
        })
        .collect();
    State {
        fx,
        calls: v["calls"].as_u64().unwrap(),
        hw_add: us(&v["add"]["hw"]),
        hw_mix: us(&v["mix"]["hw"]),
        follows,
        wash_t: opt(&v["washT"]),
    }
}

// ---------------------------------------------------------------------------------------------------- the calls

fn a(op: &Value, i: usize) -> f64 {
    num(&op["a"][i])
}
fn a_or(op: &Value, i: usize, dflt: f64) -> f64 {
    op["a"].get(i).map_or(dflt, num)
}

fn opts(o: &Value) -> ExplodeOpts {
    if o.is_null() {
        return ExplodeOpts::default();
    }
    let b = |k: &str| o[k].as_bool();
    ExplodeOpts {
        debris: opt(&o["debris"]),
        crater: opt(&o["crater"]),
        shake: opt(&o["shake"]),
        fire: opt(&o["fire"]),
        dust: opt(&o["dust"]),
        heat: opt(&o["heat"]),
        soot: opt(&o["soot"]),
        color: o["color"].as_u64().map(|c| c as u32),
        slow: b("slow"),
        air: b("air"),
        oil: b("oil"),
    }
}

fn set_emitter(e: &mut Emitter, set: &Value) {
    let Some(m) = set.as_object() else { return };
    for (k, v) in m {
        match k.as_str() {
            "smoulder" => e.smoulder = num(v),
            "ox" => e.ox = num(v),
            "oy" => e.oy = num(v),
            "oz" => e.oz = num(v),
            "off" => e.off = flag(v),
            "t" => e.t = num(v),
            k => panic!("emitter field {k} not handled"),
        }
    }
}

fn apply(op: &Value, fx: &mut Fx, w: &mut World, d: &mut dyn Dice) {
    let f = op["f"].as_str().unwrap();
    match f {
        "init" => {}
        "repeat" => {
            for _ in 0..us(&op["n"]) {
                apply(&op["op"], fx, w, d);
            }
        }
        "seq" => {
            for o in op["ops"].as_array().unwrap() {
                apply(o, fx, w, d);
            }
        }
        "update" => fx.update(d, w, num(&op["dt"])),
        "clear" => fx.clear(),
        "flash" => fx.flash(d, a(op, 0), a(op, 1), a(op, 2), a(op, 3)),
        "hit" => fx.hit(d, w, op["kind"].as_str().unwrap(), a(op, 0), a(op, 1), a(op, 2), &opts(&op["o"])),
        "explode" => fx.explode(d, w, a(op, 0), a(op, 1), a(op, 2), a_or(op, 3, 1.0), &opts(&op["o"])),
        "explodeLook" => fx.explode_look(d, w, a(op, 0), a(op, 1), a(op, 2), a_or(op, 3, 1.0), &opts(&op["o"])),
        "muzzleLook" | "muzzle" => {
            let s = a_or(op, 6, 0.5);
            let args = (a(op, 0), a(op, 1), a(op, 2), a(op, 3), a(op, 4), a(op, 5));
            if f == "muzzle" {
                fx.muzzle(d, args.0, args.1, args.2, args.3, args.4, args.5, s);
            } else {
                fx.muzzle_look(d, args.0, args.1, args.2, args.3, args.4, args.5, s);
            }
        }
        "tracer" => {
            let col = (!op["col"].is_null()).then(|| v3(&op["col"]));
            let own = op["side"].as_i64() == Some(1);
            fx.tracer(d, col, own, a(op, 0), a(op, 1), a(op, 2), a(op, 3), a(op, 4), a(op, 5));
        }
        "casing" => fx.casing(d, a(op, 0), a(op, 1), a(op, 2), a(op, 3), a(op, 4), a(op, 5)),
        "burn" => {
            let id = fx.burn(a(op, 0), a(op, 1), a(op, 2), a(op, 3), a_or(op, 4, 1.0), op["follow"].as_u64());
            set_emitter(fx.emitter_mut(id).unwrap(), &op["set"]);
        }
        "chimney" => {
            let id = fx.chimney(a(op, 0), a(op, 1), a(op, 2), a_or(op, 3, 1.0));
            set_emitter(fx.emitter_mut(id).unwrap(), &op["set"]);
        }
        "emitter" => set_emitter(&mut fx.emitters[us(&op["i"])], &op["set"]),
        "follow" => {
            let i = us(&op["i"]);
            if i == w.follows.len() {
                w.follows.push(Follow::default());
            }
            let fo = &mut w.follows[i];
            for (k, v) in op["set"].as_object().unwrap() {
                match k.as_str() {
                    "x" => fo.x = num(v),
                    "y" => fo.y = num(v),
                    "z" => fo.z = num(v),
                    "vx" => fo.vx = num(v),
                    "vz" => fo.vz = num(v),
                    "gone" => fo.gone = flag(v),
                    k => panic!("follow field {k}"),
                }
            }
        }
        "splash" => fx.splash(d, a(op, 0), a(op, 1), a_or(op, 2, 1.0)),
        "impact" => {
            let kind = match op["kind"].as_str() {
                Some("ground") => Impact::Ground,
                Some("water") => Impact::Water,
                _ => Impact::Metal,
            };
            fx.impact(d, w, a(op, 0), a(op, 1), a(op, 2), kind);
        }
        "flak" => fx.flak(d, a(op, 0), a(op, 1), a(op, 2)),
        "wake" => fx.wake(d, a(op, 0), a(op, 1), a_or(op, 2, 1.0)),
        "trail" => fx.trail(d, a(op, 0), a(op, 1), a(op, 2), a_or(op, 3, 1.0)),
        "heliWash" => {
            let h = ngc_fx::Rotor {
                x: a(op, 0),
                z: a(op, 1),
                agl: num(&op["agl"]),
                rpm: num(&op["rpm"]),
                thrust: num(&op["thrust"]),
            };
            let mut wt = w.wash_t;
            ngc_fx::rotor_wash(fx, d, &*w, h, num(&op["dt"]), &mut wt);
            w.wash_t = wt;
        }
        "downwash" => fx.downwash(a(op, 0), a(op, 1), a(op, 2), a(op, 3), op["a"][4].as_bool().unwrap()),
        "decal" => {
            let s = &op["d"];
            let spec = DecalSpec {
                x: num(&s["x"]),
                y: num(&s["y"]),
                z: num(&s["z"]),
                size: num(&s["size"]),
                grow: opt(&s["grow"]),
                a: opt(&s["a"]),
                life: opt(&s["life"]),
                tile: num(&s["tile"]),
                yaw: opt(&s["yaw"]),
                n: (!s["n"].is_null()).then(|| {
                    let n = v3(&s["n"]);
                    Vector3::new(n[0], n[1], n[2])
                }),
                fade_in: opt(&s["fadeIn"]),
                pow: opt(&s["pow"]),
                follow: s["follow"].as_u64(),
            };
            match op["layer"].as_str() {
                Some("scorch") => fx.scorch.add(d, spec),
                _ => fx.water.add(d, spec),
            };
        }
        "ear" => fx.ear = Vector3::new(a(op, 0), a(op, 1), a(op, 2)),
        "view" => {
            let c = v3(&op["cam"]);
            fx.set_view(Vector3::new(c[0], c[1], c[2]), num(&op["fog"][0]), num(&op["fog"][1]));
        }
        f => panic!("op {f} not handled"),
    }
}

// ---------------------------------------------------------------------------------------------------- comparing

struct Cmp {
    f32s: Acc,
    f64s: Acc,
    exact: Acc,
}

impl Cmp {
    fn buf(&mut self, at: &str, got: &[f32], want: &[f32], n: usize) {
        for i in 0..n {
            self.f32s.num(got[i] as f64, want[i] as f64, || format!("{at}[{i}]"));
        }
    }
    fn f(&mut self, at: &str, got: f64, want: f64) {
        self.f64s.num(got, want, || at.to_string());
    }
    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, at: &str, got: T, want: T) {
        self.exact.eq(got, want, || at.to_string());
    }
    fn sys(&mut self, at: &str, g: &Sys, w: &Sys) {
        self.eq(&format!("{at}.visible"), g.visible, w.visible);
        for k in 0..3 {
            self.f(&format!("{at}.pos[{k}]"), g.pos[k], w.pos[k]);
        }
        self.f(&format!("{at}.scale"), g.scale, w.scale);
        self.f(&format!("{at}.size"), g.size, w.size);
        self.f(&format!("{at}.opacity"), g.opacity, w.opacity);
        self.f(&format!("{at}.time"), g.time, w.time);
    }
    fn pool(&mut self, at: &str, g: &Pool, w: &Pool, hw: usize) {
        self.eq(&format!("{at}.n"), g.n, w.n);
        let n = w.n.min(g.n);
        self.buf(&format!("{at}.p"), &g.p, &w.p, n * 3);
        self.buf(&format!("{at}.v"), &g.v, &w.v, n * 3);
        self.buf(&format!("{at}.col"), &g.col, &w.col, hw * 4);
        self.buf(&format!("{at}.size"), &g.size, &w.size, hw);
        self.buf(&format!("{at}.life"), &g.life, &w.life, n);
        self.buf(&format!("{at}.L"), &g.l, &w.l, n);
        self.buf(&format!("{at}.s0"), &g.s0, &w.s0, n);
        self.buf(&format!("{at}.s1"), &g.s1, &w.s1, n);
        self.buf(&format!("{at}.rgb"), &g.rgb, &w.rgb, n * 3);
        self.buf(&format!("{at}.a"), &g.a, &w.a, n);
        self.buf(&format!("{at}.grav"), &g.grav, &w.grav, n);
        self.buf(&format!("{at}.drag"), &g.drag, &w.drag, n);
        self.buf(&format!("{at}.wind"), &g.wind, &w.wind, n);
        self.buf(&format!("{at}.heat"), &g.heat, &w.heat, n);
        self.buf(&format!("{at}.hd"), &g.hd, &w.hd, n);
    }
    fn decals(&mut self, at: &str, g: &Decals, w: &Decals) {
        self.eq(&format!("{at}.n"), g.n, w.n);
        self.eq(&format!("{at}.next"), g.next, w.next);
        self.eq(&format!("{at}.count"), g.count, w.count);
        self.eq(&format!("{at}.items.length"), g.items.len(), w.items.len());
        for (i, (gi, wi)) in g.items.iter().zip(&w.items).enumerate() {
            self.eq(&format!("{at}.items[{i}] present"), gi.is_some(), wi.is_some());
            let (Some(gd), Some(wd)) = (gi, wi) else { continue };
            let p = format!("{at}.items[{i}]");
            for (k, gv, wv) in [
                ("x", gd.x, wd.x),
                ("y", gd.y, wd.y),
                ("z", gd.z, wd.z),
                ("size", gd.size, wd.size),
                ("grow", gd.grow, wd.grow),
                ("a0", gd.a0, wd.a0),
                ("life", gd.life, wd.life),
                ("tile", gd.tile, wd.tile),
                ("yaw", gd.yaw, wd.yaw),
                ("t", gd.t, wd.t),
            ] {
                self.f(&format!("{p}.{k}"), gv, wv);
            }
            self.eq(&format!("{p}.n"), gd.n.is_some(), wd.n.is_some());
            if let (Some(gn), Some(wn)) = (gd.n, wd.n) {
                self.f(&format!("{p}.n.x"), gn.x, wn.x);
                self.f(&format!("{p}.n.y"), gn.y, wn.y);
                self.f(&format!("{p}.n.z"), gn.z, wn.z);
            }
            self.eq(&format!("{p}.fadeIn"), gd.fade_in, wd.fade_in);
            self.eq(&format!("{p}.pow"), gd.pow, wd.pow);
            self.eq(&format!("{p}.follow"), gd.follow, wd.follow);
        }
        self.buf(&format!("{at}.ad"), &g.ad, &w.ad, w.n * 4);
        self.buf(&format!("{at}.m"), &g.m, &w.m, w.n * 16);
    }
    fn debris(&mut self, at: &str, g: &Debris, w: &Debris) {
        self.eq(&format!("{at}.next"), g.next, w.next);
        self.eq(&format!("{at}.count"), g.count, w.count);
        self.eq(&format!("{at}.items.length"), g.items.len(), w.items.len());
        for (i, (gi, wi)) in g.items.iter().zip(&w.items).enumerate() {
            self.eq(&format!("{at}.items[{i}] present"), gi.is_some(), wi.is_some());
            let (Some(gp), Some(wp)) = (gi, wi) else { continue };
            let p = format!("{at}.items[{i}]");
            for (k, gv, wv) in [
                ("x", gp.x, wp.x),
                ("y", gp.y, wp.y),
                ("z", gp.z, wp.z),
                ("vx", gp.vx, wp.vx),
                ("vy", gp.vy, wp.vy),
                ("vz", gp.vz, wp.vz),
                ("rx", gp.rx, wp.rx),
                ("ry", gp.ry, wp.ry),
                ("rz", gp.rz, wp.rz),
                ("wx", gp.wx, wp.wx),
                ("wy", gp.wy, wp.wy),
                ("wz", gp.wz, wp.wz),
                ("sx", gp.sx, wp.sx),
                ("sy", gp.sy, wp.sy),
                ("sz", gp.sz, wp.sz),
                ("sink", gp.sink, wp.sink),
            ] {
                self.f(&format!("{p}.{k}"), gv, wv);
            }
            self.eq(&format!("{p}.moving"), gp.moving, wp.moving);
            self.eq(&format!("{p}.smoky"), gp.smoky, wp.smoky);
            self.eq(&format!("{p}.sinking"), gp.sinking, wp.sinking);
        }
        self.buf(&format!("{at}.m"), &g.m, &w.m, w.count * 16);
        self.buf(&format!("{at}.c"), &g.c, &w.c, w.count * 3);
    }
    fn streaks(&mut self, g: &Streaks, w: &Streaks) {
        self.eq("streaks.n", g.n, w.n);
        let n = w.n.min(g.n);
        self.buf("streaks.p", &g.p, &w.p, n * 3);
        self.buf("streaks.d", &g.d, &w.d, n * 4);
        self.buf("streaks.col", &g.col, &w.col, n * 4);
        self.buf("streaks.w", &g.w, &w.w, n);
        self.buf("streaks.v", &g.v, &w.v, n * 3);
        self.buf("streaks.life", &g.life, &w.life, n);
        self.buf("streaks.L", &g.l, &w.l, n);
        self.buf("streaks.a0", &g.a0, &w.a0, n);
        self.buf("streaks.grav", &g.grav, &w.grav, n);
        self.buf("streaks.fade", &g.fade, &w.fade, n);
    }
    fn rk(&mut self, g: &GameParticles, w: &GameParticles, ge: &[Emitter]) {
        // a slot's emitter as an index into the list (the loaded JS state's ids are indices; -2 = not in the list)
        let idx = |id: Option<EmitterId>, list: &[Emitter], ids_are_indices: bool| -> Option<i64> {
            id.map(|id| {
                if ids_are_indices {
                    if id.0 == STALE { -2 } else { id.0 as i64 }
                } else {
                    list.iter().position(|e| e.id == id).map_or(-2, |p| p as i64)
                }
            })
        };
        self.f("rk.T", g.t, w.t);
        self.f("rk.cam.x", g.cam.x, w.cam.x);
        self.f("rk.cam.y", g.cam.y, w.cam.y);
        self.f("rk.cam.z", g.cam.z, w.cam.z);
        self.f("rk.fog.near", g.fog_near, w.fog_near);
        self.f("rk.fog.far", g.fog_far, w.fog_far);
        self.eq("rk.nextBurst", g.next_burst, w.next_burst);
        for i in 0..g.fires.len() {
            let (gf, wf) = (&g.fires[i], &w.fires[i]);
            self.eq(&format!("rk.fires[{i}].e"), idx(gf.e, ge, false), idx(wf.e, &[], true));
            self.sys(&format!("rk.fires[{i}].fire"), &gf.fire, &wf.fire);
            self.sys(&format!("rk.fires[{i}].embers"), &gf.embers, &wf.embers);
        }
        for i in 0..g.bursts.len() {
            let (gb, wb) = (&g.bursts[i], &w.bursts[i]);
            self.f(&format!("rk.bursts[{i}].t0"), gb.t0, wb.t0);
            self.f(&format!("rk.bursts[{i}].op"), gb.op, wb.op);
            self.sys(&format!("rk.bursts[{i}].s"), &gb.s, &wb.s);
        }
        let (gw, ww) = (&g.wash, &w.wash);
        for (k, gv, wv) in
            [("k", gw.k, ww.k), ("level", gw.level, ww.level), ("x", gw.x, ww.x), ("y", gw.y, ww.y), ("z", gw.z, ww.z)]
        {
            self.f(&format!("rk.wash.{k}"), gv, wv);
        }
        self.eq("rk.wash.wet", gw.wet, ww.wet);
        self.eq("rk.wash.fed", gw.fed, ww.fed);
        self.sys("rk.wash.dust", &gw.dust, &ww.dust);
        self.sys("rk.wash.spray", &gw.spray, &ww.spray);
    }
    fn fx(&mut self, g: &Fx, w: &State) {
        let wf = &w.fx;
        self.pool("add", &g.add, &wf.add, w.hw_add);
        self.pool("mix", &g.mix, &wf.mix, w.hw_mix);
        self.decals("scorch", &g.scorch, &wf.scorch);
        self.decals("water", &g.water, &wf.water);
        self.debris("debris", &g.debris, &wf.debris);
        if let (Some(gs), Some(ws)) = (&g.streaks, &wf.streaks) {
            self.streaks(gs, ws);
        }
        if let (Some(gc), Some(wc)) = (&g.casings, &wf.casings) {
            self.debris("casings", gc, wc);
        }
        if let (Some(gr), Some(wr)) = (&g.rk, &wf.rk) {
            self.rk(gr, wr, &g.emitters);
        }
        self.eq("emitters.length", g.emitters.len(), wf.emitters.len());
        for (i, (ge, we)) in g.emitters.iter().zip(&wf.emitters).enumerate() {
            let p = format!("emitters[{i}]");
            for (k, gv, wv) in [
                ("x", ge.x, we.x),
                ("y", ge.y, we.y),
                ("z", ge.z, we.z),
                ("t", ge.t, we.t),
                ("smoulder", ge.smoulder, we.smoulder),
                ("s", ge.s, we.s),
                ("acc", ge.acc, we.acc),
                ("ox", ge.ox, we.ox),
                ("oy", ge.oy, we.oy),
                ("oz", ge.oz, we.oz),
            ] {
                self.f(&format!("{p}.{k}"), gv, wv);
            }
            self.eq(&format!("{p}.follow"), ge.follow, we.follow);
            self.eq(&format!("{p}.chimney"), ge.chimney, we.chimney);
            self.eq(&format!("{p}.off"), ge.off, we.off);
            self.eq(&format!("{p}.rk"), ge.rk, we.rk);
            // rkD: the JS leaves it absent until the emitter is first a candidate
            if let (Some(gd), Some(wd)) = (ge.rk_d, we.rk_d) {
                self.f(&format!("{p}.rkD"), gd, wd);
            } else {
                self.eq(&format!("{p}.rkD present"), ge.rk_d.is_some(), we.rk_d.is_some());
            }
        }
        self.f("time", g.time, wf.time);
        self.f("dtLast", g.dt_last, wf.dt_last);
        self.f("shake", g.shake, wf.shake);
        self.f("wind.x", g.wind[0], wf.wind[0]);
        self.f("wind.y", g.wind[1], wf.wind[1]);
    }
}

fn replay(file: &str, look: bool) {
    let g = Golden::load(file);
    let mut total = Cmp {
        f32s: Acc::new("f32 buffers", Tol::F32),
        f64s: Acc::new("f64 state", Tol::DEFAULT),
        exact: Acc::new("counts, flags, dice", Tol::EXACT),
    };
    let mut ok = true;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let seed = c["input"]["seed"].as_u64().unwrap() as u32;
        let sea_x = num(&c["input"]["seaX"]);
        let steps = c["steps"].as_array().unwrap();
        let mut cmp = Cmp {
            f32s: Acc::new(&format!("{file} {name}: f32 buffers"), Tol::F32),
            f64s: Acc::new(&format!("{file} {name}: f64 state"), Tol::DEFAULT),
            exact: Acc::new(&format!("{file} {name}: counts, flags, dice"), Tol::EXACT),
        };
        for k in 1..steps.len() {
            let before = load(&steps[k - 1]["state"], look);
            let want = load(&steps[k]["state"], look);
            let mut d = Counted::new(Mulberry32::new(seed));
            for _ in 0..before.calls {
                d.random();
            }
            let mut w = World { sea_x, follows: before.follows.clone(), wash_t: before.wash_t.unwrap_or(0.0) };
            let mut fx = before.fx;
            let op = &steps[k]["op"];
            apply(op, &mut fx, &mut w, &mut d);
            let tag = format!("step {k} {}", op["f"].as_str().unwrap());
            if let Some(wt) = want.wash_t {
                cmp.f64s.num(w.wash_t, wt, || format!("{tag}: washT"));
            }
            cmp.exact.eq(d.calls, want.calls, || format!("{tag}: dice drawn"));
            let mut sub =
                Cmp { f32s: Acc::new("", Tol::F32), f64s: Acc::new("", Tol::DEFAULT), exact: Acc::new("", Tol::EXACT) };
            sub.fx(&fx, &want);
            for (dst, src) in [(&mut cmp.f32s, &sub.f32s), (&mut cmp.f64s, &sub.f64s), (&mut cmp.exact, &sub.exact)] {
                merge(dst, src, &tag);
            }
        }
        for a in [&cmp.f32s, &cmp.f64s, &cmp.exact] {
            ok &= a.report();
        }
        for (dst, src) in [(&mut total.f32s, &cmp.f32s), (&mut total.f64s, &cmp.f64s), (&mut total.exact, &cmp.exact)] {
            merge(dst, src, name);
        }
    }
    println!("== {file} total");
    for a in [&total.f32s, &total.f64s, &total.exact] {
        a.report();
    }
    assert!(ok, "{file}: values outside the tolerance (see above)");
}

fn merge(dst: &mut Acc, src: &Acc, tag: &str) {
    dst.n += src.n;
    dst.exact += src.exact;
    dst.bad += src.bad;
    if src.worst > dst.worst {
        dst.worst = src.worst;
        dst.worst_at = format!("{tag}: {}", src.worst_at);
    }
    for m in &src.mismatch {
        if dst.mismatch.len() < 12 {
            dst.mismatch.push(format!("{tag}: {m}"));
        }
    }
}

#[test]
fn fx_look_build_matches_the_js() {
    replay("fx/fx.look.json", true);
}

#[test]
fn fx_classic_build_matches_the_js() {
    replay("fx/fx.classic.json", false);
}
