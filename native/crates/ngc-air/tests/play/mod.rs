//! Shared by the player-jet golden tests (jetplay_golden.rs, tomcatplay_golden.rs): the host rebuilt from a record
//! (`RecWorld`: the ground from its description, the war's units, every host call answered from the record in
//! order, the dice, the dispenser's drops), the keys and `CTL.state` as the layers read them.
#![allow(dead_code)]

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier};
use ngc_air::cmdisp::DropCm;
use ngc_air::heli::{Actions, HotasState, Pressed};
use ngc_air::playkit::{Island, JetKeys, PlayProj, PlayUnit, PlayWorld, RwrThreat};
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Value, f64_of, f64s};
use std::collections::VecDeque;

pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn optb(v: &Value) -> Option<bool> {
    v.as_bool()
}
pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}")).to_string()
}
/// A `&'static str` from a fixed vocabulary (cautions, voices, names): leaked once per distinct string.
pub fn st(v: &Value) -> &'static str {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static POOL: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let t = v.as_str().unwrap_or_else(|| panic!("not a string: {v}"));
    let mut g = POOL.lock().unwrap();
    let set = g.get_or_insert_with(HashSet::new);
    if let Some(x) = set.get(t) {
        return x;
    }
    let x: &'static str = Box::leak(t.to_string().into_boxed_str());
    set.insert(x);
    x
}
pub fn strs(v: &Value) -> Vec<&'static str> {
    v.as_array().unwrap().iter().map(st).collect()
}

/// The airframe's negative zeros the exporter listed (`negz`): JSON drops the sign.
pub fn restore_negz(a: &mut Airframe, negz: &Value) {
    for p in negz.as_array().unwrap() {
        match p.as_str().unwrap() {
            "pos.x" => a.pos.x = -0.0,
            "pos.y" => a.pos.y = -0.0,
            "pos.z" => a.pos.z = -0.0,
            "vel.x" => a.vel.x = -0.0,
            "vel.y" => a.vel.y = -0.0,
            "vel.z" => a.vel.z = -0.0,
            "w.x" => a.w.x = -0.0,
            "w.y" => a.w.y = -0.0,
            "w.z" => a.w.z = -0.0,
            "q.x" => a.q.x = -0.0,
            "q.y" => a.q.y = -0.0,
            "q.z" => a.q.z = -0.0,
            "q.w" => a.q.w = -0.0,
            o => panic!("negz {o}"),
        }
    }
}

/// The keys held, as `keyDown(...)` answers them.
pub fn keys(v: &Value) -> JetKeys {
    let held: Vec<&str> = v.as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    JetKeys::from_codes(&held)
}
fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
/// `CTL.state` (hotas.js) as recorded.
pub fn hotas(c: &Value) -> HotasState {
    let stick = if c["stick"].is_object() { Some((opt(&c["stick"]["x"]), opt(&c["stick"]["y"]))) } else { None };
    let a = &c["actions"];
    let p = &c["pressed"];
    HotasState {
        throttle: opt(&c["throttle"]),
        stick,
        rudder: opt(&c["rudder"]),
        has_pedals: flag(&c["hasPedals"]),
        source: c["source"].as_str().map(String::from),
        actions: if a.is_object() {
            Some(Actions {
                fire: flag(&a["fire"]),
                pickle: flag(&a["pickle"]),
                airbrake: flag(&a["airbrake"]),
                missile: flag(&a["missile"]),
                bomb: flag(&a["bomb"]),
                wheelbrake: flag(&a["wheelbrake"]),
                eject: flag(&a["eject"]),
                sweepfwd: flag(&a["sweepfwd"]),
                sweepaft: flag(&a["sweepaft"]),
                lookhat: a["lookhat"].as_bool(),
            })
        } else {
            None
        },
        hat_x: opt(&c["hatX"]),
        hat_y: opt(&c["hatY"]),
        pressed: if p.is_object() {
            Some(Pressed {
                gear: flag(&p["gear"]),
                flaps: flag(&p["flaps"]),
                hook: flag(&p["hook"]),
                view: flag(&p["view"]),
                missile: flag(&p["missile"]),
                bomb: flag(&p["bomb"]),
                pickle: flag(&p["pickle"]),
                flare: flag(&p["flare"]),
                chaff: flag(&p["chaff"]),
                sweepauto: flag(&p["sweepauto"]),
            })
        } else {
            None
        },
        brake_l: opt(&c["brakeL"]),
        brake_r: opt(&c["brakeR"]),
    }
}

/// The ground a record names: flat (dry or sea), a ramp of rising ground, jetbench's moving carrier.
#[derive(Clone, Copy, Debug)]
pub enum Ground {
    Flat { g: f64, water: bool },
    Ramp { z0: f64, k: f64, top: f64 },
    Carrier { cx: f64, cz: f64, yaw: f64, co: f64, si: f64, vx: f64, vz: f64, w: f64 },
}
impl Ground {
    pub fn of(d: &Value) -> Ground {
        let n = |k: &str| f64_of(&d[k]);
        match d["kind"].as_str().unwrap() {
            "flat" => Ground::Flat { g: n("g"), water: d["water"].as_bool().unwrap() },
            "ramp" => Ground::Ramp { z0: n("z0"), k: n("k"), top: n("top") },
            "carrier" => Ground::Carrier {
                cx: n("x"),
                cz: n("z"),
                yaw: n("yaw"),
                co: n("co"),
                si: n("si"),
                vx: n("vx"),
                vz: n("vz"),
                w: n("w"),
            },
            k => panic!("ground {k}"),
        }
    }
    pub fn on_deck(&self, x: f64, z: f64) -> bool {
        let Ground::Carrier { cx, cz, co, si, .. } = *self else { return false };
        let dx = x - cx;
        let dz = z - cz;
        let lx = dx * co - dz * si;
        let lz = dx * si + dz * co;
        let mut hw = 14.0 * 0.97;
        if lz < -44.0 {
            hw *= ngc_core::jsmath::max(0.0, (lz + 66.0) / 22.0);
        }
        lx.abs() < hw && lz > -66.0 && lz < 60.0
    }
}

/// The host of one recorded call.
pub struct RecWorld {
    pub ground: Ground,
    pub units: Vec<PlayUnit>,
    pub proj: Vec<PlayProj>,
    pub rwr_t: f64,
    pub threats: Vec<RwrThreat>,
    /// `ctx.deckSpot` exists (the deck-ops flights)
    pub deck_ops: bool,
    pub hooks: VecDeque<Value>,
    pub draws: VecDeque<f64>,
    pub drops: VecDeque<Value>,
    pub acc: Acc,
    pub at: String,
    pub calls: usize,
    /// `ctx.selectedIsland()` (the HUD records)
    pub island: Option<Island>,
}

fn unit(u: &Value) -> PlayUnit {
    PlayUnit {
        id: u["id"].as_u64().unwrap(),
        side: u["side"].as_i64().unwrap() as i32,
        dead: flag(&u["dead"]),
        dying: flag(&u["dying"]),
        gone: flag(&u["gone"]),
        sinking: flag(&u["sinking"]),
        p: v3(&u["p"]),
        v: if u["v"].is_null() { None } else { Some(v3(&u["v"])) },
        dims: flag(&u["dims"]),
        kind: s(&u["type"]),
        name: u["name"].as_str().map(String::from),
        ai_tgt_player: flag(&u["aiTgtPlayer"]),
    }
}

impl RecWorld {
    /// The host of record `c` (its `in`, `hooks`, `draws`, `drops`); `acc` gathers the hook arguments.
    pub fn new(c: &Value, deck_ops: bool, acc: Acc, at: String) -> RecWorld {
        let i = &c["in"];
        let rwr = &i["rwr"];
        RecWorld {
            ground: Ground::of(&i["world"]),
            units: i["units"].as_array().map(|a| a.iter().map(unit).collect()).unwrap_or_default(),
            proj: i["proj"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|b| PlayProj {
                            aam: flag(&b["aam"]),
                            side: b["side"].as_i64().unwrap() as i32,
                            p: v3(&b["p"]),
                            v: v3(&b["v"]),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            rwr_t: if rwr.is_object() { f64_of(&rwr["t"]) } else { 0.0 },
            threats: if rwr.is_object() {
                rwr["threats"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|o| RwrThreat {
                        brg: f64_of(&o["brg"]),
                        d: f64_of(&o["d"]),
                        kind: s(&o["kind"]),
                        locked: flag(&o["locked"]),
                    })
                    .collect()
            } else {
                Vec::new()
            },
            deck_ops,
            hooks: c["hooks"].as_array().unwrap().iter().cloned().collect(),
            draws: f64s(&c["draws"]).into(),
            drops: c["drops"].as_array().unwrap().iter().cloned().collect(),
            acc,
            at,
            calls: 0,
            island: None,
        }
    }
    pub fn bad(&mut self, what: String) {
        let at = self.at.clone();
        self.acc.eq(what.as_str(), "", || at.clone());
    }
    /// The next recorded host call, which must be `name`.
    pub fn next(&mut self, name: &str) -> Option<Value> {
        self.calls += 1;
        let Some(h) = self.hooks.pop_front() else {
            self.bad(format!("the port called {name}, the JS made no more calls"));
            return None;
        };
        let got = h[0].as_str().unwrap();
        if got != name {
            self.bad(format!("the port called {name}, the JS called {got}: {h}"));
            return None;
        }
        Some(h)
    }
    fn num(&mut self, got: f64, want: &Value, what: &str) {
        let at = format!("{} {what}", self.at);
        self.acc.val(got, want, || at.clone());
    }
    fn vec(&mut self, got: Vector3, want: &Value, what: &str) {
        let w = want.as_array().unwrap();
        self.num(got.x, &w[0], what);
        self.num(got.y, &w[1], what);
        self.num(got.z, &w[2], what);
    }
    fn text(&mut self, got: &str, want: &Value, what: &str) {
        let at = format!("{} {what}", self.at);
        self.acc.eq(got, want.as_str().unwrap_or("<not a string>"), || at.clone());
    }
    /// After the call: every recorded host call, die and drop consumed.
    pub fn finish(mut self) -> Acc {
        if !self.hooks.is_empty() {
            let left: Vec<String> = self.hooks.iter().map(|h| h.to_string()).collect();
            self.bad(format!(
                "the JS made {} more host calls: {}",
                left.len(),
                left.join(" ").chars().take(300).collect::<String>()
            ));
        }
        if !self.draws.is_empty() {
            self.bad(format!("the JS drew {} more dice", self.draws.len()));
        }
        if !self.drops.is_empty() {
            self.bad(format!("the JS dropped {} more countermeasures", self.drops.len()));
        }
        self.acc
    }
}

impl PlayWorld for RecWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        match self.ground {
            Ground::Flat { g, .. } => g,
            Ground::Ramp { z0, k, top } => {
                if z < z0 {
                    ngc_core::jsmath::min(top, (z0 - z) * k)
                } else {
                    0.0
                }
            }
            Ground::Carrier { .. } => {
                if self.ground.on_deck(x, z) {
                    8.0
                } else {
                    0.0
                }
            }
        }
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        match self.ground {
            Ground::Flat { water, .. } => water,
            Ground::Ramp { .. } => false,
            Ground::Carrier { .. } => !self.ground.on_deck(x, z),
        }
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        match self.ground {
            Ground::Carrier { cx, cz, vx, vz, w, .. } if self.ground.on_deck(x, z) => {
                Some(SurfVel { vx, vy: 0.0, vz, w, cx, cz })
            }
            _ => None,
        }
    }
    fn carrier(&self) -> Option<Carrier<'_>> {
        match self.ground {
            Ground::Carrier { cx, cz, yaw, .. } => {
                Some(Carrier { x: cx, z: cz, yaw, deck: 8.0, deck_at: None, att: None, land_ang: None })
            }
            _ => None,
        }
    }
    fn on_carrier(&self, x: f64, z: f64) -> bool {
        self.ground.on_deck(x, z)
    }
    fn units(&self) -> &[PlayUnit] {
        &self.units
    }
    fn proj(&self) -> &[PlayProj] {
        &self.proj
    }
    fn rwr(&self) -> (f64, &[RwrThreat]) {
        (self.rwr_t, &self.threats)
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
    fn cat_clear(&mut self) -> bool {
        self.next("catClear").map(|h| h[1].as_bool().unwrap()).unwrap_or(true)
    }
    fn take_fuel(&mut self, units: f64) -> f64 {
        let Some(h) = self.next("takeFuel") else { return 0.0 };
        self.num(units, &h[1], "takeFuel(n)");
        f64_of(&h[2])
    }
    fn deck_spot(&mut self, _a: &mut Airframe, who: &str) -> Option<String> {
        if !self.deck_ops {
            return None;
        }
        let h = self.next("deckSpot")?;
        self.text(who, &h[1], "deckSpot(who)");
        Some(s(&h[2]))
    }
    fn deck_status(&mut self, _a: &Airframe) -> String {
        self.next("deckStatus").map(|h| s(&h[1])).unwrap_or_default()
    }
    fn say(&mut self, text: &str, secs: f64) {
        let Some(h) = self.next("say") else { return };
        self.text(text, &h[1], "say");
        self.num(secs, &h[2], "say(secs)");
    }
    fn feed(&mut self, text: &str, kind: &str) {
        let Some(h) = self.next("feed") else { return };
        self.text(text, &h[1], "feed");
        self.text(kind, &h[2], "feed(kind)");
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        let Some(h) = self.next("fx") else { return };
        self.text(kind, &h[1], "fx kind");
        let w = h[2].as_array().unwrap().clone();
        let at = format!("{} fx {kind} args", self.at);
        self.acc.eq(args.len(), w.len(), || at.clone());
        for (g, w) in args.iter().zip(&w) {
            self.num(*g, w, &format!("fx {kind}"));
        }
    }
    fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<u64>) {
        let Some(h) = self.next("fireMissile") else { return };
        self.vec(p, &h[1], "fireMissile p");
        self.vec(v, &h[2], "fireMissile v");
        let at = format!("{} fireMissile tgt", self.at);
        self.acc.eq(tgt, h[3].as_u64(), || at.clone());
    }
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        let Some(h) = self.next("fireJetGun") else { return };
        self.vec(p, &h[1], "fireJetGun p");
        self.vec(v, &h[2], "fireJetGun v");
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64 {
        let Some(h) = self.next("dropBomb") else { return 0 };
        self.vec(p, &h[1], "dropBomb p");
        self.vec(v, &h[2], "dropBomb v");
        h[3].as_u64().unwrap()
    }
    fn drop_cm(&mut self, d: DropCm) {
        let Some(w) = self.drops.pop_front() else {
            self.bad("the port dropped a countermeasure the JS did not".into());
            return;
        };
        self.text(d.kind.as_str(), &w[0], "drop kind");
        for (i, g) in [d.p.x, d.p.y, d.p.z, d.v.x, d.v.y, d.v.z].into_iter().enumerate() {
            self.num(g, &w[i + 1], "drop");
        }
    }
    fn add_score(&mut self, n: f64) {
        let Some(h) = self.next("addScore") else { return };
        self.num(n, &h[1], "addScore");
    }
    fn on_lost(&mut self, why: &str, ejected: bool) {
        let Some(h) = self.next("onLost") else { return };
        self.text(why, &h[1], "onLost(why)");
        let at = format!("{} onLost(ejected)", self.at);
        self.acc.eq(ejected, h[2].as_bool().unwrap(), || at.clone());
    }
    fn on_eject(&mut self) {
        self.next("onEject");
    }
    fn toggle_view(&mut self) {
        self.next("toggleView");
    }
    fn selected_island(&self) -> Option<Island> {
        self.island.clone()
    }
    fn wing_tip_world(&mut self, side: f64) -> Vector3 {
        let Some(h) = self.next("wingTip") else { return Vector3::ZERO };
        self.num(side, &h[1], "wingTip(side)");
        v3(&h[2])
    }
}

/// The host of one HUD record: the world and units after the frame, the selected island.
pub fn hud_world(r: &Value, acc: Acc, at: String) -> RecWorld {
    let c = serde_json::json!({ "in": r["in"], "hooks": [], "draws": [], "drops": [] });
    let mut w = RecWorld::new(&c, false, acc, at);
    w.island = r["island"].as_object().map(|i| Island {
        name: i["name"].as_str().unwrap().into(),
        x: f64_of(&i["x"]),
        z: f64_of(&i["z"]),
    });
    w
}
