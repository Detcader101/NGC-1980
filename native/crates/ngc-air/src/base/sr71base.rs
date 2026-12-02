//! The SR-71A as a craft (game/js/craftsr71.js `createSR71Craft`) and as a base craft (game/js/units/air/basesr71.js
//! `attachSR71`) in one type, [`Sr71Craft`]: the JS adapter re-binds the craft's methods; here [`Sr71Craft::base`] is
//! `Some` once [`Sr71Craft::attach`] ran, and every method does what the re-bound JS method does.
//!
//! The player layer is [`Sr71Play`] (`D.P`); the host world is [`Sr71CraftWorld`] (main.js's two ctx objects as the
//! rules use them: the craft's and BASE_CTX). The war's hooks the layer calls (`reconTargets`, `samSites`, `samLaunch`)
//! read war.js's units, islands and the defence's rails: they are the world's (the JS rules are in the trait's docs).
//! The HAWK battery (defence/sam_hawk.js) is the world's too: the craft asks it to engage a round
//! ([`Sr71CraftWorld::hawk_engage`]), the program tells the craft when its HAWK reached one ([`Sr71Craft::hawk_hit`])
//! and asks where a round is ([`Sr71Craft::hawk_pos`], the JS's `getPos`).
//!
//! Not here (the program's): the model's merge and visibility, the strips' meshes, `look`, `camera`, `render`,
//! `silence`, `hud`, `mapFollow`, `mapOverlay`, the head and the chase camera ([`Sr71Craft::look_reset`] tells the
//! program when the JS re-centres them).

use super::home::{Sr71HomeState, sr71_home};
use super::ops::{BaseCraft, Mode, Sortie};
use super::{BaseLayout, Spot, Which, depart_end_of, rwy};
use crate::craft::{Avatar, Bounds, Craft, Frame, From, HostInfo, Js, Pl, Seat, Source, to_world};
use crate::heli::HotasState;
use crate::sr71::{Ctl, Event, LB, spec as S71};
use crate::sr71damage::Sr71Geo;
use crate::sr71play::{Launch, PassInfo, PlaceOpts, ReconTarget, SamSite, Sr71Input, Sr71Keys, Sr71Play, Sr71World};
use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed;
use ngc_core::three::{Quaternion, Vector3};

/// `SR71_INTEL_S`: photo intel keeps an area revealed for 10 min.
pub const SR71_INTEL_S: f64 = 600.0;

/// craftsr71.js's `clamp`: `Math.min(b, Math.max(a, v))` (basesr71.js's is the other way round).
fn clamp_c(v: f64, a: f64, b: f64) -> f64 {
    crate::min(b, crate::max(a, v))
}

/// The host: what the SR-71 craft and its base adapter read of main.js's ctx.
pub trait Sr71CraftWorld {
    /// `ctx.terrainH(x, z)`
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// `ctx.waterAt(x, z)`
    fn water_at(&self, x: f64, z: f64) -> bool;
    /// `ctx.keyDown` for the layer's keys.
    fn keys(&self) -> Sr71Keys;
    /// `ctx.CTL.state` (`None`: no `ctx.CTL`).
    fn hotas(&self) -> Option<HotasState>;
    /// `Math.random()`
    fn rnd(&mut self) -> f64;
    fn say(&mut self, text: &str, secs: f64);
    fn feed(&mut self, text: &str, kind: &str);
    /// `reconTargets()`: enemy (side 2) units alive with a position (`kind` = `u.type || 'unit'`), then for every enemy
    /// island the island (`kind` 'island', its name) and its standing structures with a mesh (at the mesh's world
    /// position, `s.kind || 'site'`), then the ground war's enemy squads (`g.kind || 'squad'`).
    fn recon_targets(&mut self) -> Vec<ReconTarget>;
    /// `samSites()`: every island's structure with `s.sam && !s.dead && s.side === 2`, named `I.name + ' SA-2'`.
    fn sam_sites(&mut self) -> Vec<SamSite>;
    /// `samLaunch(s, at, timing)`: `war.defence.remoteLaunch(s.site, at.x, at.y, at.z, timing)` (`None`: no round).
    fn sam_launch(&mut self, site: &SamSite, pos: Vector3, boost: f64, sustain: f64) -> Option<(Vector3, Vector3)>;
    /// `ctx.fog` exists (the photo intel is written into it).
    fn has_fog(&self) -> bool {
        true
    }
    /// A recon pass ended (`hooks.onRecon(found, pass)` is called; the craft then writes the intel): for the program's
    /// own use, before the [`Sr71CraftWorld::intel`] calls.
    fn recon_pass(&mut self, _found: &[ReconTarget], _pass: &PassInfo) {}
    /// `performance.now() / 1000`
    fn now(&self) -> f64;
    /// `fog.intel.push({ x, z, r, until })`
    fn intel(&mut self, _x: f64, _z: f64, _r: f64, _until: f64) {}
    /// `ctx.fx?.boom?.(x, y, z, size)`
    fn boom(&mut self, _x: f64, _y: f64, _z: f64, _size: f64) {}
    /// `ctx.onUnitLost?.(id, why, mine)`
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {}
    /// `ctx.autoNext?.()`
    fn auto_next(&mut self) {}
    /// `ctx.shake?.(k)` (main.js gives the SR-71's ctx none: the unstart's shake never happens in the JS game)
    fn shake(&mut self, _k: f64) {}
    /// `D.onLanded?.(D)` (stopped on the ground after a flight)
    fn on_landed(&mut self, _id: &str) {}
    /// BASE_CTX `onSortieEnd?.(D, mine)`
    fn on_sortie_end(&mut self, _id: &str, _mine: bool) {}
    /// BASE_CTX `params?.has('quick')`
    fn quick(&self) -> bool {
        false
    }
    /// The HAWK battery's `engage(getPos, onKill)` for round `id` (`index`: where it is in `P.sams`): false when no
    /// rail is loaded. Only called when the battery exists ([`Sr71Base::hawk`]).
    fn hawk_engage(&mut self, _id: u64, _index: usize) -> bool {
        false
    }
}

/// A rollable strip (`D.addStrip`): centre, length along `yaw`, width, floor height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub x: f64,
    pub z: f64,
    pub len: f64,
    pub wid: f64,
    pub y: f64,
    pub c: f64,
    pub s: f64,
}

/// What `attachSR71` adds.
#[derive(Clone)]
pub struct Sr71Base {
    pub l: &'static (dyn BaseLayout + Sync),
    /// out of her shelter
    pub out: bool,
    /// the AI crew flies her (home)
    pub crew: bool,
    /// the way home (`D.home`)
    pub home: Option<Sr71HomeState>,
    pub sortie: Sortie,
    /// `D.lastDt`
    pub last_dt: Option<f64>,
    /// the HAWK battery exists (`ctx.scene && ctx.war.defence.addExtra`)
    pub hawk: bool,
    /// `D.warp` (tests only)
    pub warp: Option<u32>,
}

/// The SR-71A craft (`D`).
#[derive(Clone)]
pub struct Sr71Craft {
    pub p: Sr71Play,
    pub strips: Vec<Strip>,
    pub parked: bool,
    pub down_t: f64,
    /// the closure's `wasGround`
    pub was_ground: bool,
    pub base: Option<Sr71Base>,
    /// Set when the JS re-centres the head and snaps the chase camera (`resetLook`, `P.snapChase`): enter, setSeat,
    /// KeyV. The program clears it.
    pub look_reset: bool,
}

/// The layer's host while the craft runs it: the strips' ground, the craft's hooks.
struct Cw<'a, W: ?Sized> {
    w: &'a mut W,
    strips: &'a [Strip],
    mine: bool,
    down_t: &'a mut f64,
    stow: bool,
}
fn strip_at(strips: &[Strip], x: f64, z: f64) -> Option<&Strip> {
    strips.iter().find(|s| {
        let (dx, dz) = (x - s.x, z - s.z);
        let a = dx * s.c - dz * s.s;
        let b = dx * s.s + dz * s.c;
        a.abs() <= s.wid / 2.0 && b.abs() <= s.len / 2.0
    })
}
/// craftsr71.js `groundY`: a strip's floor, else `max(terrainH, 0)`.
fn ground_y<W: Sr71CraftWorld + ?Sized>(w: &W, strips: &[Strip], x: f64, z: f64) -> f64 {
    let s = if strips.is_empty() { None } else { strip_at(strips, x, z) };
    match s {
        Some(s) => s.y,
        None => crate::max(w.terrain_h(x, z), 0.0),
    }
}
impl<W: Sr71CraftWorld + ?Sized> Sr71World for Cw<'_, W> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        ground_y(&*self.w, self.strips, x, z)
    }
    fn water(&self, x: f64, z: f64) -> bool {
        !(!self.strips.is_empty() && strip_at(self.strips, x, z).is_some())
            && self.w.water_at(x, z)
            && self.ground_y(x, z) <= 0.01
    }
    fn rnd(&mut self) -> f64 {
        self.w.rnd()
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.w.say(text, secs)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.w.feed(text, kind)
    }
    fn recon_targets(&mut self) -> Option<Vec<ReconTarget>> {
        Some(self.w.recon_targets())
    }
    /// `onRecon(found, pass)`: the photographed strip as circles along the track, the targets, for SR71_INTEL_S.
    fn on_recon(&mut self, found: &[ReconTarget], pass: &PassInfo) {
        self.w.recon_pass(found, pass);
        if !self.w.has_fog() {
            return;
        }
        let until = self.w.now() + SR71_INTEL_S;
        let ([x0, z0], [x1, z1]) = (pass.from, pass.to);
        let l = m::hypot2(x1 - x0, z1 - z0);
        let n = crate::max(1.0, (l / pass.swath).ceil());
        let mut i = 0.0;
        while i <= n {
            self.w.intel(x0 + (x1 - x0) * i / n, z0 + (z1 - z0) * i / n, pass.swath, until);
            i += 1.0;
        }
        for t in found {
            self.w.intel(t.x, t.z, 180.0, until);
        }
        if !found.is_empty() {
            let names: Vec<&str> = found.iter().filter(|t| t.kind == "island").map(|t| t.name.as_str()).collect();
            let s = names.join(", ");
            let what = if s.is_empty() { "TARGETS" } else { s.as_str() };
            self.w.feed(&format!("PHOTO INTEL: {what} MARKED FOR {} MIN", SR71_INTEL_S / 60.0), "info");
        }
    }
    fn sam_sites(&mut self) -> Option<Vec<SamSite>> {
        Some(self.w.sam_sites())
    }
    fn sam_launch(&mut self, site: &SamSite, pos: Vector3, boost: f64, sustain: f64) -> Launch {
        match self.w.sam_launch(site, pos, boost, sustain) {
            Some((p, dir)) => Launch::Fired { p, dir },
            None => Launch::Refused,
        }
    }
    /// craftsr71.js `lost(why)` (P.stow, when she is not the player's, waits until the layer's call returns: nothing
    /// after it in that call reads `P.exists`).
    fn on_lost_at(&mut self, why: &str, pos: Vector3) {
        self.w.feed(&format!("SR-71 LOST  -  {why}"), "bad");
        self.w.boom(pos.x, pos.y, pos.z, 3.0);
        self.w.on_unit_lost("sr71", why, self.mine);
        if self.mine {
            *self.down_t = 3.0;
        } else {
            self.stow = true;
        }
    }
    fn on_event(&mut self, e: &Event) {
        if e.e == "unstart" && self.mine {
            self.w.shake(0.6);
        }
    }
}

const NOT_OUT: &str = "NOT OUT";
const STOP_FIRST: &str = "STOP ON THE BASE FIRST";

impl Sr71Craft {
    /// `createSR71Craft(ctx)`: `geo`, `seed`, `bound` as [`Sr71Play::new`] takes them.
    pub fn new(geo: &Sr71Geo, seed: u32, bound: Option<f64>) -> Sr71Craft {
        Sr71Craft {
            p: Sr71Play::new(geo, seed, bound),
            strips: vec![],
            parked: false,
            down_t: 0.0,
            was_ground: true,
            base: None,
            look_reset: false,
        }
    }
    /// `attachSR71(ctx, D)`: the field's pavement as rollable strips, the base's state. `hawk`: the HAWK platoon was
    /// built (`ctx.scene && ctx.war.defence.addExtra`).
    pub fn attach(&mut self, l: &'static (dyn BaseLayout + Sync), hawk: bool) {
        let (ax, az) = l.axis();
        let yaw = m::atan2(ax, az);
        for [u0, u1, v0, v1] in l.paved() {
            let (x, z) = l.to_w((u0 + u1) / 2.0, (v0 + v1) / 2.0);
            self.add_strip(x, z, yaw, u1 - u0, v1 - v0, l.e());
        }
        self.base = Some(Sr71Base {
            l,
            out: false,
            crew: false,
            home: None,
            sortie: Sortie { airborne: false, on_base: true, stopped: true, done: false, t: 0.0, stop_t: 0.0 },
            last_dt: None,
            hawk,
            warp: None,
        });
    }
    /// `D.addStrip({ x, z, yaw, len, wid, y })` (the mesh is the program's).
    pub fn add_strip(&mut self, x: f64, z: f64, yaw: f64, len: f64, wid: f64, y: f64) {
        self.strips.push(Strip { x, z, len, wid, y, c: m::cos(yaw), s: m::sin(yaw) });
    }
    /// craftsr71.js `groundY(x, z)`.
    pub fn ground_y<W: Sr71CraftWorld + ?Sized>(&self, w: &W, x: f64, z: f64) -> f64 {
        ground_y(w, &self.strips, x, z)
    }
    fn yaw_of(&self) -> f64 {
        let f = self.p.a.forward();
        m::atan2(-f.x, -f.z)
    }
    fn gs(&self) -> f64 {
        m::hypot2(self.p.a.vel.x, self.p.a.vel.z)
    }

    // ---------------------------------------------------------------- API
    /// `D.placeOnGround(x, y, z, yaw, o)` (`y` None: the ground there).
    pub fn place_on_ground<W: Sr71CraftWorld + ?Sized>(
        &mut self,
        w: &W,
        x: f64,
        y: Option<f64>,
        z: f64,
        yaw: f64,
        o: &PlaceOpts,
    ) {
        let y = y.unwrap_or_else(|| self.ground_y(w, x, z));
        self.p.place_on_ground(x, y, z, yaw, o);
        self.parked = !o.hot;
        self.down_t = 0.0;
        if let Some(b) = self.base.as_mut() {
            b.out = true; // (ngc/sr71-fix) placed = out
        }
    }
    /// `D.placeInAir(x, y, z, yaw, o)`
    pub fn place_in_air(&mut self, x: f64, y: f64, z: f64, yaw: f64, o: &PlaceOpts) {
        let oy = o.y.or(if o.ft.is_none() { Some(y) } else { None });
        self.p.place_in_air(x, y, z, yaw, &PlaceOpts { y: oy, ..*o });
        self.parked = false;
        self.down_t = 0.0;
        if let Some(b) = self.base.as_mut() {
            b.out = true;
        }
    }
    /// `D.stow()`
    pub fn stow<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo) {
        self.p.stow();
        self.parked = false;
        if h.is("sr71") {
            w.auto_next();
        }
    }
    /// `D.towTo(x, z, yaw)`: a parked aircraft moved (no physics).
    pub fn tow_to<W: Sr71CraftWorld + ?Sized>(&mut self, w: &W, x: f64, z: f64, yaw: f64) -> bool {
        if !self.p.a.on_ground {
            return false;
        }
        let gy = self.ground_y(w, x, z);
        let a = &mut self.p.a;
        a.pos.x = x;
        a.pos.z = z;
        a.pos.y = gy + 1.97 - 0.045;
        a.q = Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), yaw);
        a.vel = Vector3::new(0.0, 0.0, 0.0);
        a.w = Vector3::new(0.0, 0.0, 0.0);
        true
    }
    /// `D.present()` (the base's: out of her shelter too).
    pub fn is_present(&self) -> bool {
        let p0 = self.p.exists && self.p.alive;
        match &self.base {
            Some(b) => b.out && p0,
            None => p0,
        }
    }
    /// `D.status()`
    pub fn status(&self) -> String {
        let (p, a) = (&self.p, &self.p.a);
        if !p.exists {
            return String::new();
        }
        if !p.alive {
            return "LOST".into();
        }
        if a.on_ground {
            return if a.eng.iter().any(|e| e.run) { "ON THE GROUND, ENGINES RUNNING".into() } else { "PARKED".into() };
        }
        let r = &p.recon;
        let mut s =
            format!("{}k FT  M {}", ngc_core::jsutil::js_num_str(m::round(a.alt_ft / 1000.0)), to_fixed(a.mach, 1));
        if r.on {
            s += if r.ok { "  CAMERAS RUNNING" } else { "  CAMERAS ON" };
        }
        if !r.marks.is_empty() {
            s += &format!("  {} PHOTOGRAPHED", r.marks.len());
        }
        s
    }
    /// `D.frame(out)`
    pub fn frame_of(&self) -> Frame {
        let a = &self.p.a;
        Frame { x: a.pos.x, y: a.pos.y, z: a.pos.z, yaw: self.yaw_of() }
    }
    /// `D.bounds()`: a parked footprint.
    pub fn bounds_of(&self) -> Option<Bounds> {
        if !(self.is_present() && self.p.a.on_ground) {
            return None;
        }
        let y = self.yaw_of();
        let (c, s, off) = (m::cos(y), m::sin(y), 1.0);
        let a = &self.p.a;
        Some(Bounds {
            x: a.pos.x + off * s,
            z: a.pos.z + off * c,
            yaw: y,
            hl: 16.4,
            hw: 2.2,
            y0: a.pos.y - 1.97,
            y1: a.pos.y + 1.2,
        })
    }
    /// `D.canExit()`
    pub fn can_exit_msg(&self) -> String {
        if self.p.a.on_ground && self.gs() < 0.5 { String::new() } else { "STOP ON THE GROUND FIRST".into() }
    }
    /// `D.exitSpots()` (`seat`: `crafts.seat`)
    pub fn exit_spots(&self, seat: usize) -> Vec<Frame> {
        let seats = sr71_seats();
        let s = seats.get(seat).unwrap_or(&seats[0]);
        let f = self.frame_of();
        let yaw = self.yaw_of();
        [s.exit.unwrap(), [3.2, -1.95, -15.0]]
            .iter()
            .map(|p| {
                let q = to_world(f, *p);
                Frame { x: q.x, y: q.y, z: q.z, yaw }
            })
            .collect()
    }
    /// `D.menuNote()`
    pub fn menu_note(&self) -> String {
        format!("SR-71 JP-7 {} LB", ngc_core::jsutil::js_num_str(m::round(self.p.a.fuel * LB)))
    }
    /// `D.hud().fuel`: the fuel in per cent (the rest of `hud()` is UI).
    pub fn fuel_pct(&self) -> f64 {
        self.p.a.fuel / S71::FUEL_MAX * 100.0
    }

    // ---------------------------------------------------------------- the frame
    /// The layer's frame with the craft as its host and the base's controls hook (`P.override`).
    fn run_layer<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, dt: f64, active: bool) {
        let inp = Sr71Input { keys: w.keys(), hotas: w.hotas(), inactive: !active, override_ctl: None };
        let mine = h.is("sr71");
        let mut cw = Cw { w, strips: &self.strips, mine, down_t: &mut self.down_t, stow: false };
        if let Some(mut c) = self.p.frame_controls(&mut cw, dt, &inp) {
            if let Some(b) = self.base.as_mut() {
                override_ctl(b, &mut self.p, cw.w, mine, &mut c);
            }
            self.p.frame_run(&mut cw, dt, &inp, c);
        }
        if cw.stow {
            self.p.stow();
        }
    }
    /// craftsr71.js `D.update(dt)`
    fn update0<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, dt: f64, z: &mut Avatar) {
        if !self.p.exists {
            return;
        }
        self.run_layer(w, h, dt, true);
        let a = &self.p.a;
        z.pos = a.pos;
        z.vel = a.vel;
        z.landed = a.on_ground;
        let f = a.forward();
        let fl = m::hypot2(f.x, f.z);
        if fl > 0.15 {
            z.facing = (f.x / fl, f.z / fl);
        }
        if a.on_ground && self.gs() < 0.5 && !self.was_ground {
            self.was_ground = true;
            w.on_landed("sr71");
        }
        if !self.p.a.on_ground {
            self.was_ground = false;
        }
        if self.down_t > 0.0 {
            self.down_t -= dt;
            if self.down_t <= 0.0 {
                self.p.stow();
                w.auto_next();
            }
        }
    }
    /// craftsr71.js `D.idle(dt)` (its `D.present()` is the base's once attached).
    fn idle0<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, dt: f64) {
        if !self.is_present() {
            return;
        }
        self.run_layer(w, h, dt, false);
    }
    /// craftsr71.js `D.key(code, e)`
    fn key0<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, code: &str, shift: bool) -> bool {
        if code == "KeyV" {
            self.look_reset = true;
        }
        let mut cw = Cw { w, strips: &self.strips, mine: h.is("sr71"), down_t: &mut self.down_t, stow: false };
        let r = self.p.key(&mut cw, code, shift);
        if cw.stow {
            self.p.stow();
        }
        r
    }
    /// craftsr71.js `D.exit()`: parks her where she is.
    fn exit0(&mut self) {
        self.p.a.canopy_cmd = 1.0;
        self.p.thr = 0.0;
        self.parked = true;
        self.p.a.ap.on = false;
    }
    /// `D.hurt(amount, why, at)`: into the component model, by the hit point when it is on her (25 m).
    pub fn hurt_at<W: Sr71CraftWorld + ?Sized>(
        &mut self,
        w: &mut W,
        h: HostInfo,
        amount: f64,
        why: Option<&str>,
        at: Option<Vector3>,
    ) {
        let mut pt = None;
        if let Some(at) = at
            && at.x.is_finite()
        {
            let hv = at.sub(self.p.a.pos).apply_quaternion(self.p.a.q.invert());
            if hv.length() < 25.0 {
                pt = Some([hv.x, hv.y, hv.z]);
            }
        }
        let mut cw = Cw { w, strips: &self.strips, mine: h.is("sr71"), down_t: &mut self.down_t, stow: false };
        self.p.hurt(&mut cw, amount * 0.8, why, pt);
        if cw.stow {
            self.p.stow();
        }
    }
    /// `D.pl`: what war.js sees.
    pub fn pl_of(&self) -> Pl {
        let a = &self.p.a;
        Pl {
            alive: Some(self.is_present() && !crate::truthy(self.down_t)),
            landed: Some(a.on_ground),
            in_cave: Some(false),
            hit_r: Some(7.0),
            sight: Some(if a.pos.y < 3000.0 { 300.0 } else { 0.0 }),
            sources: Some(
                self.p.recon_sources().map(|v| v.iter().map(|s| Source { x: s[0], z: s[1], r: s[2] }).collect()),
            ),
            detect: Some(clamp_c(1.0 - (a.pos.y - 1500.0) / 6000.0, 0.03, 1.0)),
            cap_time: None,
        }
    }

    // ---------------------------------------------------------------- the base
    fn b(&self) -> &Sr71Base {
        self.base.as_ref().expect("attachSR71 first")
    }
    fn bm(&mut self) -> &mut Sr71Base {
        self.base.as_mut().expect("attachSR71 first")
    }
    /// `D.spawnAt(sp, mode)`
    pub fn spawn_at_base<W: Sr71CraftWorld + ?Sized>(&mut self, w: &W, sp: Spot, mode: Mode) -> bool {
        let e = self.b().l.e();
        self.place_on_ground(
            w,
            sp.x,
            Some(e),
            sp.z,
            sp.yaw,
            &PlaceOpts { hot: mode != Mode::Cold, fuel_lb: Some(65000.0), ..PlaceOpts::default() },
        );
        self.p.a.ap.on = false;
        let b = self.bm();
        b.out = true;
        b.crew = false;
        b.home = None;
        b.sortie = Sortie { airborne: false, on_base: true, stopped: true, done: false, t: 0.0, stop_t: 0.0 };
        true
    }
    /// `D.parkAt(sp)` (a null spot throws, as the JS's `sp.x`).
    pub fn park_at_base<W: Sr71CraftWorld + ?Sized>(&mut self, w: &W, sp: Option<Spot>) -> Js<()> {
        let Some(sp) = sp else { return Err("Cannot read properties of null (reading 'x')".into()) };
        let e = self.b().l.e();
        self.place_on_ground(w, sp.x, Some(e), sp.z, sp.yaw, &PlaceOpts::default());
        let b = self.bm();
        b.out = false;
        b.crew = false;
        b.home = None;
        Ok(())
    }
    /// `D.lineUp()`: towed to the departure end, engines running (a tow keeps her damage).
    pub fn line_up_base<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W) {
        let l = self.b().l;
        let ei = depart_end_of(l, l.to_l(self.p.a.pos.x, self.p.a.pos.z).0);
        let e = l.ends()[ei];
        let (x, z) = l.to_w(e.u + e.dir * 80.0, 0.0);
        let o =
            PlaceOpts { hot: true, fuel_lb: Some(self.p.a.fuel * 2.20462), keep_damage: true, ..PlaceOpts::default() };
        self.place_on_ground(w, x, Some(l.e()), z, l.yaw_of(e.dir, 0.0), &o);
        self.p.a.canopy_cmd = 0.0;
        w.say(
            &format!("TOWED TO RUNWAY {}, ENGINES RUNNING  -  SHIFT TO FULL AB, ROTATE AT ~190 KIAS (S)", rwy(e.num)),
            3.0,
        );
    }
    /// basesr71.js `handIn()`: into her shelter, the sortie ends.
    fn hand_in_now<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, mine: bool) {
        let l = self.b().l;
        let _ = self.park_at_base(w, l.spot("sr71", Which::Park));
        w.feed(&format!("{}: SR-71A IN HER SHELTER  -  SORTIE COMPLETE", l.name()), "good");
        w.on_sortie_end("sr71", mine);
    }
    /// `D.handIn()`: '' or why not.
    pub fn hand_in<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, mine: bool) -> String {
        if !self.is_present() {
            return NOT_OUT.into();
        }
        let so = self.b().sortie;
        if !so.on_base || !so.stopped {
            return STOP_FIRST.into();
        }
        self.hand_in_now(w, mine);
        String::new()
    }
    /// `D.flying()`
    pub fn flying_now(&self) -> bool {
        self.is_present() && !self.p.a.on_ground
    }
    /// The HAWK's `onKill` for round `id`: the round goes, and the player hears it.
    pub fn hawk_hit<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, id: u64) {
        if let Some(i) = self.p.sams.iter().position(|s| s.id == id) {
            self.p.sams.remove(i); // (endSam(m, 'hit'): the visuals)
        }
        if h.is("sr71") {
            w.feed(&format!("{} HAWK: SAM INTERCEPTED", self.b().l.name()), "good");
        }
    }
    /// The HAWK's `getPos` for round `id`: where it is while it flies.
    pub fn hawk_pos(&self, id: u64) -> Option<Vector3> {
        self.p.sams.iter().find(|s| s.id == id).map(|s| s.p)
    }
    /// basesr71.js `track(dt)`: the sortie, the HAWK bubble, the buildings, the end of the way home, the hand-in.
    fn track<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, mine: bool, dt: f64) {
        let l = self.b().l;
        self.bm().last_dt = Some(dt);
        let gs = self.gs();
        let a = &self.p.a;
        let (pos, on_ground, alt_ft) = (a.pos, a.on_ground, a.alt_ft);
        let gyb = crate::max(w.terrain_h(pos.x, pos.z), 0.0);
        let b = self.bm();
        if !on_ground && pos.y - gyb > 15.0 {
            b.sortie.airborne = true;
        }
        b.sortie.on_base = on_ground && l.on_pavement(pos.x, pos.z, 10.0).is_some();
        b.sortie.stopped = b.sortie.on_base && gs < 1.0;
        b.sortie.stop_t = if b.sortie.stopped { b.sortie.stop_t + dt } else { 0.0 };
        let hawk = b.hawk;
        if !self.p.sams.is_empty() && m::hypot2(pos.x - l.x(), pos.z - l.z()) < 15000.0 && alt_ft < 20000.0 {
            let ids: Vec<u64> = self.p.sams.iter().map(|s| s.id).collect();
            for id in ids {
                let Some(i) = self.p.sams.iter().position(|s| s.id == id) else { continue };
                let mm = &mut self.p.sams[i];
                if mm.hawk {
                    let t = mm.hawk_t.unwrap_or(0.0) + dt;
                    mm.hawk_t = Some(t);
                    if t > 14.0 {
                        self.p.sams.remove(i); // (endSam(m, 'self'))
                    }
                    continue;
                }
                mm.doomed = true;
                let ok = if hawk {
                    mm.hawk = true;
                    w.hawk_engage(id, i)
                } else {
                    false
                };
                if !ok {
                    self.p.sams.remove(i);
                    if mine {
                        w.feed(&format!("{} HAWK BATTERY: SAM ENGAGED AND DESTROYED", l.name()), "good");
                    }
                }
            }
            if self.p.sams.is_empty() {
                self.p.rwr = 0.0;
            }
        }
        if self.p.a.on_ground
            && let Some(name) = l.hit_building(pos.x, pos.z, 3.0)
            && gs > 0.3
        {
            self.p.a.vel = Vector3::new(0.0, 0.0, 0.0);
            if mine {
                w.say(&format!("STOP  -  THE {name} IS IN THE WAY"), 1.4);
            }
        }
        let b = self.bm();
        if b.home.is_some_and(|hm| hm.phase == Some("rollout")) && gs < 0.5 {
            b.home = None;
            if b.crew {
                b.sortie.done = true;
            } else {
                w.say("STOPPED  -  O ENGINES OFF (THE CREW TOWS HER IN)  ·  SHIFT+O HAND HER IN NOW", 3.0);
            }
        }
        let so = self.b().sortie;
        if so.done || (so.airborne && so.stop_t > 2.0 && self.p.a.eng.iter().all(|e| !e.run)) {
            self.hand_in_now(w, mine);
        }
    }
    /// basesr71.js `D.key(code, e)`
    fn key_base<W: Sr71CraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, code: &str, shift: bool) -> bool {
        let l = self.b().l;
        let a = &self.p.a;
        match (code, shift) {
            ("KeyN", false) => {
                if a.on_ground {
                    w.say("HOME AUTOPILOT: IN THE AIR", 1.2);
                    return true;
                }
                self.bm().home = Some(Sr71HomeState::default());
                w.say(&format!("HOME AUTOPILOT: {}  -  APPROACH, CHUTE, STOP (STICK TO TAKE OVER)", l.name()), 2.4);
                true
            }
            ("KeyN", true) => self.key0(w, h, "KeyN", true),
            ("KeyL", true) => {
                if a.on_ground && l.on_pavement(a.pos.x, a.pos.z, 30.0).is_some() && m::hypot2(a.vel.x, a.vel.z) < 2.0 {
                    self.line_up_base(w);
                } else {
                    w.say("TOW TO THE RUNWAY: STOPPED ON THE BASE ONLY", 1.4);
                }
                true
            }
            ("KeyO", true) => {
                let r = self.hand_in(w, h.is("sr71"));
                if !r.is_empty() {
                    w.say(if r == STOP_FIRST { "HAND HER IN: STOPPED ON THE BASE" } else { &r }, 1.6);
                }
                true
            }
            _ => self.key0(w, h, code, shift),
        }
    }
}

/// basesr71.js `override(c)` (P.override): the way home flies her unless the pilot moves the stick.
fn override_ctl<W: Sr71CraftWorld + ?Sized>(b: &mut Sr71Base, p: &mut Sr71Play, w: &mut W, mine: bool, c: &mut Ctl) {
    let Some(home) = b.home.as_mut() else { return };
    if !b.crew && mine && (c.pitch.abs() > 0.15 || c.roll.abs() > 0.15) {
        b.home = None;
        p.a.ap.on = false;
        w.say("HOME AUTOPILOT OFF  -  YOU HAVE CONTROL", 1.4);
        return;
    }
    let dt = match b.last_dt {
        Some(d) if crate::truthy(d) => d,
        _ => 1.0 / 60.0,
    };
    let gy = |x: f64, z: f64| crate::max(w.terrain_h(x, z), 0.0);
    let mut msgs: Vec<String> = vec![];
    let mut say = |s: &str| msgs.push(s.to_string());
    let ph = sr71_home(&mut p.a, home, b.l, dt, &gy, c, Some(&mut say));
    home.phase = Some(ph);
    for s in msgs {
        w.feed(&s, "info");
    }
    p.thr = c.throttle.map(|t| t[0]).unwrap_or(0.0);
}

/// The two seats: the pilot's and the RSO's behind it, boarded by the ladder on the left.
pub fn sr71_seats() -> Vec<Seat> {
    vec![
        Seat {
            id: "pilot",
            label: "PILOT",
            role: "driver",
            door: Some([-1.4, 0.0, -15.2]),
            exit: Some([-3.2, -1.95, -15.2]),
            reach: Some(3.0),
            ..Seat::default()
        },
        Seat {
            id: "rso",
            label: "RSO",
            role: "crew",
            door: Some([-1.4, 0.0, -13.2]),
            exit: Some([-3.2, -1.95, -13.2]),
            reach: Some(3.0),
            ..Seat::default()
        },
    ]
}

impl<W: Sr71CraftWorld + ?Sized> Craft<W> for Sr71Craft {
    fn id(&self) -> &str {
        "sr71"
    }
    fn label(&self) -> &str {
        "SR-71A BLACKBIRD"
    }
    fn kind(&self) -> crate::craft::Kind {
        "air"
    }
    fn seats(&self) -> Vec<Seat> {
        sr71_seats()
    }
    fn present(&self, _w: &W) -> bool {
        self.is_present()
    }
    fn frame(&self, _w: &W) -> Option<Frame> {
        Some(self.frame_of())
    }
    /// `D.enter(seat, from)` (with no `from` the JS calls `crafts.control('sr71', seat, 'spawn')`: the program does).
    fn enter(&mut self, w: &mut W, _h: HostInfo, seat: usize, from: From) -> Js<bool> {
        if !self.is_present() {
            return Ok(false);
        }
        self.p.seat = if seat == 1 { 1 } else { 0 };
        self.look_reset = true;
        self.parked = false;
        if from == From::Foot || from == From::Spawn {
            self.p.a.canopy_cmd = 0.0;
            let who = if self.p.seat == 1 { "RSO" } else { "PILOT" };
            let eng = if self.p.a.eng.iter().any(|e| e.run) { "ENGINES RUNNING" } else { "I: START CART" };
            w.say(&format!("IN THE SR-71  -  {who}  ·  {eng}  ·  [ ] SEAT  ·  V VIEW  ·  Y CLIMB OUT"), 2.6);
        }
        Ok(true)
    }
    fn can_exit(&self, _w: &W) -> String {
        self.can_exit_msg()
    }
    /// `D.exit(next)`: the base's (never parks in the air: the crew flies her home), else the craft's.
    fn exit(&mut self, w: &mut W, _h: HostInfo, _next: Option<&str>) -> Js<()> {
        if self.base.is_none() {
            self.exit0();
            return Ok(());
        }
        if self.is_present() && !self.p.a.on_ground {
            let l = self.b().l;
            let b = self.bm();
            b.crew = true;
            if b.home.is_none() {
                b.home = Some(Sr71HomeState::default());
            }
            w.feed(&format!("SR-71: THE CREW IS FLYING HER HOME TO {}", l.name()), "info");
            return Ok(());
        }
        self.exit0();
        let l = self.b().l;
        if self.is_present() && l.on_pavement(self.p.a.pos.x, self.p.a.pos.z, 30.0).is_some() {
            self.bm().sortie.done = true;
        }
        Ok(())
    }
    fn set_seat(&mut self, _w: &mut W, i: usize) -> Option<bool> {
        self.p.seat = if i != 0 { 1 } else { 0 };
        self.look_reset = true;
        Some(true)
    }
    fn has_set_seat(&self) -> bool {
        true
    }
    fn update(&mut self, w: &mut W, h: HostInfo, dt: f64, z: &mut Avatar) {
        if self.base.is_none() {
            self.update0(w, h, dt, z);
            return;
        }
        if !self.b().out {
            return;
        }
        let n = self.b().warp.filter(|&k| k != 0).unwrap_or(1);
        let mut i = 0;
        while i < n && self.is_present() {
            self.update0(w, h, dt, z);
            if self.is_present() {
                self.track(w, h.is("sr71"), dt);
            }
            i += 1;
        }
    }
    fn idle(&mut self, w: &mut W, h: HostInfo, dt: f64) {
        if self.base.is_none() {
            self.idle0(w, h, dt);
            return;
        }
        if !self.is_present() {
            return;
        }
        self.idle0(w, h, dt);
        if self.is_present() {
            self.track(w, h.is("sr71"), dt);
        }
    }
    fn key(&mut self, w: &mut W, h: HostInfo, code: &str, shift: bool) -> bool {
        if self.base.is_some() { self.key_base(w, h, code, shift) } else { self.key0(w, h, code, shift) }
    }
    fn first_person(&self, _w: &W) -> bool {
        self.p.view_cockpit
    }
    fn hurt(&mut self, w: &mut W, h: HostInfo, amount: f64, why: &str, at: Option<Vector3>) {
        self.hurt_at(w, h, amount, Some(why).filter(|s| !s.is_empty()), at)
    }
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        self.bounds_of().map(|b| vec![b])
    }
    fn pl(&self, _w: &W) -> Pl {
        self.pl_of()
    }
    fn base(&mut self) -> Option<&mut dyn BaseCraft<W>> {
        if self.base.is_some() { Some(self) } else { None }
    }
    fn base_ref(&self) -> Option<&dyn BaseCraft<W>> {
        if self.base.is_some() { Some(self) } else { None }
    }
}

impl<W: Sr71CraftWorld + ?Sized> BaseCraft<W> for Sr71Craft {
    fn base_slot(&self) -> &str {
        "sr71"
    }
    fn start_spot(&self) -> Option<Which> {
        Some(Which::Park)
    }
    fn spawn_at(&mut self, w: &mut W, sp: Spot, mode: Mode) -> Js<bool> {
        Ok(self.spawn_at_base(w, sp, mode))
    }
    fn park_at(&mut self, w: &mut W, sp: Option<Spot>) -> Js<()> {
        self.park_at_base(w, sp)
    }
    fn has_line_up(&self) -> bool {
        true
    }
    fn line_up(&mut self, w: &mut W) {
        self.line_up_base(w)
    }
    fn default_mode(&self, w: &W) -> Option<Mode> {
        Some(if w.quick() { Mode::Hot } else { Mode::Cold })
    }
    fn sortie(&self) -> Option<Sortie> {
        Some(self.b().sortie)
    }
    fn crew(&self) -> bool {
        self.b().crew
    }
    fn flying(&self, _w: &W) -> Option<bool> {
        Some(self.flying_now())
    }
}
