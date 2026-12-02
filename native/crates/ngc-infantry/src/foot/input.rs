//! The actual marine.js input collector; OS event capture and the screen/care/loot actions are host callbacks.
use super::{FootServices, n, truth};
use crate::{footsim::Walker, rifleman::Rifleman, soldier::Soldier};
use ngc_core::{jsmath as m, jsutil::js_num_str};
use serde_json::{Value, json};
#[derive(Clone, Debug)]
pub struct ReloadTimer {
    pub id: u64,
    pub due_ms: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct MarineInputView<'a> {
    pub ads: f64,
    pub stance: &'a str,
    pub slot: f64,
    pub slots: usize,
    pub current_key: Option<&'a str>,
    pub grenade_launcher: bool,
    pub dead: bool,
}
impl<'a> MarineInputView<'a> {
    pub fn from_rifleman(r: &'a Rifleman, dead: bool) -> Self {
        Self {
            ads: n(&r.soldier.state, "ads"),
            stance: r.soldier.state["stance"].as_str().unwrap(),
            slot: n(&r.state, "slot"),
            slots: r.slots.len(),
            current_key: r.cur().and_then(|w| w.state["key"].as_str()),
            grenade_launcher: r.carrier().is_some_and(|w| w.gl.is_some()),
            dead,
        }
    }
}
/// Handle the source's external calls: event.preventDefault, openScreen, closeScreens, throwGrenade,
/// interact, quickAid and care.cycleHold. A screen/care callback may change held/presses/UI as the source does.
pub trait MarineInputHost: FootServices {
    fn control(&mut self, name: &str, args: Value, state: &mut Value, controller: &mut Value) -> Value;
}
#[derive(Clone, Debug)]
pub struct MarineInput {
    pub state: Value,
    pub controller: Value,
    pub timers: Vec<ReloadTimer>,
    pub next_timer: u64,
    pub clock_ms: f64,
}
impl Default for MarineInput {
    fn default() -> Self {
        Self {
            state: json!({"held":{"fire":false,"ads":false},"dbg":{},"presses":[],"lookX":0,"lookY":0,"lastR":-1,"rPending":null,"walkMode":false}),
            controller: json!({"ui":null,"view":"first","loot":null}),
            timers: vec![],
            next_timer: 1,
            clock_ms: 0.0,
        }
    }
}
impl MarineInput {
    fn press(&mut self, p: &str) {
        self.state["presses"].as_array_mut().unwrap().push(json!(p));
    }
    fn control(&mut self, host: &mut dyn MarineInputHost, name: &str, args: Value) -> Value {
        host.control(name, args, &mut self.state, &mut self.controller)
    }
    /// Dispatch expired source reload callbacks at the host event-loop checkpoint, even when foot is inactive.
    pub fn advance_clock(&mut self, now_ms: f64) {
        self.clock_ms = now_ms;
        self.timers.sort_by(|a, b| a.due_ms.total_cmp(&b.due_ms).then(a.id.cmp(&b.id)));
        while self.timers.first().is_some_and(|t| t.due_ms <= now_ms) {
            self.timers.remove(0);
            self.press("reload");
            self.state["rPending"] = Value::Null;
        }
    }
    pub fn mouse_down(&mut self, button: i32, active: bool, pointer_locked: bool) {
        if !active || truth(&self.controller["ui"]) || !pointer_locked {
            return;
        }
        if button == 0 {
            self.state["held"]["fire"] = json!(true);
        }
        if button == 2 {
            self.state["held"]["ads"] = json!(true);
        }
    }
    pub fn mouse_up(&mut self, button: i32) {
        if button == 0 {
            self.state["held"]["fire"] = json!(false);
        }
        if button == 2 {
            self.state["held"]["ads"] = json!(false);
        }
    }
    pub fn clear_held(&mut self) {
        self.state["held"]["fire"] = json!(false);
        self.state["held"]["ads"] = json!(false);
    }
    pub fn wheel(&mut self, delta_y: f64, active: bool, pointer_locked: bool, v: MarineInputView<'_>) {
        if !active || truth(&self.controller["ui"]) || !pointer_locked {
            return;
        }
        let count = v.slots as f64;
        if count > 1.0 {
            self.press(&format!(
                "slot{}",
                js_num_str((v.slot + if delta_y > 0.0 { 1.0 } else { count - 1.0 }) % count + 1.0)
            ));
        }
    }
    pub fn look_by(&mut self, dx: f64, dy: f64, ads: f64) {
        if truth(&self.controller["ui"]) {
            return;
        }
        let k = 0.0022 / (1.0 + 0.6 * ads);
        self.state["lookX"] = json!(n(&self.state, "lookX") + dx * k);
        self.state["lookY"] = json!(n(&self.state, "lookY") + -dy * k);
    }
    pub fn key(
        &mut self,
        code: &str,
        event: &Value,
        now_ms: f64,
        v: MarineInputView<'_>,
        host: &mut dyn MarineInputHost,
    ) -> bool {
        self.clock_ms = now_ms;
        if code == "Tab" || code == "KeyI" {
            if truth(&event["preventDefault"]) {
                self.control(host, "event.preventDefault", json!([]));
            }
            if self.controller["ui"] == "gear" {
                self.control(host, "closeScreens", json!([]));
            } else if !v.dead {
                self.control(host, "openScreen", json!(["gear", self.controller["loot"]]));
            }
            return true;
        }
        if code == "KeyH" {
            if self.controller["ui"] == "health" {
                self.control(host, "closeScreens", json!([]));
            } else if !v.dead {
                self.control(host, "openScreen", json!(["health"]));
            }
            return true;
        }
        if truth(&self.controller["ui"]) {
            return true;
        }
        if v.dead {
            return false;
        }
        let shift = truth(&event["shiftKey"]);
        if (code == "KeyG" && shift) || code == "Semicolon" || code == "Quote" {
            self.control(host, "throwGrenade", json!(["smoke"]));
            return true;
        }
        if code == "KeyG" {
            if v.grenade_launcher {
                self.press("gl");
            } else {
                self.control(host, "throwGrenade", json!([]));
            }
            return true;
        }
        let action = match code {
            "KeyB" => Some("mode"),
            "KeyO" => Some("charge"),
            "KeyU" => Some("fa"),
            "PageUp" => Some("sightUp"),
            "PageDown" => Some("sightDown"),
            _ => None,
        };
        if let Some(action) = action {
            self.press(action);
            return true;
        }
        if code == "KeyT" {
            self.press(if shift { "remedial" } else { "ia" });
            return true;
        }
        if code == "KeyL" {
            self.press(if shift { "checkChamber" } else { "checkMag" });
            return true;
        }
        if code.len() == 6 && code.starts_with("Digit") && matches!(code.as_bytes()[5], b'1'..=b'4') && !shift {
            let slot = (code.as_bytes()[5] - b'0') as usize;
            if slot <= v.slots {
                self.press(&format!("slot{slot}"));
                return true;
            }
            return false;
        }
        // Source lastR starts at -1: a first R before299ms takes the speed-reload branch.
        if code == "KeyR" {
            if v.current_key == Some("M72A2") {
                self.press("law");
            } else if now_ms - n(&self.state, "lastR") < 300.0 {
                if truth(&self.state["rPending"]) {
                    let id = self.state["rPending"].as_u64().unwrap();
                    self.timers.retain(|t| t.id != id);
                    self.state["rPending"] = Value::Null;
                }
                self.press("reloadSpeed");
            } else {
                let id = self.next_timer;
                self.next_timer += 1;
                self.timers.push(ReloadTimer { id, due_ms: now_ms + 300.0 });
                self.state["rPending"] = json!(id);
            }
            self.state["lastR"] = json!(now_ms);
            return true;
        }
        let p = match code {
            "KeyC" => Some("stance:crouch"),
            "KeyZ" => Some("stance:prone"),
            "KeyX" => Some("stance:stand"),
            "Space" => Some(if v.stance == "stand" { "jump" } else { "stance:stand" }),
            "KeyN" => Some("bipod"),
            _ => None,
        };
        if let Some(p) = p {
            self.press(p);
            return true;
        }
        if code == "ControlLeft" || code == "CapsLock" {
            let walk = !truth(&self.state["walkMode"]);
            self.state["walkMode"] = json!(walk);
            host.say(if walk { "WALK" } else { "RUN" }, 0.8);
            return true;
        }
        if code == "KeyF" && shift {
            return truth(&self.control(host, "care.cycleHold", json!([])));
        }
        if code == "KeyF" {
            self.control(host, "interact", json!([]));
            return true;
        }
        if code == "KeyK" {
            self.control(host, "quickAid", json!([]));
            return true;
        }
        if code == "KeyV" {
            self.controller["view"] = json!(if self.controller["view"] == "first" { "third" } else { "first" });
            host.say(if self.controller["view"] == "first" { "FIRST PERSON" } else { "THIRD PERSON" }, 1.0);
            return true;
        }
        matches!(code, "KeyQ" | "KeyE")
    }
    pub fn debug_input(&mut self, v: &Value) -> bool {
        for (k, v) in v.as_object().into_iter().flatten() {
            self.state["dbg"][k] = v.clone();
        }
        true
    }
    pub fn debug_press(&mut self, actions: &[Value]) -> bool {
        if !truth(&self.state["dbg"]["actions"]) {
            self.state["dbg"]["actions"] = json!([]);
        }
        self.state["dbg"]["actions"].as_array_mut().unwrap().extend_from_slice(actions);
        true
    }
    pub fn clear_input(&mut self) -> bool {
        self.state["dbg"] = json!({});
        true
    }
    pub fn aim(body: &mut Soldier, walker: &mut Walker, yaw: f64, pitch: f64) -> bool {
        let s = &mut body.state;
        for k in ["yaw", "wYaw", "aimYaw", "camYaw"] {
            s[k] = json!(yaw);
        }
        for k in ["pitch", "wPitch", "aimPitch", "camPitch"] {
            s[k] = json!(pitch);
        }
        for k in ["wYawV", "wPitchV", "pendingYaw", "dzYaw", "dzPitch"] {
            s[k] = json!(0);
        }
        walker.state["yaw"] = json!(yaw);
        walker.state["pitch"] = json!(pitch);
        true
    }
    pub fn build(&mut self, input: &Value, v: MarineInputView<'_>, host: &mut dyn MarineInputHost) -> Value {
        let pad = input.get("pad").filter(|p| truth(p) && !truth(&input["keyboardOnly"]));
        let mx = f64::from(host.key_down(&["KeyD"])) - f64::from(host.key_down(&["KeyA"]));
        let my = f64::from(host.key_down(&["KeyW", "ArrowUp"])) - f64::from(host.key_down(&["KeyS", "ArrowDown"]));
        let turn = f64::from(host.key_down(&["ArrowRight"])) - f64::from(host.key_down(&["ArrowLeft"]));
        let shift = host.key_down(&["ShiftLeft", "ShiftRight"]);
        let dt = if truth(&input["dt"]) { n(input, "dt") } else { 0.016 };
        let mut inp = json!({"move":[mx,my],"look":[n(&self.state,"lookX")+turn*2.2*dt,self.state["lookY"]],"sprint":shift&&v.ads<0.5,"holdBreath":shift&&v.ads>0.5,"walk":self.state["walkMode"],"lean":f64::from(host.key_down(&["KeyE"]))-f64::from(host.key_down(&["KeyQ"])),"ads":self.state["held"]["ads"],"fire":self.state["held"]["fire"],"actions":[],"dive":host.key_down(&["KeyC"])});
        self.state["lookX"] = json!(0);
        self.state["lookY"] = json!(0);
        if let Some(pad) = pad {
            let ax = |i: usize| {
                let a = pad["axes"][i].as_f64().unwrap_or(0.0);
                if a.abs() < 0.15 { 0.0 } else { a }
            };
            let button = |i: usize| truth(&pad["buttons"][i]["pressed"]);
            if ax(0) != 0.0 || ax(1) != 0.0 {
                inp["move"] = json!([ax(0), -ax(1)]);
                inp["walk"] = json!(m::hypot2(ax(0), ax(1)) < 0.6);
            }
            inp["look"][0] = json!(inp["look"][0].as_f64().unwrap() + ax(2) * 2.4 * dt);
            inp["look"][1] = json!(inp["look"][1].as_f64().unwrap() - ax(3) * 1.6 * dt);
            if n(&pad["buttons"][7], "value") > 0.4 {
                inp["fire"] = json!(true);
            }
            if n(&pad["buttons"][6], "value") > 0.4 {
                inp["ads"] = json!(true);
            }
            if button(10) {
                inp["sprint"] = json!(true);
            }
            if button(1) {
                inp["dive"] = json!(true);
            }
            if !truth(&self.controller["_padPrev"]) {
                self.controller["_padPrev"] = json!({});
            }
            for i in [0, 1, 2, 3] {
                if button(i) && !truth(&self.controller["_padPrev"][i.to_string()]) {
                    match i {
                        0 => self.press(if v.stance == "stand" { "jump" } else { "stance:stand" }),
                        1 => self.press("stance:crouch"),
                        2 => self.press("reload"),
                        3 => self.press(&format!("slot{}", js_num_str((v.slot + 1.0) % v.slots as f64 + 1.0))),
                        _ => unreachable!(),
                    }
                }
            }
            for i in [0, 1, 2, 3] {
                self.controller["_padPrev"][i.to_string()] = json!(button(i));
            }
        }
        for p in self.state["presses"].as_array().unwrap() {
            let p = p.as_str().unwrap();
            if let Some(stance) = p.strip_prefix("stance:") {
                inp["stance"] = json!(stance);
            } else if p == "bipod" {
                inp["bipod"] = json!(true);
            } else if p == "jump" {
                inp["jump"] = json!(true);
            } else {
                inp["actions"].as_array_mut().unwrap().push(json!(p));
            }
        }
        self.state["presses"] = json!([]);
        for (k, v) in self.state["dbg"].as_object().unwrap() {
            if k == "actions" {
                inp["actions"].as_array_mut().unwrap().extend(v.as_array().unwrap().iter().cloned());
            } else {
                inp[k] = v.clone();
            }
        }
        self.state["dbg"]["actions"] = json!([]);
        for k in ["stance", "bipod", "jump", "look"] {
            self.state["dbg"].as_object_mut().unwrap().remove(k);
        }
        if truth(&self.controller["ui"]) {
            inp["move"] = json!([0, 0]);
            inp["fire"] = json!(false);
            inp["ads"] = json!(false);
            inp["sprint"] = json!(false);
            inp["look"] = json!([0, 0]);
            inp["actions"].as_array_mut().unwrap().retain(|a| {
                let a = a.as_str().unwrap();
                !a.starts_with("slot") && !a.starts_with("reload") && !a.starts_with("law")
            });
        }
        inp
    }
}

impl MarineInput {
    /// marine.js's frame preparation before throwInput/MS.step. The host's grenade drill may then modify this input.
    pub fn prepare_frame(
        &mut self,
        dt: f64,
        input: &mut Value,
        v: MarineInputView<'_>,
        walker: &Walker,
        medical: &mut crate::medical::Medical,
        holding: bool,
        host: &mut dyn MarineInputHost,
    ) -> Value {
        input["dt"] = json!(dt);
        let mut inp = self.build(input, v, host);
        if truth(&self.controller["xrAim"]) && !truth(&self.controller["ui"]) {
            inp["xrAim"] =
                json!({"origin":self.controller["xrAim"]["origin"],"direction":self.controller["xrAim"]["direction"]});
        }
        if v.dead {
            inp["move"] = json!([0, 0]);
            inp["fire"] = json!(false);
            inp["actions"] = json!([]);
        }
        let filter = |inp: &mut Value| {
            inp["actions"].as_array_mut().unwrap().retain(|a| {
                let s = a.as_str().unwrap();
                !["slot", "reload", "law", "gl"].iter().any(|p| s.starts_with(p))
            })
        };
        if holding {
            inp["fire"] = json!(false);
            inp["ads"] = json!(false);
            inp["sprint"] = json!(false);
            filter(&mut inp);
        }
        let aid = truth(&medical.state["action"])
            && truth(&medical.state["action"]["by"])
            && truth(&medical.state["action"]["by"]["self"])
            && !v.dead;
        if aid {
            inp["fire"] = json!(false);
            inp["ads"] = json!(false);
            filter(&mut inp);
            if truth(&inp["sprint"])
                && m::hypot2(inp["move"][0].as_f64().unwrap(), inp["move"][1].as_f64().unwrap()) > 0.3
            {
                medical.cancel_treatment();
                host.say("YOU STOPPED THE SELF AID", 1.2);
            }
            inp["sprint"] = json!(false);
        }
        self.controller["aidT"] =
            json!((if truth(&self.controller["aidT"]) { n(&self.controller, "aidT") } else { 0.0 }) + dt);
        let w = &walker.state;
        let speed = m::hypot2(n(w, "vx"), n(w, "vz"));
        let phase = if truth(&w["swim"]) {
            ((if truth(&self.controller["swimPh"]) { n(&self.controller, "swimPh") } else { 0.0 })
                + dt * (0.55 + 0.5 * super::clamp(speed / 0.9, 0.0, 1.0)))
                % 1.0
        } else {
            0.0
        };
        self.controller["swimPh"] = json!(phase);
        if truth(&w["swim"]) && phase >= 0.35 && self.controller["swimPrev"].as_f64().unwrap_or(0.0) < 0.35 {
            host.effect("infantry.swim", json!([if speed > 0.15 { 1.0 } else { 0.35 }]));
        }
        self.controller["swimPrev"] = self.controller["swimPh"].clone();
        inp
    }
}
