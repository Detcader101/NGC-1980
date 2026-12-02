use super::*;
use ngc_infantry::{
    foot::{FootMarine, FootServices, FootWorld},
    footsim::Walker,
};
struct Controller<'a> {
    w: Walker,
    state: Value,
    tape: Rc<RefCell<Tape<'a>>>,
}
impl Controller<'_> {
    fn get(&self, name: &str, args: Value) -> Value {
        self.tape.borrow_mut().call(&format!("marine.{name}"), args)["result"].clone()
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        let c = self.tape.borrow_mut().call(&format!("marine.{name}"), args);
        if let Some(after) = c.get("after") {
            self.state = after["marine"].clone();
            self.w.state = after["walker"].clone();
        }
        c["result"].clone()
    }
}
impl FootMarine for Controller<'_> {
    fn walker(&self) -> &Walker {
        &self.w
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.w
    }
    fn place(&mut self, x: f64, y: f64, z: f64, yaw: f64) {
        self.w.place(x, y, z, yaw);
    }
    fn spawned(&mut self, fresh: bool) {
        self.call("spawned", json!([fresh]));
    }
    fn exit(&mut self) {
        self.call("exit", json!([]));
    }
    fn key(&mut self, code: &str, event: &Value) -> bool {
        self.call("key", json!([code, event])).as_bool().unwrap()
    }
    fn look_by(&mut self, dx: f64, dy: f64) {
        self.call("look", json!([dx, dy]));
    }
    fn update(&mut self, dt: f64, input: &mut Value, _: &mut dyn FootWorld, _: &mut dyn FootServices) {
        self.call("update", json!([dt, input]));
    }
    fn after_war(&mut self, _: &mut dyn FootWorld) -> Option<Value> {
        Some(self.call("afterWar", json!([])))
    }
    fn is_dead(&self) -> bool {
        self.get("isDead", json!([])).as_bool().unwrap()
    }
    fn cause(&self) -> String {
        self.get("cause", json!([])).as_str().unwrap().into()
    }
    fn mark_dead(&mut self, why: &str) {
        self.state["MS"]["dead"] = json!(true);
        self.state["MS"]["cause"] = json!(why);
    }
    fn on_death(&mut self) {
        self.call("onDeath", json!([]));
    }
    fn hurt(&mut self, a: f64, why: &str, at: Option<Vector3>, dir: Option<Vector3>, kind: &Value) {
        self.call("hurt", json!([a, why, at.map(xyz), dir.map(xyz), kind]));
    }
    fn detect(&self) -> f64 {
        num(&self.get("detect", json!([])))
    }
    fn first_person(&self) -> bool {
        self.get("firstPerson", json!([])).as_bool().unwrap()
    }
    fn fov(&self, b: f64) -> f64 {
        num(&self.get("fov", json!([b])))
    }
    fn camera(&mut self, cam: &mut Camera, dt: f64, _: &mut dyn FootWorld) {
        let c=self.tape.borrow_mut().call("marine.camera",json!([{"position":xyz(cam.position),"quaternion":[cam.quaternion.x,cam.quaternion.y,cam.quaternion.z,cam.quaternion.w]},dt]));
        cam.position = vec(&c["after"]["position"]);
        let q = &c["after"]["quaternion"];
        cam.quaternion = Quaternion::new(num(&q[0]), num(&q[1]), num(&q[2]), num(&q[3]));
    }
    fn render(&mut self, dt: f64, time: f64, fp: bool, vis: bool) {
        self.call("render", json!([dt, time, fp, vis]));
    }
    fn overlay(&mut self) {
        self.call("overlay", json!([]));
    }
    fn hud(&mut self) -> Value {
        self.call("hud", json!([]))
    }
    fn ui_open(&self) -> bool {
        self.state["ui"] == true
    }
}
fn snapshot_marine(f: &FootCraft, m: &Controller<'_>, cam: &Camera, last: &Value) -> Value {
    json!({"craft":f.state,"walker":m.w.state,"walkerScratch":{"sample":m.w.sample,"collision":m.w.collision},"scratch":{"intent":f.intent,"jumpWas":f.jump_was,"fireWas":f.fire_was,"bob":f.bob},"weapon":null,"medical":null,"marine":m.state,"camera":{"position":xyz(cam.position),"quaternion":[cam.quaternion.x,cam.quaternion.y,cam.quaternion.z,cam.quaternion.w]},"last":last})
}
#[test]
fn source_real_marine_controller_forwarding_order_and_craft_lifetimes() {
    let g = Golden::load("infantry/foot-marine.reference.json");
    let mut raw = Acc::new("foot Marine forwarding restoration", Tol::EXACT);
    let mut out = Acc::new("foot Marine lifetime/forwarding", Tol::EXACT);
    let mut args = Acc::new("foot ordered Marine/ground/effect calls", Tol::EXACT);
    let mut steps = 0;
    for c in g.cases() {
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"].as_str().unwrap());
            let st = &s["state"];
            let mut f = FootCraft {
                state: st["craft"].clone(),
                intent: st["scratch"]["intent"].clone(),
                jump_was: st["scratch"]["jumpWas"].as_bool().unwrap(),
                fire_was: st["scratch"]["fireWas"].as_bool().unwrap(),
                bob: num(&st["scratch"]["bob"]),
            };
            let tape = Rc::new(RefCell::new(Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                spec: s["next"]["spec"].clone(),
                ship: s["next"]["ship"].clone(),
            }));
            let mut world = World(tape.clone());
            let mut services = Services(tape.clone());
            let mut m = Controller { w: Walker::default(), state: st["marine"].clone(), tape: tape.clone() };
            m.w.state = st["walker"].clone();
            m.w.sample = st["walkerScratch"]["sample"].clone();
            m.w.collision = st["walkerScratch"]["collision"].clone();
            let q = &st["camera"]["quaternion"];
            let mut cam = Camera {
                position: vec(&st["camera"]["position"]),
                quaternion: Quaternion::new(num(&q[0]), num(&q[1]), num(&q[2]), num(&q[3])),
            };
            let mut last = st["last"].clone();
            raw.json(&snapshot_marine(&f, &m, &cam, &last), &expected(st), &at);
            let cmd = &s["input"];
            if cmd["op"] == "marinePatch" {
                patch(&mut m.state, &cmd["value"]);
                last = Value::Null;
            } else {
                let mut actor = FootActor::Marine(&mut m);
                last = match cmd["op"].as_str() {
                    Some("projection") => {
                        json!({"present":f.present(),"enter":f.enter(),"frame":f.frame(&actor),"canExit":f.can_exit(),"firstPerson":f.first_person(&actor),"fov":f.fov(75.0,&actor),"alive":f.player_alive(),"landed":f.landed(&actor),"hitR":f.hit_radius(&actor),"detect":f.detect(&actor),"avatar":f.avatar(&actor)})
                    }
                    Some("hud") => f.hud(&mut actor, &mut world),
                    Some("key") => json!(f.key(
                        cmd["code"].as_str().unwrap(),
                        cmd.get("event").unwrap_or(&json!({})),
                        &mut actor,
                        &mut services
                    )),
                    Some("look") => {
                        f.look_by(num(&cmd["dx"]), num(&cmd["dy"]), &mut actor);
                        Value::Null
                    }
                    Some("afterWar") => {
                        f.after_war(&mut actor, &mut world);
                        Value::Null
                    }
                    Some("camera") => {
                        f.camera(&mut cam, num(&cmd["dt"]), &mut actor, &mut world);
                        Value::Null
                    }
                    Some("render") => {
                        f.render(num(&cmd["dt"]), num(&cmd["time"]), cmd["fp"] == true, &mut actor, &mut world, &cam);
                        Value::Null
                    }
                    Some("overlay") => {
                        f.overlay(&mut actor);
                        Value::Null
                    }
                    Some("hurt") => {
                        f.hurt(
                            num(&cmd["amount"]),
                            cmd["why"].as_str().unwrap(),
                            cmd.get("at").filter(|v| !v.is_null()).map(vec),
                            cmd.get("dir").filter(|v| !v.is_null()).map(vec),
                            &cmd["kind"],
                            &mut actor,
                            &mut services,
                        );
                        Value::Null
                    }
                    Some("kill") => {
                        f.kill(cmd["why"].as_str().unwrap(), &mut actor, &mut services);
                        Value::Null
                    }
                    Some("exit") => {
                        f.exit(&mut actor);
                        Value::Null
                    }
                    Some("spawn") => json!(f.spawn_at(
                        cmd["spots"].as_array().unwrap(),
                        cmd["opts"]["force"] == true,
                        cmd["opts"]["fresh"] == true,
                        &mut actor,
                        &mut world
                    )),
                    _ => {
                        let mut frame_input = cmd["input"].clone();
                        f.update(num(&cmd["dt"]), &mut frame_input, &mut actor, &mut world, &mut services);
                        Value::Null
                    }
                };
            }
            assert_eq!(tape.borrow().cursor, tape.borrow().calls.len());
            out.json(&snapshot_marine(&f, &m, &cam, &last), &expected(&s["next"]), &at);
            steps += 1;
        }
    }
    println!("{steps} independently restored Marine forwarding steps");
    assert!(raw.report() & out.report() & args.report());
}
