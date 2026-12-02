//! The helicopter's world inside a session: `ngc_air::hueygame::HueyWorld` answered from the war's ground
//! (`ngc_war::SimZone`) and nothing else. It is the program's `hueyworld.rs` (native/app/ngc-app) without the
//! engine's parts and without the carrier: the same ground (`max(terrainH, 0)`, water where `terrainH <= 0`), the
//! same seventeen pads with their islands' owners and names, the same dice (main.js's `Math.random` and the damage
//! model on one mulberry32 stream), the same answers of "none" for the war that is not there (no islands for the
//! advisor, no battleship, no caves, no crew AI, no airlift, no dropship, no helm). What the game asks of the world
//! (messages, sounds, the switch presses, the wreck) is collected in [`Out`] for the session and the feed.

use ngc_air::SurfVel;
use ngc_air::cmdisp::DropCm;
use ngc_air::heli::HeliCtl;
use ngc_air::huey::HueySim;
use ngc_air::hueygame::{AiCtl, HueyInput, HueyWorld, Island, Pad, Sfx, Spot};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_ground::wheeled::vehiclefm::Rnd;
use ngc_war::SimZone;
use std::cell::RefCell;

/// What the game asked of the world since the session last took it.
#[derive(Default, Debug)]
pub struct Out {
    /// `say(text, seconds)`, in order
    pub said: Vec<(String, f64)>,
    /// `feed(text, kind)`
    pub feed: Vec<(String, String)>,
    /// the cues (not the Huey's own running sound, which is [`Out::huey`])
    pub sounds: Vec<Sfx>,
    /// the Huey's own voice this tick (`sfx.huey`)
    pub huey: Option<ngc_air::hueygame::HueySound>,
    /// the Huey lost here (`fx.explode`)
    pub explode: Option<Vector3>,
    /// the crew timer ran out after a loss (`autoNext`)
    pub auto_next: bool,
    pub score: f64,
    /// (arenaview1) the cockpit switches the game pressed (`cockpit.press(id)`), for a renderer's cockpit animation
    pub presses: Vec<String>,
}

/// The world's own state between ticks.
pub struct WorldState {
    pub rnd: Rnd,
    /// `G.res`, the fleet's fuel stores (main.js starts at 250)
    pub res: f64,
    /// `performance.now()` (ms): the session's clock
    pub now_ms: f64,
    pub pads: Vec<Pad>,
    pub spot: Spot,
    pub out: Out,
}

/// The world for one call into the game: the zone (borrowed for the call), the tick's input, the state.
pub struct ArenaWorld<'a> {
    pub zone: RefCell<&'a mut SimZone>,
    pub input: HueyInput,
    pub st: &'a mut WorldState,
}

impl ArenaWorld<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().exact(x, z)
    }
}

impl HueyWorld for ArenaWorld<'_> {
    fn input(&self) -> HueyInput {
        self.input.clone()
    }
    fn random(&mut self) -> f64 {
        (self.st.rnd.borrow_mut())()
    }
    fn now(&self) -> f64 {
        self.st.now_ms
    }
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        m::max(self.h(x, z), 0.0)
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0
    }
    fn surf_vel(&self, _x: f64, _z: f64) -> Option<SurfVel> {
        None
    }
    fn carrier_at(&self, _x: f64, _z: f64) -> bool {
        false
    }
    fn pads(&self) -> Vec<Pad> {
        self.st.pads.clone()
    }
    fn islands(&self) -> Vec<Island> {
        Vec::new()
    }
    fn battleship(&self) -> Option<(f64, f64)> {
        None
    }
    fn enemy_bship(&self) -> f64 {
        0.0
    }
    fn hole_of(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn enter_cave(&mut self, _x: f64, _z: f64) {}
    fn spawn_spot(&self) -> Spot {
        self.st.spot
    }
    fn param_cold(&self) -> bool {
        false
    }
    fn res(&self) -> f64 {
        self.st.res
    }
    fn set_res(&mut self, v: f64) {
        self.st.res = v;
    }
    fn over(&self) -> bool {
        false
    }
    fn bench(&self) -> bool {
        false
    }
    fn bench_ai(&self) -> bool {
        false
    }
    fn playing(&self) -> bool {
        true
    }
    fn zarch(&self) -> bool {
        true
    }
    fn craft(&self) -> String {
        "heli".into()
    }
    fn cave_alive(&self) -> bool {
        false
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.st.out.said.push((text.to_string(), secs));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.st.out.feed.push((text.to_string(), kind.to_string()));
    }
    fn sfx(&mut self, s: Sfx) -> bool {
        match s {
            Sfx::Huey(h) => self.st.out.huey = Some(h),
            s => self.st.out.sounds.push(s),
        }
        true
    }
    fn has_huey_sound(&self) -> bool {
        true
    }
    fn voice(&mut self, _kind: &str) {}
    fn fire_bullet(&mut self, _p: Vector3, _v: Vector3) {}
    fn fire_rocket(&mut self, _p: Vector3, _v: Vector3) {}
    fn drop_bomb(&mut self, _p: Vector3, _v: Vector3) {}
    fn flash(&mut self, _p: Vector3, _s: f64) {}
    fn has_casing(&self) -> bool {
        false
    }
    fn casing(&mut self, _a: [f64; 6]) {}
    fn explode_huey(&mut self, p: Vector3) {
        self.st.out.explode = Some(p);
    }
    fn drop_cm(&mut self, _d: DropCm) {}
    fn rotor_wash(&mut self, _x: f64, _z: f64, _agl: f64, _rpm: f64, _thrust: f64, _dt: f64) {}
    fn drop_controlling(&self) -> bool {
        false
    }
    fn drop_active(&self) -> bool {
        false
    }
    fn drop_flying(&self) -> bool {
        false
    }
    fn drop_engine_level(&self) -> f64 {
        0.0
    }
    fn drop_update(&mut self, _dt: f64, _ctl: &HeliCtl, _h: &HueySim) {}
    fn helm_active(&self) -> bool {
        false
    }
    fn helm_update(&mut self, _dt: f64, _ctl: &HeliCtl, _up: bool, _down: bool) {}
    fn heli_ai_phase(&self) -> String {
        "off".into()
    }
    fn heli_ai_dest(&self) -> Option<String> {
        None
    }
    fn heli_ai_step(&mut self, _h: &HueySim, _dt: f64) -> Option<AiCtl> {
        None
    }
    fn heli_ai_off(&mut self) {}
    fn airlift_mass(&self) -> f64 {
        0.0
    }
    fn airlift_ext(&self) -> bool {
        false
    }
    fn airlift_force(&self, _h: f64, _hs: &HueySim, _fw: &mut Vector3, _tw: &mut Vector3) {}
    fn airlift_update(&mut self, _dt: f64, _piloted: bool, _ctl: &HeliCtl, _alive: bool) {}
    fn airlift_lost(&mut self) {}
    fn update_rescue(&mut self, _dt: f64, _landed: bool, _in_cave: bool) {}
    fn cancel_rescue(&mut self) {}
    fn call_logistics(&mut self) {
        self.say("NO LOGISTICS IN THE ARENA", 2.0);
    }
    fn auto_next(&mut self) {
        self.st.out.auto_next = true;
    }
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {}
    fn add_score(&mut self, n: f64) {
        self.st.out.score += n;
    }
    fn heli_home(&mut self) {}
    fn hurt_active(&mut self, _amount: f64, _why: &str) {}
    fn show_heli(&mut self) {}
    fn cockpit_press(&mut self, id: &str) {
        self.st.out.presses.push(id.to_string());
    }
    /// the seat is the pilot's: the cockpit is what he sits in
    fn cockpit_visible(&self) -> bool {
        true
    }
    fn cockpit_cam(&self) -> bool {
        true
    }
    fn set_cockpit_cam(&mut self, _v: bool) {}
    fn chase_cam(&self) -> bool {
        false
    }
    fn pointer_locked(&self) -> bool {
        false
    }
    fn exit_pointer_lock(&mut self) {}
    fn head_reset(&mut self) {}
    fn big_map(&self) -> bool {
        false
    }
    fn close_big_map(&mut self) {}
    fn cam_pos(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, 0.0)
    }
    fn active_is_air(&self) -> bool {
        false
    }
}
