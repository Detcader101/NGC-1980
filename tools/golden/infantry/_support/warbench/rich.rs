//! Test-only RichMarine view bridge; all gameplay is in the qualified infantry crate.
use super::host::{Shared, n, sync_ai};
use ngc_infantry::richmarine;
use ngc_war::groundwar::groundsim::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
pub fn body(b: &MarBody) -> Value {
    json!({"x":b.x,"y":b.y,"z":b.z,"yaw":b.yaw,"vx":b.vx,"vz":b.vz,"speed":b.speed,"alive":b.alive,"able":b.able,"why":b.why,"laws":b.laws,"gl":b.gl,"frags":b.frags,"hp":MAR_PARTS.iter().enumerate().map(|(i,k)|((*k).to_owned(),json!(b.hp[i]))).collect::<serde_json::Map<_,_>>(),"stance":b.stance,"stanceFrom":b.stance_from,"stanceTo":b.stance_to,"stanceT":b.stance_t,"gait":b.gait,"wounded":b.wounded,"mags":b.mags})
}
pub fn unit(u: &GsUnit) -> Value {
    let p = u.mar();
    json!({"id":u.id,"role":p.role,"seed":p.seed,"name":p.name,"x":u.x,"y":u.y,"z":u.z,"yaw":u.yaw,"alive":u.alive,"able":p.able,"side":u.side,"body":body(p.body.st())})
}
pub fn read(r: &richmarine::RichMarine) -> RichView {
    let s = &r.rifleman.soldier.state;
    let st = |k: &str| s[k].as_str().unwrap().to_owned();
    RichView {
        pos: [n(&s["pos"], "x"), n(&s["pos"], "y"), n(&s["pos"], "z")],
        vel: [n(&s["vel"], "x"), n(&s["vel"], "z")],
        yaw: n(s, "yaw"),
        aim_yaw: n(s, "aimYaw"),
        w_yaw: n(s, "wYaw"),
        cam_yaw: n(s, "camYaw"),
        speed: n(s, "speed"),
        stance: st("stance"),
        stance_from: st("stanceFrom"),
        stance_to: st("stanceTo"),
        stance_t: n(s, "stanceT"),
        gait_phase: n(s, "gaitPhase"),
        dead: r.medical.state["dead"] == true,
        cause: r.medical.state["cause"].as_str().map(str::to_owned),
        ko: n(&r.medical.state, "ko"),
        med_acc: n(&r.state, "medAcc"),
        inv: r.bridge.root as u64,
    }
}
pub fn write(r: &mut richmarine::RichMarine, v: &RichView) {
    let s = &mut r.rifleman.soldier.state;
    for (k, v) in [
        ("pos", json!({"x":v.pos[0],"y":v.pos[1],"z":v.pos[2]})),
        ("vel", json!({"x":v.vel[0],"y":0,"z":v.vel[1]})),
        ("yaw", json!(v.yaw)),
        ("aimYaw", json!(v.aim_yaw)),
        ("wYaw", json!(v.w_yaw)),
        ("camYaw", json!(v.cam_yaw)),
        ("speed", json!(v.speed)),
        ("stance", json!(v.stance)),
        ("stanceFrom", json!(v.stance_from)),
        ("stanceTo", json!(v.stance_to)),
        ("stanceT", json!(v.stance_t)),
        ("gaitPhase", json!(v.gait_phase)),
    ] {
        s[k] = v;
    }
    r.medical.state["dead"] = v.dead.into();
    r.medical.state["cause"] = json!(v.cause);
    r.medical.state["ko"] = v.ko.into();
    r.state["medAcc"] = v.med_acc.into();
}
fn hit(h: &RichHit) -> Value {
    let mut v = json!({"kind":h.kind,"dmg":h.dmg});
    for (k, v0) in [
        ("part", json!(h.part)),
        ("pen", json!(h.pen)),
        ("bleed", json!(h.bleed)),
        ("dir", json!(h.dir)),
        ("victimYaw", json!(h.victim_yaw)),
        ("source", json!(h.source)),
        ("rangeM", json!(h.range_m)),
    ] {
        if !v0.is_null() {
            v[k] = v0;
        }
    }
    v
}
#[derive(Debug)]
pub struct Adapter {
    pub core: Rc<RefCell<richmarine::RichMarine>>,
    st: RichView,
    shared: Rc<RefCell<Shared>>,
}
impl Adapter {
    pub fn new(u: &GsUnit, inv: u64, shared: Rc<RefCell<Shared>>) -> Self {
        let r = {
            let mut h = shared.borrow_mut();
            let Shared {
                inventory, alloc, ..
            } = &mut *h;
            richmarine::RichMarine::new(&unit(u), inventory, Some(inv as usize), alloc)
        };
        let st = read(&r);
        let core = Rc::new(RefCell::new(r));
        shared.borrow_mut().rich.push((u.id, core.clone()));
        Self { core, st, shared }
    }
    fn input(&mut self) {
        write(&mut self.core.borrow_mut(), &self.st);
    }
    fn output(&mut self) {
        self.st = read(&self.core.borrow());
    }
}
impl RichMarine for Adapter {
    fn st(&self) -> &RichView {
        &self.st
    }
    fn st_mut(&mut self) -> &mut RichView {
        &mut self.st
    }
    fn place(&mut self, x: f64, z: f64, yaw: f64, b: &MarBody, env: &dyn Fn(f64, f64) -> f64) {
        self.input();
        self.core.borrow_mut().place(x, z, yaw, &body(b), env);
        self.output();
    }
    fn step(
        &mut self,
        dt: f64,
        a: &MarAi,
        env: &dyn Fn(f64, f64) -> f64,
        steer: [f64; 2],
        w: &Want,
    ) -> Vec<RichShot> {
        self.input();
        let mut a0 = json!({});
        sync_ai(&mut a0, a);
        let mut want = json!({"fire":w.fire,"aim":w.aim,"supp":w.supp,"gap":w.gap,"burstS":w.burst_s,"pause":w.pause});
        if let Some(c) = w.crawl {
            want["crawl"] = json!({"vx":c.vx,"vz":c.vz,"walk":c.walk});
        }
        let shots = {
            let mut h = self.shared.borrow_mut();
            let Shared {
                inventory, alloc, ..
            } = &mut *h;
            {
                let t = std::time::Instant::now();
                let out = self
                    .core
                    .borrow_mut()
                    .step(dt, &a0, env, steer, &want, inventory, alloc);
                h.cost_ms += t.elapsed().as_secs_f64() * 1000.0;
                h.cost_steps += 1;
                out
            }
        };
        self.output();
        shots
            .as_array()
            .unwrap()
            .iter()
            .map(|s| RichShot {
                x: n(s, "x"),
                y: n(s, "y"),
                z: n(s, "z"),
                dir: std::array::from_fn(|i| s["dir"][i].as_f64().unwrap()),
                v: n(s, "v"),
                weapon: s["weapon"].as_str().map(str::to_owned),
            })
            .collect()
    }
    fn hit(&mut self, h: &RichHit) {
        self.input();
        self.core
            .borrow_mut()
            .hit(&hit(h), &mut self.shared.borrow_mut().inventory);
        self.output();
    }
    fn med_hit(&mut self, h: &RichHit) {
        self.input();
        self.core.borrow_mut().med_hit(&hit(h));
        self.output();
    }
    fn med_step(&mut self, dt: f64) {
        self.input();
        self.core
            .borrow_mut()
            .med_step(dt, &mut self.shared.borrow_mut().inventory);
        self.output();
    }
    fn state(&mut self) -> String {
        self.input();
        let s = self.core.borrow_mut().state().to_owned();
        self.output();
        s
    }
    fn rounds_left(&mut self) -> f64 {
        self.input();
        self.core
            .borrow_mut()
            .rounds_left(&mut self.shared.borrow_mut().inventory)
    }
    fn bleed_rate(&mut self) -> f64 {
        self.input();
        self.core.borrow().medical.bleed_rate()
    }
    fn pain(&mut self) -> f64 {
        self.input();
        self.core.borrow().medical.pain()
    }
}
