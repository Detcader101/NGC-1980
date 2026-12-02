//! basecraft.js `createBaseOps`: the host side of the air base main.js wires to: the parked aircraft in their hangars,
//! deploy (a sortie from the board), the status line, the SR-71's slot. The base aircraft are crafts (crate::craft)
//! that also answer [`BaseCraft`] (`def.baseSlot`, `spawnAt`, `parkAt`, `sortie`, ...).
//!
//! Golden: tools/golden/air/baseops.mjs (basedeploybench's fixtures on the real createBaseOps + createCraftHost);
//! tests/basedeploybench.rs ports the bench's checks on the base host and the hand-over (the board's accounting and
//! the radio transaction are board.js's and the voice domain's).

use super::{BaseLayout, Spot, Which};
use crate::craft::{CraftHost, From, Js};
use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed;

/// `spawnAt(spot, mode)`'s mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// engines off, towed out onto the ramp
    Cold,
    /// engines running on the ramp
    Hot,
    /// lined up
    Runway,
}
impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Cold => "cold",
            Mode::Hot => "hot",
            Mode::Runway => "runway",
        }
    }
    pub fn parse(s: &str) -> Mode {
        match s {
            "cold" => Mode::Cold,
            "runway" => Mode::Runway,
            _ => Mode::Hot,
        }
    }
}

/// `def.sortie`: read by the host for the "sortie complete" hand-in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sortie {
    pub airborne: bool,
    pub on_base: bool,
    pub stopped: bool,
    pub done: bool,
    pub t: f64,
    pub stop_t: f64,
}

/// The base hooks of a base aircraft (basecraft.js's header): `baseSlot`, `startSpot`, `spawnAt`, `parkAt`, `lineUp`,
/// `defaultMode`, `sortie`, `crew`, `flying`.
pub trait BaseCraft<W: ?Sized> {
    /// `def.baseSlot`: the AB_SLOTS key of its hangar / shelter.
    fn base_slot(&self) -> &str;
    /// `def.startSpot` (`|| 'ramp'`).
    fn start_spot(&self) -> Option<Which> {
        None
    }
    /// `spawnAt(spot, mode)`: on the ground at the spot, ready to fly. May throw.
    fn spawn_at(&mut self, w: &mut W, sp: Spot, mode: Mode) -> Js<bool>;
    /// `typeof def.parkAt === 'function'`
    fn has_park_at(&self) -> bool {
        true
    }
    /// `parkAt(spot)`: a static parked aircraft in its hangar (not present). May throw (a `null` spot: the ported
    /// crafts throw as the JS does reading `sp.x`).
    fn park_at(&mut self, w: &mut W, sp: Option<Spot>) -> Js<()>;
    /// `def.lineUp` exists
    fn has_line_up(&self) -> bool {
        false
    }
    /// `lineUp()`: lined up for take-off, engines running.
    fn line_up(&mut self, _w: &mut W) {}
    /// `def.defaultMode?.()`
    fn default_mode(&self, _w: &W) -> Option<Mode> {
        None
    }
    /// `def.sortie` (`None`: the JS's `{}`).
    fn sortie(&self) -> Option<Sortie> {
        None
    }
    /// `def.crew`: the AI crew flies her (home).
    fn crew(&self) -> bool {
        false
    }
    /// `def.flying?.()`
    fn flying(&self, _w: &W) -> Option<bool> {
        None
    }
}

/// `createBaseOps(ctx)`. `defs` are the ids of the base aircraft (each registered with the craft host).
#[derive(Clone, Debug, Default)]
pub struct BaseOps {
    pub defs: Vec<String>,
    /// `ctx.params?.has('cold')`: deploy's default mode is 'cold'.
    pub params_cold: bool,
}

impl BaseOps {
    pub fn new(params_cold: bool) -> BaseOps {
        BaseOps { defs: vec![], params_cold }
    }
    fn has(&self, id: &str) -> bool {
        self.defs.iter().any(|d| d == id)
    }
    /// `ops.add(def)`: a base aircraft not present is parked in its slot.
    pub fn add<W: ?Sized>(&mut self, w: &mut W, host: &mut CraftHost<W>, l: &dyn BaseLayout, id: &str) -> Js<()> {
        if !self.has(id) {
            self.defs.push(id.to_string());
        }
        let Some(def) = host.get_mut(id) else { return Ok(()) };
        if !def.present(w)
            && let Some(b) = def.base()
            && b.has_park_at()
        {
            let sp = l.spot(b.base_slot(), Which::Park);
            b.park_at(w, sp)?;
        }
        Ok(())
    }
    /// `ops.attach(def)`: register it with the craft host (if it is not yet) and park it in its slot.
    pub fn attach<W: ?Sized>(
        &mut self,
        w: &mut W,
        host: &mut CraftHost<W>,
        l: &dyn BaseLayout,
        def: Box<dyn crate::craft::Craft<W>>,
    ) -> Js<()> {
        let id = def.id().to_string();
        if host.get(&id).is_none() {
            host.register(def)?;
        }
        self.add(w, host, l, &id)
    }
    /// `assigned()`: the craft host has it and it is present.
    fn assigned<W: ?Sized>(w: &W, host: &CraftHost<W>, id: &str) -> bool {
        host.active_id() == Some(id) && host.get(id).is_some_and(|d| d.present(w))
    }
    /// `ops.deploy(id, mode)`: the board's deploy. '' = out (and the player in it), else why not. Every throw from the
    /// aircraft or the craft host is caught here as the JS catches it; `mode` `None` = the default ('cold' with
    /// `?cold`, else 'hot').
    pub fn deploy<W: ?Sized>(
        &self,
        w: &mut W,
        host: &mut CraftHost<W>,
        l: &dyn BaseLayout,
        id: &str,
        mode: Option<Mode>,
    ) -> String {
        let mode = mode.unwrap_or(if self.params_cold { Mode::Cold } else { Mode::Hot });
        if !self.has(id) || host.get(id).is_none() {
            return if id == "sr71" {
                "THE SR-71 IS NOT ON THE BASE YET (ngc/look-sr71)".into()
            } else {
                "NOT AT THE AIR BASE".into()
            };
        }
        let label = host.get(id).unwrap().label().to_string();
        if host.get(id).unwrap().present(w) {
            if let Ok(true) = host.control(w, id, 0, From::Command) {
                return String::new();
            }
            return if Self::assigned(w, host, id) { String::new() } else { format!("CANNOT REACH THE {label}") };
        }
        // Keep a valid way back into the hangar before making a new aircraft present.
        let (slot, start, has_park) = {
            let def = host.get_mut(id).unwrap();
            match def.base() {
                Some(b) => (b.base_slot().to_string(), b.start_spot().unwrap_or(Which::Ramp), b.has_park_at()),
                None => return "NO HANGAR SLOT".into(),
            }
        };
        let sp = l.spot(&slot, start);
        let park = l.spot(&slot, Which::Park);
        let (Some(sp), Some(park)) = (sp, park) else { return "NO HANGAR SLOT".into() };
        if !has_park {
            return "NO HANGAR SLOT".into();
        }
        let r: Js<bool> = (|| {
            {
                let def = host.get_mut(id).unwrap();
                let b = def.base().unwrap();
                let m = if mode != Mode::Runway { b.default_mode(w).unwrap_or(mode) } else { mode };
                b.spawn_at(w, sp, m)?;
                if mode == Mode::Runway && b.has_line_up() {
                    b.line_up(w);
                }
            }
            host.control(w, id, 0, From::Command)
        })();
        if let Ok(true) = r {
            return String::new();
        }
        // park an unassigned spawn; preserve a completed handoff despite a late HUD error
        if Self::assigned(w, host, id) {
            return String::new();
        }
        {
            let def = host.get_mut(id).unwrap();
            let _ = def.base().unwrap().park_at(w, Some(park)); // (the board checks actual presence before refunding)
        }
        if host.get(id).unwrap().present(w) {
            format!("THE {label} IS ON THE RAMP BUT WOULD NOT TAKE A CREW")
        } else {
            format!("THE {label} WOULD NOT TAKE A CREW")
        }
    }
    /// `ops.status(id)`: the board's status line.
    pub fn status<W: ?Sized>(&self, w: &W, host: &mut CraftHost<W>, l: &dyn BaseLayout, id: &str) -> String {
        if !self.has(id) || host.get(id).is_none() {
            return "NO AIRCRAFT IN THE SLOT".into();
        }
        let name = l.name();
        if !host.get(id).unwrap().present(w) {
            return format!("IN THE HANGAR AT {name}");
        }
        let f = host.get(id).unwrap().frame(w).unwrap_or_default();
        let def = host.get_mut(id).unwrap();
        let b = def.base_ref();
        let so = b.and_then(|b| b.sortie()).unwrap_or_default();
        let crew = b.is_some_and(|b| b.crew());
        let flying = b.and_then(|b| b.flying(w)).unwrap_or(false);
        let d = m::hypot2(f.x - l.x(), f.z - l.z());
        if crew {
            format!("CREW FLYING HER HOME TO {name}")
        } else if so.on_base {
            format!("ON THE GROUND AT {name}")
        } else if flying {
            format!("FLYING  {} km FROM {name}", to_fixed(d / 1000.0, 1))
        } else {
            format!("ON THE GROUND {} km FROM {name}", to_fixed(d / 1000.0, 1))
        }
    }
}
