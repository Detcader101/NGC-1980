use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::soldier::{self as s, Environment, Soldier};
use serde_json::{Value, json};
struct Env(Value);
impl Environment for Env {
    fn on_stair(&mut self) -> bool {
        self.0["stair"] == true
    }
    fn rest_at(&mut self, _p: [f64; 3], _yaw: f64) -> bool {
        self.0["rest"] == true
    }
    fn move_by(&mut self, p: [f64; 3], _dx: f64, dz: f64, _r: f64, _h: f64) -> Option<s::MoveResult> {
        if self.0["block"] == true {
            Some(s::MoveResult { x: p[0], z: p[2] + dz, blocked_x: true, blocked_z: false })
        } else {
            None
        }
    }

    fn ground_y(&mut self, x: f64, z: f64) -> Option<f64> {
        let n = |k: &str| self.0[k].as_f64().unwrap_or(0.0);
        Some(x * n("slopeX") + z * n("slopeZ") + if z < -0.15 { n("step") } else { 0.0 })
    }
    fn surface(&mut self, _x: f64, _z: f64) -> String {
        self.0["surface"].as_str().unwrap_or("grass").into()
    }
    fn water_depth(&mut self, _x: f64, _z: f64) -> f64 {
        self.0["water"].as_f64().unwrap_or(0.0)
    }
    fn headroom(&mut self, _pos: [f64; 3]) -> Option<f64> {
        Some(self.0["headroom"].as_f64().unwrap_or(3.0))
    }
}
#[test]
fn soldier_body_and_isolated_steps() {
    let mut init = Acc::new("soldier definitions/constructors", Tol::EXACT);
    let mut replay = Acc::new("soldier isolated movement/physiology/aim/RNG", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/soldier.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if let Some(states) = c["steps"].as_array() {
            let mut body = Soldier::new(&c["input"]);
            let mut rng = Mulberry32::new(c["input"]["seed"].as_u64().unwrap() as u32);
            init.json(&json!({"soldier":body.snapshot(),"rng":rng.state()}), &states[0]["state"], name);
            for (i, step) in states.iter().enumerate() {
                let state = &step["state"];
                let at = format!("{name}/{i}");
                body.load_snapshot(&state["soldier"]);
                rng = Mulberry32::new(state["rng"].as_u64().unwrap() as u32);
                replay.json(&json!({"soldier":body.snapshot(),"rng":rng.state()}), state, &format!("{at} restore"));
                let cmd = &step["input"];
                let mut env = Env(cmd["env"].clone());
                let mods = cmd.get("mods").cloned().unwrap_or(json!({}));
                body.with_shared_rng(&mut rng, |b| {
                    b.step(f64_of(&cmd["dt"]), &cmd["input"], &mut env, &mods, cmd.get("weapon"))
                });
                replay.json(&json!({"soldier":body.snapshot(),"rng":rng.state()}), &step["next"], &at);
                steps += 1;
            }
        } else {
            init.json(&s::data()[c["input"]["fn"].as_str().unwrap()], &c["output"], name);
        }
    }
    assert_eq!(steps, 1350);
    assert!(init.report());
    assert!(replay.report());
}
#[test]
fn soldier_recoil_pose_injuries_and_host_environment() {
    let mut a = Acc::new("soldier recoil/pose/injuries/host callbacks", Tol::DEFAULT);
    let mut exact = Acc::new("soldier metabolic arithmetic", Tol::EXACT);
    let mut steps = 0;
    for c in Golden::load("infantry/soldier-more.reference.json").cases() {
        if let Some(states) = c["steps"].as_array() {
            let mut b = Soldier::new(&c["input"]);
            if let Some(patch) = c["input"]["patch"].as_object() {
                for (k, v) in patch {
                    b.state[k] = v.clone();
                }
            }
            let first = &states[0]["state"];
            a.json(
                &json!({"soldier":b.snapshot(),"pose":b.pose(),"rng":b.rng.state()}),
                first,
                &format!("{} constructor", c["name"]),
            );
            for (i, step) in states.iter().enumerate() {
                let at = format!("{}/{i}", c["name"]);
                b.load_snapshot(&step["state"]["soldier"]);
                b.rng = Mulberry32::new(step["state"]["rng"].as_u64().unwrap() as u32);
                a.json(
                    &json!({"soldier":b.snapshot(),"pose":b.pose(),"rng":b.rng.state()}),
                    &step["state"],
                    &format!("{at} restore"),
                );
                let cmd = &step["input"];
                match cmd["op"].as_str() {
                    Some("recoil") => b.recoil(&cmd["shot"]),
                    Some("place") => {
                        let p = &cmd["at"];
                        b.place(f64_of(&p[0]), f64_of(&p[1]), f64_of(&p[2]), f64_of(&p[3]), p[4].as_str().unwrap());
                    }
                    _ => {
                        b.step(
                            f64_of(&cmd["dt"]),
                            &cmd["input"],
                            &mut Env(cmd["env"].clone()),
                            &cmd["mods"],
                            cmd.get("weapon"),
                        );
                    }
                }
                a.json(&json!({"soldier":b.snapshot(),"pose":b.pose(),"rng":b.rng.state()}), &step["next"], &at);
                steps += 1;
            }
        } else if c["input"]["fn"] == "metabolicDemand" {
            exact.val(s::metabolic_demand(&c["input"]["args"][0]), &c["output"], || c["name"].to_string());
        } else {
            a.val(s::tobler(f64_of(&c["input"]["args"][0])), &c["output"], || c["name"].to_string());
        }
    }
    println!("{steps} additional isolated soldier steps");
    assert!(exact.report());
    assert!(a.report());
}
