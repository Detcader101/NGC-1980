//! Coupled production viewmodel contracts from infantryanimationbench and firstpersonbench.
use ngc_core::{jsmath as m, rng::Mulberry32, three::Vector3};
use ngc_infantry::{
    bodyvm::BodyOverlay,
    handposes::hand_socket,
    humanfig::HumanFigures,
    rifleman::{RifleEnvironment, Rifleman},
    soldier::Environment,
    throwvm::ThrowOverlay,
    viewmodel::{ViewEvent, ViewLibrary, Viewmodel, solve_arm},
    weapons::{ItemAllocator, SimpleInventory},
};
use serde_json::{Value, json};
use std::sync::Arc;
struct Ground;
impl Environment for Ground {
    fn ground_y(&mut self, _: f64, _: f64) -> Option<f64> {
        Some(0.0)
    }
}
impl RifleEnvironment for Ground {}
struct Fixture {
    r: Rifleman,
    inv: SimpleInventory,
    vm: Viewmodel,
    library: ViewLibrary,
    figures: HumanFigures,
    rng: Mulberry32,
    events: Vec<ViewEvent>,
}
impl Fixture {
    fn new() -> Self {
        let (mut r, mut inv) =
            Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
        r.step(1.0 / 120.0, &json!({}), &mut Ground, &json!({}), &mut inv);
        let mut library = ViewLibrary::default();
        let mut figures = HumanFigures::new();
        let mut rng = Mulberry32::new(19801110);
        let vm = Viewmodel::new(&mut library, &mut figures, &mut || rng.next_f64());
        let mut f = Self { r, inv, vm, library, figures, rng, events: vec![] };
        f.update(0.0);
        f
    }
    fn update(&mut self, dt: f64) {
        self.vm.update(dt, &self.r, &self.events, &mut self.library, &mut self.figures, &mut || self.rng.next_f64());
    }
    fn sim(&mut self, dt: f64, input: &Value) {
        self.r.step(dt, input, &mut Ground, &json!({}), &mut self.inv);
        self.events = self.r.state["events"].as_array().unwrap().iter().cloned().map(Arc::new).collect();
    }
    fn slot(&mut self, slot: usize) {
        self.r.state["slot"] = json!(slot);
    }
    fn body(&mut self, body: &mut BodyOverlay, dt: f64, state: Option<&Value>) {
        let weapon = self.vm.weapon().map(|w| w.group);
        body.update(dt, state, &mut self.vm.model, &mut self.vm.arms, &mut self.vm.hands, weapon);
    }
    fn throwing(&mut self, throwing: &mut ThrowOverlay, dt: f64, state: Option<&Value>) {
        let weapon = self.vm.weapon().map(|w| w.group);
        throwing.update(dt, state, false, self.vm.motion.t, &mut self.vm.model, &self.vm.arms, &self.vm.hands, weapon);
    }
    fn connected(&mut self) -> f64 {
        self.vm.model.update_matrix_world();
        for id in self.vm.model.graph.subtree(self.vm.root) {
            assert!(self.vm.model.graph[id].matrix_world.elements.iter().all(|v| v.is_finite()));
        }
        let mut max = 0.0_f64;
        for (i, arm) in self.vm.arms.iter().enumerate() {
            let up = &self.vm.model.graph[arm.upper];
            let fo = &self.vm.model.graph[arm.forearm];
            let elbow = Vector3::new(0.0, -0.31, 0.0).apply_quaternion(up.quaternion()).add(up.position);
            let cuff = Vector3::new(0.0, -0.28, 0.0).apply_quaternion(fo.quaternion()).add(fo.position);
            let wrist = self.vm.hands[i].pose.wrist.apply_matrix4(&self.vm.model.graph[arm.hand].matrix);
            let error = cuff.distance_to(wrist);
            max = max.max(error);
            assert!(elbow.distance_to(fo.position) < 1e-8);
            assert!(error < 1e-8, "cuff gap {error}");
            assert!((up.position.distance_to(elbow) - 0.31).abs() < 1e-10);
            assert!((fo.position.distance_to(cuff) - 0.28).abs() < 1e-10);
            assert_eq!(up.scale, Vector3::splat(1.0));
            assert_eq!(fo.scale, Vector3::splat(1.0));
            assert!((fo.quaternion().length() - 1.0).abs() < 1e-6);
        }
        max
    }
    fn hands(&self) -> [Vector3; 2] {
        self.vm.arms.each_ref().map(|a| self.vm.model.graph[a.hand].position)
    }
}
fn shot(key: &str) -> ViewEvent {
    Arc::new(json!({"e":"wpn","weapon":key,"ev":{"e":"shot","w":key}}))
}
#[test]
fn original_queued_event_substeps_authority_overflow_and_old_weapon_contracts() {
    let mut f = Fixture::new();
    let events = vec![shot("M16A1"), shot("M16A1"), shot("M16A1")];
    f.vm.enqueue_events(&events);
    f.vm.enqueue_events(&events);
    f.events = events;
    for _ in 0..12 {
        f.update(1.0 / 60.0);
    }
    assert_eq!(f.vm.motion.shots, 3);
    assert_eq!(f.vm.events.queued(), 0);
    assert_eq!(f.vm.brass_allocated, 3);
    for source in ["body", "walker"] {
        let mut f = Fixture::new();
        f.vm.events.landing_source = source.into();
        f.events = vec![
            Arc::new(json!({"e":"body","ev":{"e":"land","v":5}})),
            Arc::new(json!({"e":"walker","ev":{"e":"land","v":5}})),
        ];
        f.vm.enqueue_events(&f.events);
        for _ in 0..5 {
            f.update(1.0 / 60.0);
        }
        assert_eq!(f.vm.motion.landings, 1);
        assert!(f.vm.motion.land.position < 0.0 && f.vm.motion.land.position.abs() < 0.02);
    }
    let mut f = Fixture::new();
    f.vm.enqueue_events(&(0..80).map(|_| shot("M16A1")).collect::<Vec<_>>());
    assert_eq!(f.vm.events.queued(), 64);
    assert_eq!(f.vm.events.dropped, 16);
    f.update(0.0);
    assert_eq!(f.vm.motion.shots, 64);
    assert_eq!(f.vm.brass.len(), 24);
    assert!(f.vm.brass_allocated <= 24);
    let mut f = Fixture::new();
    f.vm.enqueue_events(&[shot("M72A2"), shot("M1911A1")]);
    f.update(1.0 / 60.0);
    assert_eq!(f.vm.motion.shots, 2);
    assert!(f.vm.brass.is_empty());
    assert_eq!(f.vm.motion.kick[0].position, 0.0);
    assert_eq!(f.vm.motion.kick[1].position, 0.0);
}
#[test]
fn original_fixed_step_events_survive_until_render() {
    let mut f = Fixture::new();
    f.r.cur_mut().unwrap().state["mode"] = json!(2);
    let mut count = 0;
    for i in 0..240 {
        f.sim(1.0 / 120.0, &json!({"fire":true}));
        count += f.events.iter().filter(|e| e["e"] == "wpn" && e["ev"]["e"] == "shot").count();
        f.vm.enqueue_events(&f.events);
        if i % 5 == 4 {
            for _ in 0..5 {
                f.update(1.0 / 120.0);
            }
        }
    }
    assert!(count > 10);
    assert_eq!(f.vm.motion.shots, count as u64);
    assert_eq!(f.vm.events.dropped, 0);
}
#[test]
fn original_brass_expiration_reuses_geometry_and_flash_latches_until_a_frame() {
    let mut f = Fixture::new();
    for pass in 0..2 {
        let before = f.vm.brass_allocated;
        for _ in 0..200 {
            f.vm.enqueue_events(&[shot("M16A1")]);
            f.update(1.0 / 120.0);
        }
        f.update(1.0);
        assert!(f.vm.brass_allocated <= 24);
        assert!(f.vm.brass.is_empty());
        if pass == 1 {
            assert_eq!(f.vm.brass_allocated, before);
        }
    }
    let mut f = Fixture::new();
    f.vm.enqueue_events(&[shot("M16A1")]);
    for _ in 0..6 {
        f.update(1.0 / 60.0);
    }
    assert!(f.vm.model.graph[f.vm.flash].visible);
    f.vm.rendered();
    f.update(0.0);
    assert!(!f.vm.model.graph[f.vm.flash].visible);
}
#[test]
fn original_cached_weapons_reset_mechanics_and_transient_reset_preserves_gameplay() {
    let mut f = Fixture::new();
    let rifle = f.vm.weapon().unwrap().group;
    let magazine = f.vm.hand_magazine.unwrap();
    f.r.cur_mut().unwrap().replace_action(json!({"name":"checkMag","t":0.5,"dur":1,"keys":[]}));
    f.update(0.2);
    assert!(f.vm.model.graph[magazine].visible);
    f.r.cur_mut().unwrap().cancel();
    for slot in [1, 2, 3, 0] {
        f.slot(slot);
        f.update(0.2);
    }
    assert_eq!(f.vm.weapon().unwrap().group, rifle);
    assert_eq!(f.vm.hand_magazine, Some(magazine));
    assert!(!f.vm.model.graph[magazine].visible);
    assert_eq!(f.vm.action.state["mag"], "in");
    assert_eq!(f.vm.weapons.len(), 4);
    f.vm.enqueue_events(&[shot("M16A1"), Arc::new(json!({"e":"body","ev":{"e":"land","v":5}}))]);
    f.update(1.0 / 60.0);
    f.vm.enqueue_events(&[shot("M16A1")]);
    let gameplay = f.r.snapshot();
    let mag = f.r.cur().unwrap().state["mag"].clone();
    f.vm.reset_motion();
    assert_eq!(f.vm.events.queued(), 0);
    assert!(f.vm.brass.is_empty());
    assert_eq!(f.vm.motion.shots, 1);
    assert_eq!(f.vm.motion.last_yaw, None);
    assert_eq!(f.vm.motion.last_pitch, None);
    assert_eq!(f.r.snapshot(), gameplay);
    assert_eq!(f.r.cur().unwrap().state["mag"], mag);
    assert_eq!(f.vm.weapon().unwrap().group, rifle);
    f.update(0.0);
    assert!(f.vm.model.graph[rifle].position.x.is_finite());
}
#[test]
fn original_full_ads_suppresses_all_decorative_motion_in_the_retained_model() {
    let mut f = Fixture::new();
    for key in ["aimYaw", "camYaw", "aimPitch", "camPitch"] {
        f.r.soldier.state[key] = json!(0);
    }
    f.r.soldier.state["ads"] = json!(1);
    f.update(0.0);
    let gun = f.vm.weapon().unwrap().group;
    let p = f.vm.model.graph[gun].position;
    let q = f.vm.model.graph[gun].quaternion();
    for i in 0..240 {
        let phase = i as f64 * 0.1;
        let s = &mut f.r.soldier.state;
        s["gaitPhase"] = json!(phase);
        s["gait"] = json!(if i % 3 != 0 { "run" } else { "walk" });
        s["speed"] = json!(4);
        s["vel"]["x"] = json!(m::sin(phase) * 4.0);
        s["vel"]["z"] = json!(-4);
        s["breathPhase"] = json!(phase);
        f.update(1.0 / 60.0);
        assert!(f.vm.model.graph[gun].position.distance_to(p) < 1e-10);
        assert!(f.vm.model.graph[gun].quaternion().angle_to(q) < 1e-7);
    }
}
#[test]
fn original_presentation_leaves_gameplay_identical_through_real_actions_and_shots() {
    let mut f = Fixture::new();
    let (mut control, mut inv) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    control.step(1.0 / 120.0, &json!({}), &mut Ground, &json!({}), &mut inv);
    for i in 0..960 {
        let input = json!({"move":[0,if i>700{1}else{0}],"ads":i>600,"fire":i>600&&i<700,"actions":if i==0{vec!["reload"]}else if i==560{vec!["inspect"]}else{vec![]}});
        f.sim(1.0 / 120.0, &input);
        control.step(1.0 / 120.0, &input, &mut Ground, &json!({}), &mut inv);
        f.vm.enqueue_events(&f.events);
        f.update(1.0 / 120.0);
    }
    assert_eq!(f.r.snapshot(), control.snapshot());
    assert_eq!(f.r.soldier.state, control.soldier.state);
    for (a, b) in f.r.slots.iter().zip(&control.slots) {
        assert_eq!(a.state, b.state);
    }
}
#[test]
fn original_weapon_support_contacts_and_overlay_connected_wrists() {
    let mut f = Fixture::new();
    for slot in [0, 1] {
        for ads in [0, 1] {
            f.slot(slot);
            f.r.soldier.state["ads"] = json!(ads);
            f.update(0.0);
            f.connected();
            let w = f.vm.weapon().unwrap();
            let socket = hand_socket(&w.key, "L", "fore", w.part("glBarrel").is_some()).unwrap();
            let g = &f.vm.model.graph[w.group];
            let expected = w
                .anchor("fore")
                .add(Vector3::new(socket.offset[0], socket.offset[1], socket.offset[2]))
                .apply_quaternion(g.quaternion())
                .add(g.position);
            let rotation = g.quaternion().multiply(socket.rotation);
            assert!(f.vm.model.graph[f.vm.arms[0].hand].position.distance_to(expected) < 1e-8);
            assert!(f.vm.model.graph[f.vm.arms[0].hand].quaternion().angle_to(rotation) < 1e-7);
        }
    }
    let mut body = BodyOverlay::new(&mut f.vm.model, f.vm.arms[1].hand);
    for mode in ["aid", "swim", "ladder"] {
        for pitch in [-1.2, -0.6, 0.0, 0.7] {
            for i in 0..45 {
                f.update(1.0 / 60.0);
                f.body(&mut body,1.0/60.0,Some(&json!({"mode":mode,"pitch":pitch,"region":"legL","item":"dress","speed":0.8,"climbY":i as f64/60.0})));
                f.connected();
            }
        }
    }
    let mut throwing = ThrowOverlay::new_in(&mut f.vm.model, f.vm.root, &f.vm.arms);
    for under in [false, true] {
        for phase in ["draw", "pin", "ready", "cook", "throw", "recover"] {
            for i in 0..=40 {
                f.update(1.0 / 120.0);
                f.throwing(
                    &mut throwing,
                    1.0 / 120.0,
                    Some(&json!({"kind":"frag","phase":phase,"p":i as f64/40.0,"under":under})),
                );
                f.connected();
                let actual = f.vm.model.graph.get_world_position(throwing.held);
                assert!(actual.distance_to(throwing.rel) < 1e-8);
            }
        }
    }
}
#[test]
fn original_body_overlay_zero_weight_entry_exit_is_continuous_on_rifle_and_mg() {
    for slot in [0, 1] {
        let mut f = Fixture::new();
        f.slot(slot);
        for mode in ["aid", "swim", "ladder"] {
            let mut body = BodyOverlay::new(&mut f.vm.model, f.vm.arms[1].hand);
            let state = json!({"mode":mode,"pitch":-0.8,"region":"legL","item":"dress","speed":0,"climbY":1});
            f.update(0.0);
            let mut previous = f.hands();
            let mut sample = |f: &mut Fixture, body: &mut BodyOverlay, dt, st: Option<&Value>, limit| {
                f.update(0.0);
                f.body(body, dt, st);
                f.connected();
                for (p, old) in f.hands().into_iter().zip(&mut previous) {
                    let step = p.distance_to(*old);
                    assert!(step < limit, "{mode} wrist step{step} at{}", body.k);
                    *old = p;
                }
            };
            sample(&mut f, &mut body, 1e-6, Some(&state), 1e-6);
            for _ in 0..60 {
                sample(&mut f, &mut body, 1.0 / 240.0, Some(&state), 0.04);
            }
            while body.k > 1.0 / 240.0 / 0.3 + 1e-6 {
                sample(&mut f, &mut body, 1.0 / 240.0, None, 0.04);
            }
            let dt = (body.k - 1e-6) * 0.3;
            sample(&mut f, &mut body, dt, None, 0.04);
            sample(&mut f, &mut body, 1e-6, None, 1e-6);
            assert_eq!(body.k, 0.0);
        }
    }
}
#[test]
fn original_firstperson_886_pose_cuff_finite_and_overlay_sequence() {
    let mut f = Fixture::new();
    let mut poses = 0;
    let mut max_cuff = 0.0_f64;
    let actions = [
        vec![
            "tactical",
            "speed",
            "charge",
            "boltRelease",
            "fa",
            "ia",
            "remedialStuck",
            "remedialDouble",
            "checkMag",
            "checkChamber",
            "inspect",
        ],
        vec!["reload", "open", "ia", "inspect"],
        vec!["reload", "charge", "ia", "remedialStuck", "barrel", "breakBelt", "checkChamber", "inspect"],
        vec!["extend", "arm", "collapse", "ia", "inspect"],
        vec!["tactical", "speed", "charge", "ia", "checkMag", "checkChamber", "inspect"],
    ];
    for (set, (slot, gl)) in [(0, false), (0, true), (1, false), (2, false), (3, false)].into_iter().enumerate() {
        f.slot(slot);
        f.r.state["glMode"] = json!(gl);
        for stance in ["stand", "crouch", "prone"] {
            for ads in [0.0, 0.5, 1.0] {
                for lower in [0.0, 0.5, 1.0] {
                    let s = &mut f.r.soldier.state;
                    for k in ["stance", "stanceFrom", "stanceTo"] {
                        s[k] = json!(stance);
                    }
                    s["stanceT"] = json!(1);
                    s["ads"] = json!(ads);
                    s["lower"] = json!(lower);
                    s["bipod"] = json!(false);
                    f.update(1.0 / 60.0);
                    max_cuff = max_cuff.max(f.connected());
                    poses += 1;
                }
            }
        }
        for k in ["stance", "stanceFrom", "stanceTo"] {
            f.r.soldier.state[k] = json!("stand");
        }
        f.r.soldier.state["stanceT"] = json!(1);
        f.r.soldier.state["ads"] = json!(0);
        f.r.soldier.state["lower"] = json!(0);
        for name in &actions[set] {
            for i in 0..=20 {
                f.r.cur_mut().unwrap().replace_action(json!({"name":name,"t":i as f64/20.0,"dur":1}));
                f.update(1.0 / 60.0);
                max_cuff = max_cuff.max(f.connected());
                poses += 1;
            }
        }
        f.r.cur_mut().unwrap().state["act"] = Value::Null;
    }
    f.slot(0);
    f.r.state["glMode"] = json!(false);
    let launcher = f.r.slots[0].gl.take();
    for ads in [0.0, 0.5, 1.0] {
        f.r.soldier.state["ads"] = json!(ads);
        f.update(1.0 / 60.0);
        max_cuff = max_cuff.max(f.connected());
        poses += 1;
    }
    f.r.slots[0].gl = launcher;
    for i in 0..2 {
        let arm = f.vm.arms[i].clone();
        for target in [arm.shoulder, arm.shoulder.add(arm.pole), Vector3::new(0.0, -1.0, -1.0)] {
            let q = f.vm.model.graph[arm.hand].quaternion();
            let local = f.vm.hands[i].pose.wrist.apply_quaternion(q);
            f.vm.model.graph[arm.hand].position = target.sub(local);
            f.vm.model.graph[arm.hand].update_matrix();
            solve_arm(&mut f.vm.model, &arm, target, false);
            max_cuff = max_cuff.max(f.connected());
            poses += 1;
        }
    }
    for key in ["stance", "stanceFrom", "stanceTo"] {
        f.r.soldier.state[key] = json!("stand");
    }
    f.r.soldier.state["stanceT"] = json!(1);
    f.r.soldier.state["ads"] = json!(0);
    f.r.soldier.state["lower"] = json!(0);
    f.r.soldier.state["gait"] = json!("idle");
    for _ in 0..60 {
        f.update(1.0 / 60.0);
    }
    f.r.soldier.state["gait"] = json!("sprint");
    f.update(1.0 / 60.0);
    assert!(f.vm.motion.gait.position > 0.0 && f.vm.motion.gait.position < 0.4);
    let yaw = f.r.soldier.state["camYaw"].as_f64().unwrap();
    f.r.soldier.state["camYaw"] = json!(yaw + 1.0);
    f.update(0.5);
    assert!(f.vm.motion.lag[0].position.is_finite() && f.vm.motion.lag[0].position.abs() < 0.1);
    f.r.soldier.state["gait"] = json!("idle");
    let mut body = BodyOverlay::new(&mut f.vm.model, f.vm.arms[1].hand);
    for state in [
        json!({"mode":"ladder","climbY":1.83,"pitch":0.3}),
        json!({"mode":"swim","speed":0.8,"pitch":-0.2}),
        json!({"mode":"aid","region":"legR","item":"dress","pitch":-0.65}),
    ] {
        for _ in 0..35 {
            f.update(1.0 / 60.0);
            f.body(&mut body, 1.0 / 60.0, Some(&state));
        }
        let before = f.hands();
        f.update(1.0 / 60.0);
        f.body(&mut body, 1.0 / 60.0, None);
        for (p, old) in f.hands().into_iter().zip(before) {
            assert!(p.distance_to(old) < 0.035);
        }
        max_cuff = max_cuff.max(f.connected());
        poses += 1;
        for _ in 0..30 {
            f.update(1.0 / 60.0);
            f.body(&mut body, 1.0 / 60.0, None);
        }
    }
    for slot in [0, 1, 2, 3] {
        f.slot(slot);
        f.r.state["glMode"] = json!(false);
        f.update(1.0 / 60.0);
        let wrist = f.vm.hands.each_ref().map(|h| h.pose.wrist);
        let state = json!({"mode":"ladder","climbY":1.83,"pitch":0.15});
        f.body(&mut body, 0.125, Some(&state));
        for (i, h) in f.vm.hands.iter().enumerate() {
            let rail = h.pose.rail_wrist.unwrap();
            assert_eq!(h.pose.weights[1], 0.5);
            assert!(h.pose.wrist.distance_to(wrist[i].lerp(rail, 0.5)) < 1e-9);
        }
        f.update(1.0 / 60.0);
        f.body(&mut body, 0.125, Some(&state));
        for h in &f.vm.hands {
            assert_eq!(h.pose.weights[0], 0.0);
            assert_eq!(h.pose.weights[1], 1.0);
        }
        max_cuff = max_cuff.max(f.connected());
        poses += 1;
        for _ in 0..30 {
            f.update(1.0 / 60.0);
            f.body(&mut body, 1.0 / 60.0, None);
        }
        f.update(1.0 / 60.0);
        for h in &f.vm.hands {
            assert_eq!(h.pose.weights[1], 0.0);
            assert!(h.pose.wrist.distance_to(h.pose.profile_wrist) < 1e-9);
        }
    }
    f.body(&mut body, 0.125, Some(&json!({"mode":"swim","speed":0,"pitch":0})));
    for h in &f.vm.hands {
        assert!(h.pose.weights[0] > 0.4 && h.pose.weights[0] < 0.6);
    }
    assert_eq!(poses, 886);
    assert!(max_cuff < 1e-6);
    println!("PASS original{poses} retained weapon/action/body/degenerate poses; max cuff{max_cuff}");
}
