//! game/js/craft.js `createCraftHost`: the registry of everything the player can control (the UH-1H, the jets, the
//! base aircraft, vehicles, the soldier on foot), the active craft and its seat, enter / exit hand-over, seats and doors,
//! the per-frame order (the active craft's update, the others' idle, the avatar), what war.js sees of the player (`PL`).
//!
//! A craft is a [`Craft`] over the program's world `W` (whatever the craft needs from main.js's `ctx`). The host owns
//! the crafts (`Box<dyn Craft<W>>`) and hands each call the [`HostInfo`] the JS crafts read off the host
//! (`crafts.active === D`, `crafts.seat`). Where a JS craft calls the host itself (`crafts.control` inside a launch or a
//! deploy) the port splits the JS function at that call and the host runs the halves in the JS order (see
//! craftjet.rs, base/ops.rs).
//!
//! JS exceptions are part of the contract here (base/ops.rs's deploy rolls back on them, basedeploybench injects them):
//! the calls that can throw return [`Js`], `Err(message)` for a throw. The ported crafts never throw.
//!
//! Not here (the program's): `render(dt, time, firstPerson)`, `camera(cam, dt, view)`, `fov`, `look(dx, dy)`, `hud()`,
//! `silence()`, `menuNote()`: the host's `render` / `silence` only loop over the crafts (see [`CraftHost::render_order`]).

use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

/// A JS call that may throw: `Err(message)`.
pub type Js<T> = Result<T, String>;

/// `kind`: 'air' | 'ground' | 'foot' (a plain string in the JS).
pub type Kind = &'static str;

/// A seat; door / doors / exit / eye are [x, y, z] in the craft's local frame (x right, y up, -z forward), metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seat {
    pub id: &'static str,
    pub label: &'static str,
    pub role: &'static str,
    pub door: Option<[f64; 3]>,
    pub doors: Option<Vec<[f64; 3]>>,
    pub exit: Option<[f64; 3]>,
    pub eye: Option<[f64; 3]>,
    pub reach: Option<f64>,
    pub locked: bool,
}

/// `def.seats ||= [{ id: 'pilot', label: 'PILOT', role: 'driver' }]`
pub fn default_seats() -> Vec<Seat> {
    vec![Seat { id: "pilot", label: "PILOT", role: "driver", ..Seat::default() }]
}

/// `frame(out)`: where the craft is (yaw: forward = (-sin, -cos)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
}

/// `bounds()`: a footprint for collisions (when parked or driven on the ground).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub hl: f64,
    pub hw: f64,
    pub y0: f64,
    pub y1: f64,
}

/// A sight source `{ x, z, r }` (`pl.sources`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Source {
    pub x: f64,
    pub z: f64,
    pub r: f64,
}

/// `enter(seat, from)`'s `from`: 'swap' (the host's default), 'foot', 'spawn', 'command'; `None` = called with no
/// `from` (craftsr71.js: "called by the bases' code: take it").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Swap,
    Foot,
    Spawn,
    Command,
}
impl From {
    pub fn as_str(self) -> &'static str {
        match self {
            From::Swap => "swap",
            From::Foot => "foot",
            From::Spawn => "spawn",
            From::Command => "command",
        }
    }
    pub fn parse(s: &str) -> From {
        match s {
            "foot" => From::Foot,
            "spawn" => From::Spawn,
            "command" => From::Command,
            _ => From::Swap,
        }
    }
}

/// The player avatar `Z` main.js owns (the map, tags, cameras, war.js's `PL.pos` / `PL.vel`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avatar {
    pub pos: Vector3,
    pub vel: Vector3,
    /// `Z.facing` (a THREE.Vector2: x, z)
    pub facing: (f64, f64),
    pub landed: bool,
}

/// What a craft reads off the host during a call: `crafts.active === D` and `crafts.seat`.
#[derive(Clone, Copy, Debug)]
pub struct HostInfo<'a> {
    pub active: Option<&'a str>,
    pub seat: usize,
}
impl HostInfo<'_> {
    /// `crafts.active === D` for the craft `id`.
    pub fn is(&self, id: &str) -> bool {
        self.active == Some(id)
    }
}

/// `pl`: what war.js sees of the craft. `None` = the field is not set (the host answers `DEFAULT_PL`'s value).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pl {
    pub alive: Option<bool>,
    pub landed: Option<bool>,
    pub in_cave: Option<bool>,
    pub hit_r: Option<f64>,
    pub sight: Option<f64>,
    /// `Some(None)`: the craft answers `null`.
    pub sources: Option<Option<Vec<Source>>>,
    pub detect: Option<f64>,
    pub cap_time: Option<f64>,
}

/// A craft (craft.js's contract). Every method is optional in the JS; the defaults are what `register` fills in.
pub trait Craft<W: ?Sized> {
    fn id(&self) -> &str;
    fn label(&self) -> &str {
        ""
    }
    /// `def.kind ||= 'air'`
    fn kind(&self) -> Kind {
        "air"
    }
    /// `def.seats ||= [...]`
    fn seats(&self) -> Vec<Seat> {
        default_seats()
    }
    /// default `() => false`
    fn present(&self, _w: &W) -> bool {
        false
    }
    /// `frame(out)`; `None` = no frame (no `frame` method, or it answers null).
    fn frame(&self, _w: &W) -> Option<Frame> {
        None
    }
    /// `enter(seat, from)`: false = refused. Default `() => true`.
    fn enter(&mut self, _w: &mut W, _h: HostInfo, _seat: usize, _from: From) -> Js<bool> {
        Ok(true)
    }
    /// default `() => 'YOU CANNOT GET OUT HERE'`
    fn can_exit(&self, _w: &W) -> String {
        "YOU CANNOT GET OUT HERE".into()
    }
    /// `exit(next)`: the player has left for `next` (its id).
    fn exit(&mut self, _w: &mut W, _h: HostInfo, _next: Option<&str>) -> Js<()> {
        Ok(())
    }
    /// `setSeat(i)`: `None` when the craft has no setSeat; `Some(false)` = refused.
    fn set_seat(&mut self, _w: &mut W, _i: usize) -> Option<bool> {
        None
    }
    /// Whether the craft has `setSeat` (the host checks `!def.setSeat` before cycling).
    fn has_set_seat(&self) -> bool {
        false
    }
    /// `update(dt, input)` while the player is in it (the input comes from `w`); `z`: the avatar it may write.
    fn update(&mut self, _w: &mut W, _h: HostInfo, _dt: f64, _z: &mut Avatar) {}
    /// `idle(dt)` every frame while nobody is in it and it is present.
    fn idle(&mut self, _w: &mut W, _h: HostInfo, _dt: f64) {}
    /// Whether the craft has `afterWar` (the host calls it only then).
    fn has_after_war(&self) -> bool {
        false
    }
    fn after_war(&mut self, _w: &mut W, _h: HostInfo) {}
    /// `key(code, e)`: true = used.
    fn key(&mut self, _w: &mut W, _h: HostInfo, _code: &str, _shift: bool) -> bool {
        false
    }
    /// default `() => false`
    fn first_person(&self, _w: &W) -> bool {
        false
    }
    /// `avatar(Z)`: copy pos / vel / facing into the player avatar.
    fn avatar(&self, _w: &W, _z: &mut Avatar) {}
    /// `hurt(amount, why, at, dir)`
    fn hurt(&mut self, _w: &mut W, _h: HostInfo, _amount: f64, _why: &str, _at: Option<Vector3>) {}
    /// `bounds()`: `None` when the craft has no bounds or answers null; several boxes for a convoy.
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        None
    }
    /// The base hooks, for a base aircraft (basecraft.js `def.baseSlot`, `spawnAt`, `parkAt`, ...).
    fn base(&mut self) -> Option<&mut dyn crate::base::ops::BaseCraft<W>> {
        None
    }
    fn base_ref(&self) -> Option<&dyn crate::base::ops::BaseCraft<W>> {
        None
    }
    /// `pl` (asked every time the host reads `PL`).
    fn pl(&self, _w: &W) -> Pl {
        Pl::default()
    }
}

/// `DEFAULT_PL`
pub const DEFAULT_PL: Pl = Pl {
    alive: Some(true),
    landed: Some(false),
    in_cave: Some(false),
    hit_r: Some(2.6),
    sight: Some(0.0),
    sources: Some(None),
    detect: Some(1.0),
    cap_time: Some(0.0),
};

/// `nearestDoor`'s answer: `{ def, seat, d }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub id: String,
    pub seat: usize,
    pub d: f64,
}

/// `createCraftHost({ G, Z, say })`. `say` is the host's own hook (`cycleSeat`'s lines); the switch hook is
/// [`CraftHost::on_switch`].
pub struct CraftHost<W: ?Sized> {
    pub defs: Vec<Box<dyn Craft<W>>>,
    /// index into `defs`
    pub active: Option<usize>,
    pub seat: usize,
    /// `host.mouse`: captured mouse movement since the last frame
    pub mouse: (f64, f64),
    /// `G.craft`
    pub g_craft: String,
    /// The player avatar `Z`.
    pub z: Avatar,
    /// `host.onSwitch(from, to)`: main.js hook (cameras, pointer lock, HUD); may throw.
    #[allow(clippy::type_complexity)]
    pub on_switch: Option<Box<dyn FnMut(&mut W, Option<&str>, &str) -> Js<()>>>,
}

impl<W: ?Sized> Default for CraftHost<W> {
    fn default() -> Self {
        CraftHost {
            defs: vec![],
            active: None,
            seat: 0,
            mouse: (0.0, 0.0),
            g_craft: String::new(),
            z: Avatar::default(),
            on_switch: None,
        }
    }
}

impl<W: ?Sized> CraftHost<W> {
    pub fn new() -> Self {
        Self::default()
    }
    fn idx(&self, id: &str) -> Option<usize> {
        self.defs.iter().position(|d| d.id() == id)
    }
    /// What a craft reads off the host.
    pub fn info(&self) -> HostInfo<'_> {
        HostInfo { active: self.active.map(|i| self.defs[i].id()), seat: self.seat }
    }
    /// `host.active` (its id).
    pub fn active_id(&self) -> Option<&str> {
        self.active.map(|i| self.defs[i].id())
    }
    /// `register(def)`: throws on a missing or duplicate id.
    pub fn register(&mut self, def: Box<dyn Craft<W>>) -> Js<usize> {
        if def.id().is_empty() || self.idx(def.id()).is_some() {
            return Err(format!("craft: bad or duplicate id {}", def.id()));
        }
        self.defs.push(def);
        Ok(self.defs.len() - 1)
    }
    /// `unregister(def)`: false for the active craft.
    pub fn unregister(&mut self, id: &str) -> Option<Box<dyn Craft<W>>> {
        let i = self.idx(id)?;
        if self.active == Some(i) {
            return None;
        }
        if let Some(a) = self.active
            && a > i
        {
            self.active = Some(a - 1);
        }
        Some(self.defs.remove(i))
    }
    /// `get(id)`
    pub fn get(&self, id: &str) -> Option<&dyn Craft<W>> {
        self.idx(id).map(|i| &*self.defs[i])
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Box<dyn Craft<W>>> {
        let i = self.idx(id)?;
        Some(&mut self.defs[i])
    }
    /// Run `f` on craft `id` with the host's info (a craft method the JS calls directly, `def.key(...)`).
    pub fn with<R>(&mut self, id: &str, f: impl FnOnce(&mut dyn Craft<W>, HostInfo) -> R) -> Option<R> {
        let i = self.idx(id)?;
        let active = self.active.map(|a| self.defs[a].id().to_string());
        let h = HostInfo { active: active.as_deref(), seat: self.seat };
        Some(f(&mut *self.defs[i], h))
    }

    /// `control(id, seat, from)`: hand control to craft `id`; the previous one is left parked. `Ok(false)` if it
    /// refused (or there is no such craft); `Err` when enter, the previous craft's exit or onSwitch threw (after the
    /// steps before the throw happened, as in the JS).
    pub fn control(&mut self, w: &mut W, id: &str, seat: usize, from: From) -> Js<bool> {
        let Some(i) = self.idx(id) else { return Ok(false) };
        let prev = self.active;
        let prev_id = prev.map(|p| self.defs[p].id().to_string());
        let h = HostInfo { active: prev_id.as_deref(), seat: self.seat };
        if !self.defs[i].enter(w, h, seat, from)? {
            return Ok(false);
        }
        if let Some(p) = prev
            && p != i
        {
            let next = self.defs[i].id().to_string();
            self.defs[p].exit(w, h, Some(&next))?;
        }
        self.active = Some(i);
        self.seat = seat;
        self.g_craft = id.to_string();
        if let Some(f) = self.on_switch.as_mut() {
            f(w, prev_id.as_deref(), id)?;
        }
        Ok(true)
    }
    /// `setActive(id, seat)`: no enter / exit (new game, respawn). An unknown id leaves no active craft (the JS's
    /// `byId.get(id)` is undefined) but still sets `G.craft`.
    pub fn set_active(&mut self, id: &str, seat: usize) {
        self.active = self.idx(id);
        self.seat = seat;
        self.g_craft = id.to_string();
    }

    // ------------------------------------------------------------------ seats and doors
    /// `toWorld(def, p)`: the world position of a point in the craft's local frame; `None` without a frame.
    pub fn to_world(&self, w: &W, id: &str, p: [f64; 3]) -> Option<Frame> {
        let f = self.get(id)?.frame(w)?;
        Some(to_world(f, p))
    }
    /// `nearestDoor(x, y, z, reach = 2.6, skip)`: the nearest door of any present craft (not on foot, not `skip`).
    pub fn nearest_door(&self, w: &W, x: f64, y: f64, z: f64, reach: f64, skip: Option<&str>) -> Option<Door> {
        let mut best: Option<Door> = None;
        for def in &self.defs {
            if Some(def.id()) == skip || def.kind() == "foot" || !def.present(w) {
                continue;
            }
            for (i, s) in def.seats().iter().enumerate() {
                if s.locked {
                    continue;
                }
                let doors: Vec<[f64; 3]> = match (&s.doors, s.door) {
                    (Some(d), _) => d.clone(),
                    (None, Some(d)) => vec![d],
                    _ => vec![],
                };
                for p in doors {
                    // (`if (!w) return;` leaves this seat's callback)
                    let Some(f) = def.frame(w) else { break };
                    let wp = to_world(f, p);
                    // not through a deck: a door stands within about a metre of the waist of a man on its own level
                    if (wp.y - y).abs() > 1.6 {
                        continue;
                    }
                    let d = m::hypot3(wp.x - x, (wp.y - y) * 0.6, wp.z - z);
                    let r = match s.reach {
                        Some(r) if crate::truthy(r) => r,
                        _ => reach,
                    };
                    if d < r && best.as_ref().is_none_or(|b| d < b.d) {
                        best = Some(Door { id: def.id().to_string(), seat: i, d });
                    }
                }
            }
        }
        best
    }
    /// `seatName(def, i)`
    pub fn seat_name(&self, id: &str, i: usize) -> String {
        self.get(id)
            .and_then(|d| d.seats().get(i).map(|s| s.label))
            .filter(|l| !l.is_empty())
            .unwrap_or("SEAT")
            .to_string()
    }
    /// `cycleSeat(dir)`: change seat inside the current craft (the [ and ] keys). `say`: the host's say hook.
    pub fn cycle_seat(&mut self, w: &mut W, dir: i32, say: &mut dyn FnMut(&str, f64)) -> bool {
        let Some(a) = self.active else {
            say("NO OTHER SEAT", 1.0);
            return false;
        };
        let seats = self.defs[a].seats();
        // (`!def.setSeat`: a craft without one answers None to any seat)
        let has = seats.len() >= 2 && self.defs[a].has_set_seat();
        if !has {
            say("NO OTHER SEAT", 1.0);
            return false;
        }
        let n = seats.len() as i32;
        let mut i = self.seat as i32;
        for _ in 0..n {
            i = (i + dir + n) % n;
            if !seats[i as usize].locked && self.defs[a].set_seat(w, i as usize) != Some(false) {
                self.seat = i as usize;
                let label = self.defs[a].label().to_string();
                say(&format!("{label}  -  {}", self.seat_name(self.defs[a].id(), i as usize)), 1.2);
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------------ per-frame
    /// `update(dt, input)`: the active craft's update, every other present craft's idle, then the avatar; the mouse
    /// movement is consumed.
    pub fn update(&mut self, w: &mut W, dt: f64) {
        let a = self.active;
        let aid = a.map(|i| self.defs[i].id().to_string());
        let h = HostInfo { active: aid.as_deref(), seat: self.seat };
        if let Some(i) = a {
            self.defs[i].update(w, h, dt, &mut self.z);
        }
        for k in 0..self.defs.len() {
            if Some(k) != a && self.defs[k].present(w) {
                self.defs[k].idle(w, h, dt);
            }
        }
        if let Some(i) = a {
            self.defs[i].avatar(w, &mut self.z);
        }
        self.mouse = (0.0, 0.0);
    }
    /// `afterWar()`: after war.update moved the ships, everything on a deck catches up; then the avatar.
    pub fn after_war(&mut self, w: &mut W) {
        let aid = self.active_id().map(str::to_string);
        let h = HostInfo { active: aid.as_deref(), seat: self.seat };
        for k in 0..self.defs.len() {
            if self.defs[k].has_after_war() && self.defs[k].present(w) {
                self.defs[k].after_war(w, h);
            }
        }
        if let Some(i) = self.active {
            self.defs[i].avatar(w, &mut self.z);
        }
    }
    /// `render(dt, time)`: the program calls each craft's render in this order with `firstPerson` =
    /// `def === host.active && def.firstPerson()` (the crafts' render is the renderer's).
    pub fn render_order(&self, w: &W) -> Vec<(String, bool)> {
        self.defs
            .iter()
            .enumerate()
            .map(|(k, d)| (d.id().to_string(), Some(k) == self.active && d.first_person(w)))
            .collect()
    }
    /// `bounds(skip)`: footprints of everything parked or driven (except `skip`).
    pub fn bounds(&self, w: &W, skip: Option<&str>) -> Vec<(String, Bounds)> {
        let mut out = vec![];
        for d in &self.defs {
            if Some(d.id()) == skip || !d.present(w) {
                continue;
            }
            if let Some(b) = d.bounds(w) {
                out.extend(b.into_iter().map(|b| (d.id().to_string(), b)));
            }
        }
        out
    }

    // ------------------------------------------------------------------ PL: the player as war.js sees it
    fn val(&self, w: &W) -> Pl {
        self.active.map(|i| self.defs[i].pl(w)).unwrap_or_default()
    }
    pub fn pl_alive(&self, w: &W) -> bool {
        self.val(w).alive.or(DEFAULT_PL.alive).unwrap()
    }
    pub fn pl_landed(&self, w: &W) -> bool {
        self.val(w).landed.or(DEFAULT_PL.landed).unwrap()
    }
    pub fn pl_in_cave(&self, w: &W) -> bool {
        self.val(w).in_cave.or(DEFAULT_PL.in_cave).unwrap()
    }
    pub fn pl_hit_r(&self, w: &W) -> f64 {
        self.val(w).hit_r.or(DEFAULT_PL.hit_r).unwrap()
    }
    pub fn pl_sight(&self, w: &W) -> f64 {
        self.val(w).sight.or(DEFAULT_PL.sight).unwrap()
    }
    pub fn pl_sources(&self, w: &W) -> Option<Vec<Source>> {
        self.val(w).sources.unwrap_or(None)
    }
    pub fn pl_detect(&self, w: &W) -> f64 {
        self.val(w).detect.or(DEFAULT_PL.detect).unwrap()
    }
    pub fn pl_cap_time(&self, w: &W) -> f64 {
        self.val(w).cap_time.or(DEFAULT_PL.cap_time).unwrap()
    }
    /// `PL.kind`
    pub fn pl_kind(&self) -> Kind {
        self.active.map(|i| self.defs[i].kind()).unwrap_or("air")
    }
    /// `PL.craft`
    pub fn pl_craft(&self) -> &str {
        self.active_id().unwrap_or("")
    }
}

/// `toWorld`'s arithmetic for a frame.
pub fn to_world(f: Frame, p: [f64; 3]) -> Frame {
    let c = m::cos(f.yaw);
    let s = m::sin(f.yaw);
    Frame { x: f.x + p[0] * c + p[2] * s, y: f.y + p[1], z: f.z - p[0] * s + p[2] * c, yaw: f.yaw }
}
