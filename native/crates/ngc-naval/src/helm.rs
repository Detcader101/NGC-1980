//! `game/js/helm.js`, the simulation side: the SKY CARRIER's helm. Taking the helm (parked on the deck, the carrier
//! flying) puts the player on the bridge; the flight controls then work the levers slowly: the speed telegraph walks
//! and stays, the wheel eases back to midships, the lift lever springs back to hold (a throttle lever sets it). The
//! status line, and the cameras' poses (the bridge eye in the island's frame on the moving hull; the outside view's
//! lag). The bridge room, its console canvas and the levers' meshes are the renderer's.

use crate::albatross::{DECK, TOWER_X, TOWER_Z};
use ngc_core::jsmath::{self, cos, exp, max, min, sin};
use ngc_core::three::{Euler, Matrix4, Order, Quaternion, Vector3};
use ngc_war::war::{Sky, Unit};

/// `clamp` of helm.js: `Math.max(a, Math.min(b, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    max(a, min(b, v))
}
/// knots per m/s (helm.js's).
pub const KT: f64 = 1.944;
/// `EYE`: in the tower's frame, standing at the wheel; `EYE_IN`: on the INTERIORS bridge, where the helmsman stood.
pub const EYE: [f64; 3] = [-0.2, 10.9, -1.9];
pub const EYE_IN: [f64; 3] = [-0.2, 10.78, -2.9];

/// `view`: the bridge or the outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelmView {
    Bridge,
    Outside,
}

/// What `helm.update` reads of the helicopter input (`ctl`): the stick (`cx` wheel, `cy` telegraph), the collective
/// (`coll`: the lift lever from a throttle), whether the source is the keyboard; `None` = undefined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HelmCtl {
    pub cx: Option<f64>,
    pub cy: Option<f64>,
    pub coll: Option<f64>,
    pub keyboard: bool,
}

/// `createHelm`'s state.
#[derive(Clone, Debug, PartialEq)]
pub struct Helm {
    pub active: bool,
    pub view: HelmView,
    /// The outside camera's lagging position (`cam`; zero until first used) and where it looks.
    pub cam: Vector3,
    pub look: Vector3,
}

impl Default for Helm {
    fn default() -> Self {
        Helm { active: false, view: HelmView::Bridge, cam: Vector3::default(), look: Vector3::default() }
    }
}

#[inline]
fn or0(v: Option<f64>) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => 0.0,
    }
}

impl Helm {
    /// `helm.bridgeView`.
    pub fn bridge_view(&self) -> bool {
        self.active && self.view == HelmView::Bridge
    }
    /// `helm.canTake(heliLanded, onDeck)`: the carrier flies (`sky.up`), afloat, and the player is parked on its deck.
    pub fn can_take(carrier: Option<&Unit>, heli_landed: bool, on_deck: bool) -> bool {
        carrier.is_some_and(|u| u.sky.as_ref().is_some_and(|s| s.up) && u.sinking.is_none() && heli_landed && on_deck)
    }
    /// `helm.take()`: the levers start where the ship's are. Returns the message (`say(..., 4)`).
    pub fn take(&mut self, u: &mut Unit) -> &'static str {
        self.active = true;
        self.view = HelmView::Bridge;
        let s = u.sky.as_mut().expect("the sky carrier");
        s.manual = true;
        u.path.clear();
        u.goal = None;
        s.tel = s.tel_v;
        s.helm_in = s.helm_v;
        s.lift = 0.0;
        "ON THE BRIDGE  -  W/S TELEGRAPH  ·  A/D WHEEL  ·  SPACE/CTRL LIFT  ·  V VIEW  ·  TAB LEAVE"
    }
    /// `helm.leave()`: the watch officer holds station. `None` when not at the helm.
    pub fn leave(&mut self, u: Option<&mut Unit>) -> Option<&'static str> {
        if !self.active {
            return None;
        }
        self.active = false;
        if let Some(u) = u
            && let Some(s) = u.sky.as_mut()
        {
            s.manual = false;
            s.hold = u.p.y;
            u.path.clear();
        }
        Some("HELM HANDED TO THE WATCH OFFICER  -  SHE HOLDS STATION (M TO SEND HER)")
    }
    /// `helm.toggleView()`.
    pub fn toggle_view(&mut self) -> &'static str {
        self.view = if self.view == HelmView::Bridge { HelmView::Outside } else { HelmView::Bridge };
        if self.view == HelmView::Bridge { "BRIDGE" } else { "OUTSIDE VIEW" }
    }
    /// `helm.update(dt, ctl, keys)`: the levers. Returns `leave`'s message when the ship can no longer be flown.
    pub fn update(
        &mut self,
        dt: f64,
        ctl: HelmCtl,
        up: bool,
        down: bool,
        u: Option<&mut Unit>,
    ) -> Option<&'static str> {
        if !self.active {
            return None;
        }
        let Some(u) = u else { return self.leave(None) };
        if !u.sky.as_ref().is_some_and(|s| s.up) || u.sinking.is_some() {
            return self.leave(Some(u));
        }
        let s: &mut Sky = u.sky.as_mut().unwrap();
        // telegraph: held keys walk it along; it stays where you leave it
        s.tel = clamp(s.tel - or0(ctl.cy) * 0.22 * dt, -0.35, 1.0);
        // wheel: held keys turn it, let go and it eases back towards midships
        if or0(ctl.cx).abs() > 0.05 {
            s.helm_in = clamp(s.helm_in + ctl.cx.unwrap() * 0.5 * dt, -1.0, 1.0);
        } else {
            s.helm_in += clamp(-s.helm_in, -0.25 * dt, 0.25 * dt);
        }
        // lift: keys push it up / down and it springs back to hold; a throttle lever sets it directly (centre = hold)
        if ctl.keyboard {
            let up = if up { 1.0 } else { 0.0 };
            let dn = if down { 1.0 } else { 0.0 };
            if up != 0.0 || dn != 0.0 {
                s.lift = clamp(s.lift + (up - dn) * 0.45 * dt, -1.0, 1.0);
            } else {
                s.lift += clamp(-s.lift, -0.4 * dt, 0.4 * dt);
            }
        } else {
            s.lift = clamp((ctl.coll.unwrap_or(0.5) - 0.5) * 2.2, -1.0, 1.0);
        }
        None
    }
    /// The levers' angles on the bridge: the wheel's z, the telegraph's x, the lift lever's x.
    pub fn lever_angles(s: &Sky) -> [f64; 3] {
        [-s.helm_v * 2.6, -s.tel_v * 0.7, -s.lift_v * 0.7]
    }
    /// The console's LOW warning: within 12 m of the ground below and not on the sea.
    pub fn console_low(u: &Unit, ground_y: f64) -> bool {
        u.p.y - max(0.0, ground_y) < 12.0 && u.p.y > 1.0
    }
    /// `helm.status()` (`speed`: the ship's `u.speed`).
    pub fn status(&self, u: Option<&Unit>, speed: f64) -> String {
        let Some(u) = u.filter(|_| self.active) else { return String::new() };
        let s = u.sky.as_ref().unwrap();
        let r = |x: f64| jsmath::round(x);
        format!(
            "HELM  ·  {}m  ·  {}kt  ·  TELEGRAPH {}%  ·  WHEEL {}  ·  LIFT {}  ·  V VIEW  ·  TAB LEAVE",
            ngc_core::jsutil::js_num_str(r(u.p.y)),
            ngc_core::jsutil::js_num_str(r(speed * KT)),
            ngc_core::jsutil::js_num_str(r(s.tel_v * 100.0)),
            ngc_core::jsutil::js_num_str(r(s.helm_v * 100.0)),
            if s.lift_v > 0.02 {
                "UP"
            } else if s.lift_v < -0.02 {
                "DOWN"
            } else {
                "HOLD"
            }
        )
    }
    /// `helm.camera(camA, dt, head)`: the camera's position and orientation. On the bridge: the eye (`EYE`, or
    /// `EYE_IN` with an INTERIORS wheel) in the island's frame on the hull's pose (`mesh`: position and the 'YXZ'
    /// rotation placeShip gives it), looking along the ship pitched down 0.2 and turned by the head; outside: well back
    /// and up, lagging (`groundY` keeps it 4 m over the ground). Outside the camera looks at `look` (the caller does
    /// `lookAt`); the returned quaternion is then `None`.
    pub fn camera(
        &mut self,
        u: &Unit,
        mesh_p: Vector3,
        mesh_r: Euler,
        interior: bool,
        dt: f64,
        head: Option<(f64, f64)>,
        ground_y: &dyn Fn(f64, f64) -> f64,
    ) -> (Vector3, Option<Quaternion>) {
        if self.view == HelmView::Bridge {
            // mesh.matrixWorld (from its position and rotation), the tower's below it; the camera's turn is the
            // mesh's world quaternion as three gets it (decomposed from the matrix)
            let m = Matrix4::compose(mesh_p, Quaternion::from_euler(mesh_r), Vector3::new(1.0, 1.0, 1.0));
            let tower = m.multiply(&Matrix4::compose(
                Vector3::new(TOWER_X, DECK, TOWER_Z),
                Quaternion::default(),
                Vector3::new(1.0, 1.0, 1.0),
            ));
            let e = if interior { EYE_IN } else { EYE };
            let p = Vector3::new(e[0], e[1], e[2]).apply_matrix4(&tower);
            let mq = m.decompose().1;
            let (hp, hy) = head.unwrap_or((0.0, 0.0));
            let q = mq.multiply(Quaternion::from_euler(Euler::new(-0.2 + hp, hy, 0.0, Order::YXZ)));
            self.cam = p;
            return (p, Some(q));
        }
        let fx = -sin(u.yaw);
        let fz = -cos(u.yaw);
        let k = 1.0 - exp(-2.0 * dt);
        let v = Vector3::new(u.p.x - fx * 150.0 + fz * 60.0, u.p.y + 55.0, u.p.z - fz * 150.0 - fx * 60.0);
        if self.cam.length_sq() == 0.0 {
            self.cam = v;
        }
        self.cam = self.cam.lerp(v, k);
        self.cam.y = max(self.cam.y, ground_y(self.cam.x, self.cam.z) + 4.0);
        self.look = Vector3::new(u.p.x, u.p.y + 8.0, u.p.z);
        (self.cam, None)
    }
}
