//! groundwar/richmarine.js: AI intent on the real rifleman, MEDINV rig and medical simulation.
use crate::{
    fieldcare::{self, Aid, AidItem},
    invbridge::InvBridge,
    inventory::{Inventory, ItemId},
    medical::Medical,
    rifleman::{RifleEnvironment, Rifleman},
    soldier::Environment,
    weapons::{AmmoInventory, ItemAllocator},
};
use ngc_core::{jsmath as m, jsutil::js_num_str};
use serde_json::{Value, json};
use std::f64::consts::PI;
pub const RICH_STEP: f64 = 1.0 / 30.0;
pub fn role_kit(role: &str) -> Option<&'static str> {
    Some(match role {
        "sl" | "tl" | "ar" | "aar" => "rifleman",
        "gren" => "grenadier",
        "mg" => "mg",
        "doc" => "corpsman",
        _ => return None,
    })
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn ang_n(a: f64) -> f64 {
    ((a % (2.0 * PI)) + 3.0 * PI) % (2.0 * PI) - PI
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => js_num_str(n.as_f64().unwrap()),
        Value::Null => "undefined".into(),
        _ => v.to_string(),
    }
}
/// marinesim.js's soldierMods, kept here as the shared pure bridge for rich Marines and the future player host.
pub fn soldier_mods(medical: &Medical, out: &mut Value) {
    let m = medical;
    let limb = |r: &str| {
        let x = &m.state["regions"][r];
        if x["lost"] == true || n(x, "hp") <= 0.0 {
            0.95
        } else if truth(&x["fracture"]) {
            0.9 - 0.35 * n(x, "splint")
        } else {
            clamp((1.0 - n(x, "hp") / n(x, "max")) * 0.5, 0.0, 0.45)
                + if !x["tq"].as_array().unwrap().is_empty() { 0.15 } else { 0.0 }
        }
    };
    let md = m.mods();
    out["pain"] = clamp(m.pain() / 100.0, 0.0, 1.0).into();
    out["morphine"] = m.analgesia().into();
    out["adrenaline"] = m.state["adrenaline"].clone();
    for r in ["legL", "legR", "armL", "armR"] {
        out[r] = limb(r).into();
    }
    out["bloodLoss"] = clamp(m.loss_frac() * 2.0, 0.0, 1.0).into();
    out["shock"] = clamp((n(&md, "cls") - 1.0) / 3.0, 0.0, 1.0).into();
    out["tremor"] = (n(&md, "tremor") / (3.0 * (PI / 10800.0))).into();
    out["unconscious"] = (m.state["unconscious"] == true || m.state["dead"] == true).into();
    out["armInjury"] = m::max(n(out, "armL"), n(out, "armR")).into();
    out["slowHands"] = m::max(0.0, n(&md, "reloadMul") - 1.0).into();
    out["med"] = md;
}
#[derive(Clone, Debug)]
pub struct RichMarine {
    pub unit: Value,
    pub rifleman: Rifleman,
    pub medical: Medical,
    pub bridge: InvBridge,
    pub state: Value,
    pub input: Value,
    pub sharing: [bool; 2],
}
/// Owned render input for a war snapshot. Contains no model, inventory, Medical, RNG or borrowed reference.
/// `pose` is exactly Soldier.pose followed by applyRiflemanWeaponPose; the host then composes its AI/care/carry
/// overlays and passes it to pose_skeleton. `weapon` is the carrier's actual draw key (including an attached M203).
#[derive(Clone, Debug, PartialEq)]
pub struct PoseSource {
    pub pose: Value,
    pub weapon: Option<String>,
}
struct RichEnv<'a>(&'a dyn Fn(f64, f64) -> f64);
impl Environment for RichEnv<'_> {
    fn ground_y(&mut self, x: f64, z: f64) -> Option<f64> {
        Some((self.0)(x, z))
    }
}
impl RifleEnvironment for RichEnv<'_> {
    fn dirt(&self) -> Option<f64> {
        Some(0.1)
    }
}
impl RichMarine {
    /// Read between simulation steps; extract on the Sim thread, then send the owned result to the renderer.
    /// No random values are drawn and no simulation or retained model state is changed.
    pub fn pose_source(&self) -> PoseSource {
        let mut pose = self.rifleman.soldier.pose();
        crate::soldiermodel::apply_rifleman_weapon_pose(&mut pose, &self.rifleman);
        let weapon = self.rifleman.carrier().map(|w| {
            if w.state["key"] == "M16A1" && w.gl.is_some() {
                "M16A1/M203".to_owned()
            } else {
                w.state["key"].as_str().unwrap().to_owned()
            }
        });
        PoseSource { pose, weapon }
    }
    pub fn new(u: &Value, inv: &mut Inventory, root: Option<ItemId>, alloc: &mut ItemAllocator) -> Self {
        let kit = role_kit(s(u, "role")).unwrap_or("rifleman");
        let root = root.unwrap_or_else(|| inv.loadout(kit));
        if u["role"] == "ar" {
            for _ in 0..2 {
                let it = inv.new_item("mag_m16_20", &json!({"fill":"M193","rounds":18}));
                inv.auto_store(root, it, None);
            }
        }
        if kit == "rifleman" && !(n(&u["body"], "laws") > 0.0) {
            if let Some(law) = inv.slot(root, "secondary") {
                inv.detach(law);
            }
        }
        let mut bridge = InvBridge::new(root);
        let mut r = Rifleman::new(
            &json!({"kitKg":0,"id":format!("gw{}",text(&u["id"])),"side":1,"swayScale":1,"deadzone":0}),
            &InvBridge::loadout(),
            alloc,
            &mut bridge.access(inv),
        );
        bridge.attach(&mut r, inv, alloc);
        let seed = m::to_uint32(u["seed"].as_f64().or(u["id"].as_f64()).unwrap_or(1.0) * 7919.0 + 13.0);
        r.rng = ngc_core::rng::Mulberry32::new(seed);
        let med = Medical::new(
            &json!({"skill":if u["role"]=="doc"{"corpsman"}else{"rifleman"},"name":format!("{}{}",if u["role"]=="doc"{"HM3 "}else{"PFC "},if truth(&u["name"]){text(&u["name"])}else{format!("MARINE {}",text(&u["id"]))})}),
            seed,
        );
        let mut out = Self {
            unit: u.clone(),
            sharing: [false, false],
            rifleman: r,
            medical: med,
            bridge,
            state: json!({"mods":{},"medAcc":0,"trigT":0,"burst":0,"shots":[],"active":false,"prevState":"ok","t":0,"stats":{"shots":0,"reloads":0,"ia":0,"steps":0}}),
            input: json!({"move":[0,0],"look":[0,0],"sprint":false,"walk":false,"ads":false,"fire":false,"holdBreath":false,"lean":0,"stance":null,"actions":[]}),
        };
        if u["role"] == "ar" {
            if let Some(w) = out.rifleman.slots.first_mut() {
                if let Some(i) = w.def()["modes"].as_array().unwrap().iter().position(|v| v == "auto") {
                    w.state["mode"] = i.into();
                }
            }
        }
        soldier_mods(&out.medical, &mut out.state["mods"]);
        out
    }
    fn refresh_shared_mods(&mut self) {
        if self.sharing[0] {
            crate::statecopy::mirror(&mut self.rifleman.state["mods"], &self.state["mods"]);
        }
        if self.sharing[1] {
            crate::statecopy::mirror(&mut self.rifleman.soldier.state["mods"], &self.state["mods"]);
        }
        for w in &mut self.rifleman.slots {
            if let Some(ctx) = w.state["act"].get_mut("ctx") {
                if ctx.get("mods").is_some() {
                    crate::statecopy::mirror(&mut ctx["mods"], &self.state["mods"]);
                }
            }
            if let Some(g) = &mut w.gl {
                if let Some(ctx) = g.state["act"].get_mut("ctx") {
                    if ctx.get("mods").is_some() {
                        crate::statecopy::mirror(&mut ctx["mods"], &self.state["mods"]);
                    }
                }
            }
        }
    }
    pub fn place(&mut self, x: f64, z: f64, yaw: f64, body: &Value, height: &dyn Fn(f64, f64) -> f64) {
        let st = match body["stanceTo"].as_str() {
            Some("prone") => "prone",
            Some("crouch") => "crouch",
            _ => "stand",
        };
        self.rifleman.soldier.place(x, height(x, z), z, yaw, st);
        self.rifleman.soldier.state["vel"]["x"] = n(body, "vx").into();
        self.rifleman.soldier.state["vel"]["z"] = n(body, "vz").into();
    }
    pub fn med_step(&mut self, dt: f64, inv: &mut Inventory) -> Value {
        let ctx =
            json!({"exertion":self.rifleman.soldier.exertion(),"moving":n(&self.rifleman.soldier.state,"speed")>0.3});
        self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.update_with_inventory(dt, &ctx, inv));
        soldier_mods(&self.medical, &mut self.state["mods"]);
        self.refresh_shared_mods();
        if self.state["noSelfAid"] != true {
            self.self_aid(inv);
        }
        // M.update returns M.events itself. selfAid may append treatmentStart to
        // that same array before medStep returns it.
        let events = self.medical.state["events"].clone();
        if events.as_array().unwrap().iter().any(|e| e["type"] == "consumed") {
            inv.prune(self.bridge.root);
        }
        events
    }
    pub fn state(&mut self) -> &'static str {
        let m = &self.medical.state;
        if m["dead"] == true {
            return "dead";
        }
        let md = self.state["mods"]
            .get("med")
            .map(std::borrow::Cow::Borrowed)
            .unwrap_or_else(|| std::borrow::Cow::Owned(self.medical.mods()));
        if m["unconscious"] == true
            || md["weaponUse"] == "none"
            || n(&md, "cls") >= 3.0
            || truth(&md["crawlOnly"])
            || n(&md, "bleeding") > 250.0
            || n(&m["regions"]["thorax"], "hp") <= 0.0
            || n(&m["regions"]["stomach"], "hp") <= 0.0
        {
            self.state["wasDown"] = true.into();
            return "down";
        }
        if self.state["wasDown"] == true
            && (n(&md, "cls") >= 2.0
                || ["armL", "armR", "legL", "legR"].iter().any(|r| {
                    let r = &m["regions"][r];
                    !r["tq"].as_array().unwrap().is_empty() || (truth(&r["fracture"]) && !truth(&r["splint"]))
                }))
        {
            return "down";
        }
        self.state["wasDown"] = false.into();
        "ok"
    }
    pub fn can_walk(&self) -> bool {
        let md = self.state["mods"]
            .get("med")
            .map(std::borrow::Cow::Borrowed)
            .unwrap_or_else(|| std::borrow::Cow::Owned(self.medical.mods()));
        self.medical.state["dead"] != true
            && self.medical.state["unconscious"] != true
            && !truth(&md["crawlOnly"])
            && n(&md, "speedMul") > 0.45
            && n(&md, "cls") < 4.0
    }
    pub fn self_aid(&mut self, inv: &mut Inventory) -> Option<Aid> {
        let m = &self.medical;
        if m.state["dead"] == true
            || m.state["unconscious"] == true
            || !m.state["action"].is_null()
            || self.state["mods"]["med"]["bleeding"].as_f64().unwrap_or_else(|| m.bleed_rate()) < 25.0
        {
            return None;
        }
        let by = json!({"self":true,"skill":m.state["skill"]});
        let aid = fieldcare::pick_aid(Some(m), inv, &[Some(self.bridge.root)], &by)?;
        let item = match aid.item {
            AidItem::Inventory(it) => inv.snapshot(it),
            AidItem::Special(s) => s.into(),
        };
        let req = json!({"item":item,"region":aid.region,"by":by});
        let r = self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.start_treatment(&req));
        if r["ok"] == true {
            self.state["stats"]["selfAid"] = (n(&self.state["stats"], "selfAid") + 1.0).into();
            Some(aid)
        } else {
            None
        }
    }
    pub fn hit(&mut self, h: &Value, inv: &mut Inventory) -> Value {
        let root = self.bridge.root;
        let result = self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.hit_with_inventory(h, inv, root));
        soldier_mods(&self.medical, &mut self.state["mods"]);
        self.refresh_shared_mods();
        result
    }
    pub fn med_hit(&mut self, h: &Value) -> Value {
        self.medical.with_shared_rng(&mut self.rifleman.rng, |m| m.hit(h, &mut []))
    }
    pub fn rounds_left(&mut self, inv: &mut Inventory) -> f64 {
        if let Some(fit) = self.rifleman.slots.first().and_then(|w| w.def()["fit"].as_str()) {
            self.bridge.access(inv).count(fit)
        } else {
            0.0
        }
    }
    pub fn step(
        &mut self,
        dt: f64,
        a: &Value,
        height: &dyn Fn(f64, f64) -> f64,
        steer: [f64; 2],
        want: &Value,
        inv: &mut Inventory,
        alloc: &mut ItemAllocator,
    ) -> Value {
        self.state["shots"] = json!([]);
        self.state["t"] = (n(&self.state, "t") + dt).into();
        self.state["medAcc"] = (n(&self.state, "medAcc") + dt).into();
        if n(&self.state, "medAcc") >= 0.1 {
            self.med_step(n(&self.state, "medAcc"), inv);
            self.state["medAcc"] = 0.into();
        }
        self.state["mods"]["vCap"] = a.get("paceV").cloned().unwrap_or(Value::Null);
        self.refresh_shared_mods();
        let down = self.state() != "ok";
        self.bridge.refresh(&mut self.rifleman, inv);
        let (mut vx, mut vz) = (0.0, 0.0);
        let fire = &want["fire"];
        let aim = &want["aim"];
        if truth(&a["move"]) && !down {
            [vx, vz] = steer;
        }
        if down {
            vx = n(&want["crawl"], "vx");
            vz = n(&want["crawl"], "vz");
        }
        let sp = m::hypot2(vx, vz);
        let ss = &self.rifleman.soldier.state;
        let mut yaw_t = n(ss, "yaw");
        if truth(aim) {
            yaw_t = m::atan2(
                -(aim[0].as_f64().unwrap() - n(&ss["pos"], "x")),
                -(aim[2].as_f64().unwrap() - n(&ss["pos"], "z")),
            );
        } else if let Some(face) = a["face"].as_f64() {
            yaw_t = face;
        } else if sp > 0.3 {
            yaw_t = m::atan2(-vx, -vz);
        }
        let dyaw = ang_n(yaw_t - n(ss, "aimYaw"));
        let max_t = 4.5 * dt * (1.0 - 0.5 * n(&self.state["mods"], "armInjury"));
        self.input["look"][0] = (-clamp(dyaw, -max_t, max_t)).into();
        let mut pt = 0.0;
        if truth(aim) {
            let ey = n(&ss["eye"], "y") - 0.05;
            pt = m::atan2(
                aim[1].as_f64().unwrap() - ey,
                m::hypot2(aim[0].as_f64().unwrap() - n(&ss["pos"], "x"), aim[2].as_f64().unwrap() - n(&ss["pos"], "z")),
            );
        }
        self.input["look"][1] = clamp(pt - n(ss, "aimPitch"), -max_t, max_t).into();
        if sp > 0.05 {
            let fx = -m::sin(n(ss, "yaw"));
            let fz = -m::cos(n(ss, "yaw"));
            let rx = m::cos(n(ss, "yaw"));
            let rz = -m::sin(n(ss, "yaw"));
            let k = 1.0 / sp;
            self.input["move"][0] = ((vx * rx + vz * rz) * k).into();
            self.input["move"][1] = ((vx * fx + vz * fz) * k).into();
        } else {
            self.input["move"] = json!([0, 0]);
        }
        let pace = a["pace"].as_str().filter(|s| !s.is_empty()).unwrap_or("walk");
        self.input["walk"] = (pace == "walk").into();
        self.input["sprint"] = (pace == "rush" && !truth(aim) && !down).into();
        let walk_w = down && truth(&want["crawl"]["walk"]) && self.can_walk();
        if walk_w {
            self.input["walk"] = true.into();
            self.input["sprint"] = false.into();
        }
        let cur = if n(ss, "stanceT") < 1.0 { s(ss, "stanceTo") } else { s(ss, "stance") };
        let want_st = if walk_w {
            "stand"
        } else if down || pace == "crawl" {
            "prone"
        } else {
            a["stance"].as_str().filter(|s| !s.is_empty()).unwrap_or("stand")
        };
        self.input["stance"] = if want_st != cur && n(ss, "stanceT") >= 1.0 { want_st.into() } else { Value::Null };
        self.input["actions"] = json!([]);
        self.input["ads"] = (truth(aim) && !down && sp < 1.6).into();
        self.input["fire"] = false.into();
        let self_aid = truth(&self.medical.state["action"]["by"]["self"]);
        if let Some(w) = self.rifleman.cur() {
            if !down && !self_aid && !w.busy() && !truth(&self.rifleman.state["swap"]) {
                let mag = n(&w.state["mag"], "rounds");
                if truth(&w.state["malf"]) {
                    self.input["actions"].as_array_mut().unwrap().push(
                        if matches!(s(&w.state, "malf"), "extract" | "double") { "remedial" } else { "ia" }.into(),
                    );
                    self.state["stats"]["ia"] = (n(&self.state["stats"], "ia") + 1.0).into();
                } else if w.def()["feed"] != "none"
                    && w.def()["feed"] != "single"
                    && mag <= 0.0
                    && !truth(&w.state["chamber"])
                {
                    self.input["actions"].as_array_mut().unwrap().push("reload".into());
                    self.state["stats"]["reloads"] = (n(&self.state["stats"], "reloads") + 1.0).into();
                } else if truth(fire) && truth(aim) {
                    let off = ang_n(yaw_t - n(ss, "aimYaw")).abs() + (pt - n(ss, "aimPitch")).abs();
                    self.state["trigT"] = (n(&self.state, "trigT") - dt).into();
                    let tol = 0.03 * (1.0 + 2.0 * n(want, "supp"));
                    let aimed_ok = if n(ss, "ads") > 0.5 { off < tol } else { off < tol * 2.0 };
                    if !truth(&self.state["stats"]["wait"]) {
                        self.state["stats"]["wait"] = json!({"off":0,"ads":0,"ok":0});
                    }
                    let key = if aimed_ok {
                        "ok"
                    } else if off >= tol {
                        "off"
                    } else {
                        "ads"
                    };
                    self.state["stats"]["wait"][key] = (n(&self.state["stats"]["wait"], key) + 1.0).into();
                    if aimed_ok {
                        if fire == "auto" || fire == "mg" {
                            if n(&self.state, "burst") <= 0.0 && n(&self.state, "trigT") <= 0.0 {
                                self.state["burst"] =
                                    want["burstS"].as_f64().filter(|v| *v != 0.0).unwrap_or(0.35).into();
                                self.state["trigT"] =
                                    want["pause"].as_f64().filter(|v| *v != 0.0).unwrap_or(1.2).into();
                            }
                        } else if n(&self.state, "trigT") <= 0.0 {
                            self.input["fire"] = true.into();
                            self.state["trigT"] = want["gap"].as_f64().filter(|v| *v != 0.0).unwrap_or(1.1).into();
                        }
                    }
                    if n(&self.state, "burst") > 0.0 {
                        self.input["fire"] = true.into();
                        self.state["burst"] = (n(&self.state, "burst") - dt).into();
                    }
                }
            }
            if !down
                && truth(&w.state["mag"])
                && n(&w.state["mag"], "rounds") < 4.0
                && !truth(fire)
                && !w.busy()
                && n(&self.state, "idleT") > 3.0
                && w.def()["feed"] == "mag"
            {
                self.input["actions"].as_array_mut().unwrap().push("reload".into());
                self.state["stats"]["reloads"] = (n(&self.state["stats"], "reloads") + 1.0).into();
                self.state["idleT"] = 0.into();
            }
        }
        self.state["idleT"] = if truth(fire) { 0.0 } else { n(&self.state, "idleT") + dt }.into();
        let mut left = dt;
        let mut first = true;
        while left > 1e-6 {
            let h = m::min(RICH_STEP, left);
            left -= h;
            if !first {
                self.input["look"] = json!([0, 0]);
                self.input["stance"] = Value::Null;
                self.input["actions"] = json!([]);
            }
            let evs = self.rifleman.step(
                h,
                &self.input,
                &mut RichEnv(height),
                &self.state["mods"],
                &mut self.bridge.access(inv),
            );
            for e in evs.as_array().unwrap() {
                if e["e"] == "shot" {
                    self.state["shots"].as_array_mut().unwrap().push(json!({"x":e["x"],"y":e["y"],"z":e["z"],"dir":e["dir"],"v":e["v"],"weapon":e["weapon"],"tracer":e["tracer"]}));
                }
            }
            self.sharing = [true, true];
            self.rifleman.projectiles.clear();
            first = false;
            self.state["stats"]["steps"] = (n(&self.state["stats"], "steps") + 1.0).into();
        }
        self.bridge.sync(&mut self.rifleman, inv, alloc);
        self.state["stats"]["shots"] =
            (n(&self.state["stats"], "shots") + self.state["shots"].as_array().unwrap().len() as f64).into();
        self.state["shots"].clone()
    }
}
