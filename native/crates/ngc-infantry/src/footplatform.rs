//! platform.js: full ship-frame carry/settle for the on-foot host, with stable opaque ship handles.
use ngc_core::{jsmath as m, three::Vector3};
use serde_json::{Value, json};
#[derive(Clone, Copy, Debug, Default)]
pub struct Attitude {
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ShipFrame {
    pub position: Vector3,
    pub yaw: f64,
    pub attitude: Option<Attitude>,
}
impl ShipFrame {
    pub fn to_local(&self, x: f64, z: f64) -> [f64; 2] {
        let dx = x - self.position.x;
        let dz = z - self.position.z;
        let c = m::cos(self.yaw);
        let s = m::sin(self.yaw);
        [dx * c - dz * s, dx * s + dz * c]
    }
    pub fn to_world(&self, lx: f64, lz: f64) -> [f64; 2] {
        let c = m::cos(self.yaw);
        let s = m::sin(self.yaw);
        [self.position.x + lx * c + lz * s, self.position.z - lx * s + lz * c]
    }
    pub fn from_ship(&self, lx: f64, ly: f64, lz: f64) -> Vector3 {
        let a = self.attitude.unwrap_or_default();
        let cr = m::cos(a.roll);
        let sr = m::sin(a.roll);
        let cp = m::cos(a.pitch);
        let sp = m::sin(a.pitch);
        let cy = m::cos(self.yaw);
        let sy = m::sin(self.yaw);
        let x1 = lx * cr - ly * sr;
        let y1 = lx * sr + ly * cr;
        let y2 = y1 * cp - lz * sp;
        let z2 = y1 * sp + lz * cp;
        Vector3::new(
            self.position.x + x1 * cy + z2 * sy,
            self.position.y + a.heave + y2,
            self.position.z - x1 * sy + z2 * cy,
        )
    }
    pub fn to_ship(&self, x: f64, y: f64, z: f64) -> Vector3 {
        let a = self.attitude.unwrap_or_default();
        let cr = m::cos(a.roll);
        let sr = m::sin(a.roll);
        let cp = m::cos(a.pitch);
        let sp = m::sin(a.pitch);
        let cy = m::cos(self.yaw);
        let sy = m::sin(self.yaw);
        let dx = x - self.position.x;
        let dy = y - self.position.y - a.heave;
        let dz = z - self.position.z;
        let x2 = dx * cy - dz * sy;
        let z2 = dx * sy + dz * cy;
        let y1 = dy * cp + z2 * sp;
        let z1 = -dy * sp + z2 * cp;
        Vector3::new(x2 * cr + y1 * sr, -x2 * sr + y1 * cr, z1)
    }
}
pub trait PlatformWorld {
    fn deck_y(&mut self, x: f64, z: f64, max_y: f64) -> f64;
    fn ship_at(&mut self, x: f64, z: f64) -> Option<Value>;
    fn frame(&self, ship: &Value) -> ShipFrame;
    fn alive(&mut self, _ship: &Value) -> bool {
        true
    }
    fn has_sub_y(&self) -> bool {
        false
    }
    fn sub_y(&mut self, _ship: &Value, _lx: f64, _lz: f64) -> Option<f64> {
        None
    }
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// Add only the platform's motion since the previous settle, preserving the walker's own motion/look.
pub fn carry(o: &mut Value, world: &mut dyn PlatformWorld) {
    let u = o["plat"].clone();
    let l = o["loc"].clone();
    o["carried"] = Value::Null;
    if !truth(&u) || !truth(&l) || !world.alive(&u) {
        o["plat"] = Value::Null;
        o["loc"] = Value::Null;
        return;
    }
    let mut lift = 0.0;
    if !l["ly"].is_null() && world.has_sub_y() {
        if let Some(y) = world.sub_y(&u, n(&l, "x"), n(&l, "z")) {
            lift = y - n(&l, "ly");
        }
    }
    let frame = world.frame(&u);
    let w = frame.from_ship(n(&l, "x"), n(&l, "y") + lift, n(&l, "z"));
    let dx = w.x - n(&l, "wx");
    let dz = w.z - n(&l, "wz");
    let dy = w.y - n(&l, "wy");
    let dyaw = frame.yaw - n(&l, "syaw");
    o["x"] = json!(n(o, "x") + dx);
    o["z"] = json!(n(o, "z") + dz);
    o["y"] = json!(n(o, "y") + dy);
    o["yaw"] = json!(n(o, "yaw") + dyaw);
    o["carried"] = json!({"dx":dx,"dy":dy,"dz":dz,"dyaw":dyaw});
}
/// Attach to the surface actually stood on; a jump/ladder/parked footprint retains the same ship as source.
pub fn settle(o: &mut Value, on_ground: bool, world: &mut dyn PlatformWorld) {
    let x = n(o, "x");
    let y = n(o, "y");
    let z = n(o, "z");
    let deck = world.deck_y(x, z, y + 0.45);
    let mut ship = if deck > -1e8 && on_ground && (y - deck).abs() < 0.6 { world.ship_at(x, z) } else { None };
    let old = o["plat"].clone();
    if ship.is_none()
        && !on_ground
        && truth(&old)
        && world.alive(&old)
        && deck > -1e8
        && y > deck - 0.5
        && y < deck + 8.0
    {
        ship = Some(old.clone());
    }
    let ladder = o["ladder"]["ship"].clone();
    if ship.is_none() && truth(&o["ladder"]) && truth(&ladder) && world.alive(&ladder) {
        ship = Some(ladder);
    }
    if ship.is_none()
        && on_ground
        && truth(&old)
        && world.alive(&old)
        && deck > y + 0.6
        && world.ship_at(x, z).as_ref() == Some(&old)
    {
        ship = Some(old);
    }
    let Some(ship) = ship else {
        o["plat"] = Value::Null;
        o["loc"] = Value::Null;
        return;
    };
    let frame = world.frame(&ship);
    let w = frame.to_ship(x, y, z);
    o["plat"] = ship.clone();
    if !truth(&o["loc"]) {
        o["loc"] = json!({});
    }
    for (k, v) in [("x", w.x), ("y", w.y), ("z", w.z), ("wx", x), ("wy", y), ("wz", z), ("syaw", frame.yaw)] {
        o["loc"][k] = json!(v);
    }
    o["loc"]["ly"] =
        if world.has_sub_y() { world.sub_y(&ship, w.x, w.z).map_or(Value::Null, |v| json!(v)) } else { Value::Null };
}
