use ngc_infantry::foot::{
    FootServices, MarineDefaultControl as C, MarineInput, MarineInputHost, MarineInputTrigger as T, MarineInputView,
    MarineShift,
};
use serde_json::{Value, json};
use std::collections::HashSet;
#[derive(Default)]
struct Host {
    keys: HashSet<String>,
    calls: Vec<(String, Value)>,
}
impl FootServices for Host {
    fn key_down(&mut self, codes: &[&str]) -> bool {
        codes.iter().any(|c| self.keys.contains(*c))
    }
    fn effect(&mut self, _: &str, _: Value) -> Value {
        Value::Null
    }
    fn say(&mut self, _: &str, _: f64) {}
    fn on_death(&mut self, _: &str) {}
}
impl MarineInputHost for Host {
    fn control(&mut self, name: &str, args: Value, _: &mut Value, controller: &mut Value) -> Value {
        self.calls.push((name.into(), args.clone()));
        if name == "openScreen" {
            controller["ui"] = args[0].clone();
        }
        if name == "closeScreens" {
            controller["ui"] = Value::Null;
        }
        json!(true)
    }
}
fn view() -> MarineInputView<'static> {
    MarineInputView {
        ads: 0.0,
        stance: "stand",
        slot: 0.0,
        slots: 4,
        current_key: Some("M16A1"),
        grenade_launcher: false,
        dead: false,
    }
}
#[test]
fn static_menu_export_covers_devices_and_leaves_program_actions_to_the_host() {
    let a = MarineInput::default_actions();
    assert!(std::ptr::eq(a, MarineInput::default_actions()));
    assert_eq!(a.len(), 60);
    let mut devices = [false; 7];
    for row in a {
        assert!(
            !row.id.is_empty()
                && !row.label.is_empty()
                && !row.context.is_empty()
                && !row.output.is_empty()
                && !row.controls.is_empty()
        );
        for c in row.controls {
            let i = match c {
                C::Key(k) => {
                    assert!(!["F9", "Escape", "KeyY", "F8"].contains(k));
                    0
                }
                C::MouseButton(_) => 1,
                C::MouseMotion => 2,
                C::Wheel(_) => 3,
                C::PadAxis(_) => 4,
                C::PadButton(_) => 5,
                C::PadTrigger(_) => 6,
            };
            devices[i] = true;
        }
    }
    assert!(devices.into_iter().all(|v| v));
}
#[test]
fn exported_keyboard_action_defaults_drive_the_real_collector() {
    let commands = [
        "mode",
        "charge",
        "fa",
        "sightUp",
        "sightDown",
        "ia",
        "remedial",
        "checkMag",
        "checkChamber",
        "stance:crouch",
        "stance:prone",
        "stance:stand",
        "jump",
        "bipod",
        "gl",
        "law",
        "slot1",
        "slot2",
        "slot3",
        "slot4",
    ];
    let mut checked = 0;
    for row in MarineInput::default_actions() {
        if row.trigger != T::Press || !commands.contains(&row.output) {
            continue;
        }
        for c in row.controls {
            let C::Key(key) = c else { continue };
            let mut v = view();
            if row.context.starts_with("not standing") {
                v.stance = "crouch";
            }
            v.grenade_launcher = row.output == "gl";
            if row.output == "law" {
                v.current_key = Some("M72A2");
            }
            let mut m = MarineInput::default();
            let mut host = Host::default();
            assert!(m.key(key, &json!({"shiftKey":row.shift==MarineShift::Required}), 1000.0, v, &mut host));
            assert!(m.state["presses"].as_array().unwrap().iter().any(|v| v == row.output), "{} {:?}", row.id, c);
            checked += 1;
        }
    }
    assert!(checked >= 20);
}
#[test]
fn exported_held_defaults_and_mouse_buttons_drive_actual_frame_fields() {
    for row in MarineInput::default_actions() {
        if row.trigger != T::Hold {
            continue;
        }
        for c in row.controls {
            let C::Key(key) = c else { continue };
            let mut m = MarineInput::default();
            let mut host = Host::default();
            host.keys.insert((*key).into());
            let mut v = view();
            if row.id == "breath" {
                v.ads = 1.0;
            }
            let got = m.build(&json!({}), v, &mut host);
            match row.output {
                "move[1]+" => assert_eq!(got["move"][1].as_f64(), Some(1.0)),
                "move[1]-" => assert_eq!(got["move"][1].as_f64(), Some(-1.0)),
                "move[0]+" => assert_eq!(got["move"][0].as_f64(), Some(1.0)),
                "move[0]-" => assert_eq!(got["move"][0].as_f64(), Some(-1.0)),
                "look[0]+" => assert!(got["look"][0].as_f64().unwrap() > 0.0),
                "look[0]-" => assert!(got["look"][0].as_f64().unwrap() < 0.0),
                "lean+" => assert_eq!(got["lean"].as_f64(), Some(1.0)),
                "lean-" => assert_eq!(got["lean"].as_f64(), Some(-1.0)),
                field => assert_eq!(got[field], true, "{}", row.id),
            }
        }
    }
    for row in MarineInput::default_actions() {
        for c in row.controls {
            let C::MouseButton(button) = c else { continue };
            let mut m = MarineInput::default();
            m.mouse_down(*button as i32, true, true);
            assert_eq!(m.state["held"][if row.id == "fire" { "fire" } else { "ads" }], true);
            m.mouse_up(*button as i32);
            assert_eq!(m.state["held"][if row.id == "fire" { "fire" } else { "ads" }], false);
        }
    }
}
#[test]
fn reload_variants_and_host_callbacks_match_the_exported_defaults() {
    let mut m = MarineInput::default();
    let mut h = Host::default();
    m.key("KeyR", &json!({}), 1000.0, view(), &mut h);
    m.advance_clock(1299.0);
    assert!(m.state["presses"].as_array().unwrap().is_empty());
    m.advance_clock(1300.0);
    assert_eq!(m.state["presses"], json!(["reload"]));
    let mut m = MarineInput::default();
    m.key("KeyR", &json!({}), 1000.0, view(), &mut h);
    m.key("KeyR", &json!({}), 1100.0, view(), &mut h);
    m.advance_clock(2000.0);
    assert_eq!(m.state["presses"], json!(["reloadSpeed"]));
    for (code, shift, call) in [
        ("KeyG", false, "throwGrenade"),
        ("KeyG", true, "throwGrenade"),
        ("Semicolon", false, "throwGrenade"),
        ("Quote", false, "throwGrenade"),
        ("KeyF", false, "interact"),
        ("KeyF", true, "care.cycleHold"),
        ("KeyK", false, "quickAid"),
        ("KeyI", false, "openScreen"),
        ("KeyH", false, "openScreen"),
    ] {
        let mut m = MarineInput::default();
        let mut h = Host::default();
        assert!(m.key(code, &json!({"shiftKey":shift}), 1000.0, view(), &mut h));
        assert_eq!(h.calls[0].0, call);
        if call == "throwGrenade" && (shift || code != "KeyG") {
            assert_eq!(h.calls[0].1, json!(["smoke"]));
        }
    }
}
