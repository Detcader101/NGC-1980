//! The world the man on foot walks and shoots in: `marinesim::MarineSim`'s callbacks (CDX-20261114-025 / -026)
//! answered by the program's own ground.
//!
//! Engine-free (no engine type in this file), so that it can be run outside the program (a scratch test on Linux).
//!
//! - **Floor, surface, walls, stairs, ladders**: ground.js as ngc-ground ports it (`GroundHost`: `floor`, `sample`,
//!   `collide`, `stair_at`, `ladder_at`), over the world drive.rs answers it for the vehicles (the zone's exact ground,
//!   the pads, the cave shafts, the roads, `ngc_world::solid`'s buildings and walls as colliders, floors and stairs,
//!   the zone's trees, every craft's footprint). So the man walks against the same walls the jeep drives into.
//! - **The ALBATROSS** (when the program has her): the program has no war unit for her unless `--war` sails her, so
//!   this file adds her to that world as ground.js reads `war.carrier` / `war.units` / `war.deckY` / `war.shipAt` /
//!   `war.surfVel` ([`Ship`], which foot.rs answers from jetworld.rs's `Deck`: her deck with the lifts and the aircraft
//!   parked on them). Through that, ground.js's carrier code applies unchanged: her deck as a floor, her hull as a
//!   wall, her island's boxes, her stern and island ladders (ground.js `LADDERS`).
//! - **Riding her**: platform.js (`ngc_infantry::footplatform::carry` / `settle`) with her ship frame.
//! - **Rounds** (`MarineWorld::raycast`): marine.js `raycast` for the ground, the sea, her deck (march and bisect on
//!   `max(terrain, 0, deckH)`) and the tree trunks (`GR.treeHit`). Not answered: island structures (the zone has
//!   none as `I.structs`), the war's units, ship hulls but hers, soldier figures (no other soldier is a target in the
//!   program yet).

use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_ground::root::ground::{
    Circ, Collider, GBox, GrDims, GrIsland, GrPad, GrShip, GroundHost, GroundWorld, Ladder, RailBox, SurfVel, surf,
};
use ngc_ground::root::platform::ShipFrame as GrFrame;
use ngc_infantry::footplatform::{self, Attitude, PlatformWorld, ShipFrame};
use ngc_infantry::footsim::WalkerWorld;
use ngc_infantry::marinesim::MarineWorld;
use serde_json::{Value, json};

/// The ALBATROSS's id as the walker's world hands it out (`plat`, `ladder.ship`): any number no other unit has.
pub const ALB_ID: u64 = 9001;
/// ships.js `CARRIER` (as drive.rs gives it to `GroundHost::new`).
pub const CARRIER_DIMS: GrDims = GrDims { l: 120.0, deck: 8.0, tower_x: 10.5, tower_z: 17.0 };

/// The ALBATROSS as the walker's world reads her (war.js `deckY` / `shipAt` / `surfVel` and her place on the sea).
pub trait Ship {
    /// war.js `deckY(x, z)`: her deck there, or -1e9.
    fn deck_y(&self, x: f64, z: f64) -> f64;
    /// war.js `shipAt(x, z) === war.carrier`.
    fn ship_at(&self, x: f64, z: f64) -> bool;
    /// `u.p`, `u.yaw`, `u.att` (heave, pitch, roll) and `u.sinking`.
    fn place(&self) -> ([f64; 3], f64, [f64; 3], Option<f64>);
    /// war.js `surfVel(x, z)`.
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel>;
}

/// The program's world with the ALBATROSS added as ground.js expects to find her.
pub struct WithShip<'a> {
    pub inner: &'a mut dyn GroundWorld,
    pub ship: Option<&'a dyn Ship>,
    units: Vec<GrShip>,
}

impl<'a> WithShip<'a> {
    pub fn new(inner: &'a mut dyn GroundWorld, ship: Option<&'a dyn Ship>) -> WithShip<'a> {
        let units = ship
            .map(|s| {
                let (p, yaw, att, sinking) = s.place();
                GrShip {
                    id: ALB_ID,
                    ty: "carrier",
                    side: 1,
                    frame: GrFrame { p: Vector3::new(p[0], p[1], p[2]), yaw, att: Some(att) },
                    dims: Some(CARRIER_DIMS),
                    sinking,
                    interior: false,
                }
            })
            .into_iter()
            .collect();
        WithShip { inner, ship, units }
    }
    fn alb(&self) -> Option<GrShip> {
        self.units.first().copied()
    }
}

impl GroundWorld for WithShip<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.inner.terrain_h(x, z)
    }
    fn hole_of(&mut self, x: f64, z: f64) -> bool {
        self.inner.hole_of(x, z)
    }
    fn in_zone(&mut self, x: f64, z: f64) -> bool {
        self.inner.in_zone(x, z)
    }
    fn has_zone_ground(&self) -> bool {
        self.inner.has_zone_ground()
    }
    fn zone_ground(&mut self, x: f64, z: f64) -> &'static str {
        self.inner.zone_ground(x, z)
    }
    fn pads(&self) -> &[GrPad] {
        self.inner.pads()
    }
    fn islands(&self) -> &[GrIsland] {
        self.inner.islands()
    }
    fn units(&self) -> &[GrShip] {
        &self.units
    }
    fn carrier(&self) -> Option<GrShip> {
        self.alb()
    }
    fn deck_y(&mut self, x: f64, z: f64) -> f64 {
        self.ship.map_or(-1e9, |s| s.deck_y(x, z))
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        self.ship.filter(|s| s.ship_at(x, z)).map(|_| ALB_ID)
    }
    fn surf_vel(&mut self, x: f64, z: f64) -> Option<SurfVel> {
        self.ship.and_then(|s| s.surf_vel(x, z))
    }
    fn has_crafts(&self) -> bool {
        self.inner.has_crafts()
    }
    fn craft_bounds(&mut self, skip: Option<u64>) -> Vec<GBox> {
        self.inner.craft_bounds(skip)
    }
    fn surface_provider(&mut self, x: f64, z: f64, t: f64) -> Option<&'static str> {
        self.inner.surface_provider(x, z, t)
    }
    fn floor_providers(&mut self, x: f64, z: f64, y: f64, step: f64, f: f64) -> f64 {
        self.inner.floor_providers(x, z, y, step, f)
    }
    fn collider_source_count(&self) -> usize {
        self.inner.collider_source_count()
    }
    fn collider_source(&mut self, k: usize, x: f64, z: f64, r: f64) -> Vec<Collider> {
        self.inner.collider_source(k, x, z, r)
    }
    fn stair_sources(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.inner.stair_sources(x, z, y)
    }
    fn road_at(&mut self, x: f64, z: f64) -> Option<bool> {
        self.inner.road_at(x, z)
    }
    fn interior_ladders(&mut self, id: u64) -> Vec<Ladder> {
        self.inner.interior_ladders(id)
    }
    fn parts_boxes(&mut self, id: u64) -> Option<Vec<RailBox>> {
        self.inner.parts_boxes(id)
    }
}

/// What the world saw in a frame (the report's).
#[derive(Default, Clone, Debug)]
pub struct Tally {
    /// rounds' paths asked, and those that hit something
    pub rays: u64,
    pub ray_hits: u64,
}

/// The walker's world: ground.js over the program's ground and her deck.
pub struct FootGround<'a> {
    pub gr: &'a GroundHost,
    pub g: WithShip<'a>,
    pub tally: &'a mut Tally,
}

/// A ship handle as the walker keeps it (`plat`, `ladder.ship`).
fn handle(id: u64) -> Value {
    json!(id)
}

impl FootGround<'_> {
    /// marine.js `surfH(x, z)`: the ground, the sea or her deck, whichever is highest.
    fn surf_h(&mut self, x: f64, z: f64) -> f64 {
        let t = self.g.terrain_h(x, z);
        let deck = self.gr.deck_h(&mut self.g, x, z, None);
        m::max(m::max(t, 0.0), deck)
    }
    /// marine.js `matAt(x, y, z)`: what a round hits there.
    fn mat_at(&mut self, x: f64, y: f64, z: f64) -> (&'static str, f64, &'static str, [f64; 3]) {
        let deck = self.gr.deck_h(&mut self.g, x, z, None);
        let t = self.g.terrain_h(x, z);
        if deck > -1e8 && y <= deck + 0.3 && deck >= t {
            return ("steel", 25.0, "metal", [0.0, 1.0, 0.0]);
        }
        if t < 0.0 && y < 0.3 {
            return ("water", 1e9, "water", [0.0, 1.0, 0.0]);
        }
        let s = self.gr.sample(&mut self.g, x, z);
        let mat = if s.surface == "road" || s.surface == "rock" { "concrete" } else { "soil" };
        (mat, 1e9, "ground", [s.nx, s.ny, s.nz])
    }
}

impl WalkerWorld for FootGround<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64, tall: Option<f64>) -> f64 {
        self.gr.floor(&mut self.g, x, z, y, step, tall.unwrap_or(1.8))
    }
    fn sample(&mut self, x: f64, z: f64, out: &mut Value) {
        let s = self.gr.sample(&mut self.g, x, z);
        *out = json!({
            "h": s.h, "nx": s.nx, "ny": s.ny, "nz": s.nz, "surface": s.surface, "water": s.water,
            "plat": s.plat.map_or(Value::Null, handle), "mu": s.mu, "crr": s.crr, "sink": s.sink,
        });
    }
    fn collide(&mut self, o: &mut Value) -> f64 {
        let f = |k: &str| o[k].as_f64().unwrap_or(0.0);
        let mut c = Circ::new(f("x"), f("z"), f("r"), f("y0"), f("y1"));
        c.nx = f("nx");
        c.nz = f("nz");
        let n = self.gr.collide(&mut self.g, &mut c, None);
        o["x"] = json!(c.x);
        o["z"] = json!(c.z);
        o["nx"] = json!(c.nx);
        o["nz"] = json!(c.nz);
        n as f64
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        let l = self.gr.ladder_at(&mut self.g, x, z, y, r)?;
        Some(json!({
            "x": l.x, "z": l.z, "y0": l.y0, "yaw": l.yaw, "fx": l.fx, "fz": l.fz, "y1": l.y1, "w": l.w,
            "name": l.name, "ship": handle(l.ship), "tx": l.tx, "tz": l.tz,
        }))
    }
    fn carry(&mut self, state: &mut Value) {
        footplatform::carry(state, self);
    }
    fn settle(&mut self, state: &mut Value, on_ground: bool) {
        footplatform::settle(state, on_ground, self);
    }
    fn surface_speed(&self, s: &str) -> Option<f64> {
        surf(s).map(|x| x.speed)
    }
    fn stair_at(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.gr.stair_at(&mut self.g, x, z, y)
    }
}

impl PlatformWorld for FootGround<'_> {
    fn deck_y(&mut self, x: f64, z: f64, max_y: f64) -> f64 {
        self.gr.deck_h(&mut self.g, x, z, Some(max_y))
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<Value> {
        self.g.ship_at(x, z).map(handle)
    }
    fn frame(&self, _ship: &Value) -> ShipFrame {
        match self.g.ship.map(|s| s.place()) {
            Some((p, yaw, a, _)) => ShipFrame {
                position: Vector3::new(p[0], p[1], p[2]),
                yaw,
                attitude: Some(Attitude { heave: a[0], pitch: a[1], roll: a[2] }),
            },
            None => ShipFrame::default(),
        }
    }
    fn alive(&mut self, ship: &Value) -> bool {
        // (a ship 4 s into her sinking is no deck: war.js deckY)
        ship.as_u64() == Some(ALB_ID) && self.g.ship.is_some_and(|s| s.place().3.is_none_or(|k| k.is_nan() || k <= 4.0))
    }
}

impl MarineWorld for FootGround<'_> {
    /// marine.js `raycast(x0, y0, z0, x1, y1, z1, P)`: the ground, the sea and her deck (march + bisect), the trunks.
    fn raycast(&mut self, a: [f64; 3], z: [f64; 3], _p: &Value) -> Option<Value> {
        let [x0, y0, z0] = a;
        let (dx, dy, dz) = (z[0] - x0, z[1] - y0, z[2] - z0);
        let len = m::hypot3(dx, dy, dz);
        if len < 1e-6 {
            return None;
        }
        self.tally.rays += 1;
        let mut best: Option<Value> = None;
        let mut best_t = f64::INFINITY;
        let n = m::max(1.0, (len / 1.5).ceil()) as usize;
        let mut prev = 0.0;
        for k in 1..=n {
            let t = k as f64 / n as f64;
            if y0 + dy * t < self.surf_h(x0 + dx * t, z0 + dz * t) {
                let (mut lo, mut hi) = (prev, t);
                for _ in 0..8 {
                    let mid = (lo + hi) / 2.0;
                    if y0 + dy * mid < self.surf_h(x0 + dx * mid, z0 + dz * mid) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let (hx, hy, hz) = (x0 + dx * hi, y0 + dy * hi, z0 + dz * hi);
                let (material, thickness, kind, nn) = self.mat_at(hx, hy, hz);
                if (0.0..=1.0).contains(&hi) {
                    best_t = hi;
                    best = Some(json!({
                        "t": hi, "x": hx, "y": hy, "z": hz, "nx": nn[0], "ny": nn[1], "nz": nn[2],
                        "material": material, "thickness": thickness, "target": null, "fxKind": kind,
                    }));
                }
                break;
            }
            prev = t;
        }
        if let Some((t, _)) = self.gr.tree_hit(x0, y0, z0, z[0], z[1], z[2])
            && (0.0..=1.0).contains(&t)
            && t < best_t
        {
            best = Some(json!({
                "t": t, "x": x0 + dx * t, "y": y0 + dy * t, "z": z0 + dz * t, "nx": -dx / len, "ny": 0, "nz": -dz / len,
                "material": "wood", "thickness": 350, "target": null, "fxKind": "ground",
            }));
        }
        // ---- war3 (warfoot.rs): the war's men, machines, aircraft, guns and structures on the frame's snapshot
        if let Some((t, hit)) = crate::warfoot::ray(a, z)
            && t < best.as_ref().and_then(|b| b["t"].as_f64()).unwrap_or(best_t)
        {
            best = Some(hit);
        }
        // ---- end war3
        if best.is_some() {
            self.tally.ray_hits += 1;
        }
        best
    }
}

impl ngc_infantry::foot::FootWorld for FootGround<'_> {
    /// `GR.clearView(eye, p)`: the camera pulled in in front of what is in the way (ground.js over the program's world).
    fn clear_view(&mut self, eye: Vector3, position: &mut Vector3) {
        let mut p = [position.x, position.y, position.z];
        self.gr.clear_view(&mut self.g, eye.x, eye.y, eye.z, &mut p, None);
        *position = Vector3::new(p[0], p[1], p[2]);
    }
    /// The craft's doors: the program gets in with the F-keys (drive.rs), not by a door: none.
    fn nearest_door(&mut self, _x: f64, _y: f64, _z: f64, _r: f64) -> Option<Value> {
        None
    }
    /// The HUD's ship metadata (`platform_info`): her type and side.
    fn platform_info(&self, handle: &Value) -> Value {
        if handle.as_u64() == Some(ALB_ID) { json!({"type":"carrier","side":1}) } else { handle.clone() }
    }
}
