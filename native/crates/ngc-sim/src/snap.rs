//! A snapshot of the war: every view a program draws from as owned data (no borrow of the [`Sim`], nothing that is
//! not `Send`), built after a step by the war's own thread ([`crate::thread::WarThread`]) and read by the program's
//! frame behind an `Arc`.
//!
//! Each type mirrors a view of [`crate::view`] field for field, with the borrowed parts owned (`String` for `&str`,
//! the war's records cloned: [`MarBody`], [`Strider`], ...); where the view type can be had back cheaply there is a
//! `view()` that lends it, so drawing code written against [`Sim`]'s views runs on a snapshot unchanged.
//!
//! What a program needs to place things smoothly between two steps (the war steps at a fixed rate, the program draws
//! at its own): two snapshots and the time since ([`crate::thread::Frame`]: interpolation, one step late, by
//! [`Keyed::key`]), and for the ALBATROSS, which the player's aircraft stands on, her pose at any time from the
//! war's own formula ([`DeckMotion::at`]).
use std::time::Instant;

use ngc_core::jsmath::{cos, hypot3, pow, sin};
use ngc_core::three::Vector3;
use ngc_infantry::marine::HitVolume;
use ngc_infantry::richmarine::PoseSource;
use ngc_naval::seamotion::{self, Sea, ShipMotion};
use ngc_war::groundwar::groundsim::{Cas, Crawl, GsUnit, HitShape, MarAi, MarBody, RichView, Thr};
use ngc_war::runaway::hovertank::HoverTank;
use ngc_war::runaway::sandbox::SbEvent;
use ngc_war::runaway::strider::Strider;
use ngc_war::squad::FigSt;
use ngc_war::war::{Cap, IslandPad, Look, Sky, Store, Target, Turret, WarFx};

use crate::deck::{DeckJetView, PlayerDeckNews};
use crate::view::*;
use crate::{Sim, Tracker};

/// A record matched between two snapshots by its identity (the war's id).
pub trait Keyed {
    fn key(&self) -> u64;
}

/// A unit (`W.units`): [`UnitView`] owned.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: u64,
    pub ty: String,
    pub kind: Option<String>,
    pub side: u8,
    pub class: UnitClass,
    pub state: UnitState,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    pub yaw: f64,
    pub hp: f64,
    pub hp_max: f64,
    pub target: Target,
    /// (sim5) [`UnitView::r`].
    pub r: f64,
}
impl Unit {
    fn of(u: &UnitView) -> Unit {
        Unit {
            id: u.id,
            ty: u.ty.to_string(),
            kind: u.kind.map(str::to_string),
            side: u.side,
            class: u.class,
            state: u.state,
            pos: u.pos,
            vel: u.vel,
            att: u.att,
            yaw: u.yaw,
            hp: u.hp,
            hp_max: u.hp_max,
            target: u.target,
            r: u.r,
        }
    }
    /// The view it was made from.
    pub fn view(&self) -> UnitView<'_> {
        UnitView {
            id: self.id,
            ty: &self.ty,
            kind: self.kind.as_deref(),
            side: self.side,
            class: self.class,
            state: self.state,
            pos: self.pos,
            vel: self.vel,
            att: self.att,
            yaw: self.yaw,
            hp: self.hp,
            hp_max: self.hp_max,
            target: self.target,
            r: self.r,
        }
    }
}
impl Keyed for Unit {
    fn key(&self) -> u64 {
        self.id
    }
}

/// A ship: [`ShipView`] owned.
#[derive(Clone, Debug)]
pub struct Ship {
    pub unit: Unit,
    pub pose_pos: V3,
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub speed: f64,
    pub yaw_rate: f64,
    pub sinking: Option<f64>,
    pub length: f64,
    pub beam: f64,
    pub deck: f64,
    /// (sim5) [`ShipView::tower`].
    pub tower: Option<[f64; 3]>,
    pub guns: Vec<ShipGunView>,
    pub turrets: Vec<Turret>,
    pub sky: Option<Sky>,
    pub albatross: Option<ngc_naval::albatross::Albatross>,
}
impl Ship {
    fn of(s: &ShipView) -> Ship {
        Ship {
            unit: Unit::of(&s.unit),
            pose_pos: s.pose_pos,
            heave: s.heave,
            pitch: s.pitch,
            roll: s.roll,
            speed: s.speed,
            yaw_rate: s.yaw_rate,
            sinking: s.sinking,
            length: s.length,
            beam: s.beam,
            deck: s.deck,
            tower: s.tower,
            guns: s.guns.clone(),
            turrets: s.turrets.to_vec(),
            sky: s.sky.cloned(),
            albatross: s.albatross.cloned(),
        }
    }
    /// The view (its guns' list copied).
    pub fn view(&self) -> ShipView<'_> {
        ShipView {
            unit: self.unit.view(),
            pose_pos: self.pose_pos,
            heave: self.heave,
            pitch: self.pitch,
            roll: self.roll,
            speed: self.speed,
            yaw_rate: self.yaw_rate,
            sinking: self.sinking,
            length: self.length,
            beam: self.beam,
            deck: self.deck,
            tower: self.tower,
            guns: self.guns.clone(),
            turrets: &self.turrets,
            sky: self.sky.as_ref(),
            albatross: self.albatross.as_ref(),
        }
    }
}
impl Keyed for Ship {
    fn key(&self) -> u64 {
        self.unit.id
    }
}

/// A helicopter or tilt-rotor: [`RotaryView`] owned.
#[derive(Clone, Debug)]
pub struct Rotary {
    pub unit: Unit,
    pub airframe: &'static str,
    pub rotor: f64,
    pub nacelle: Option<f64>,
    pub fold: f64,
    pub ramp: f64,
    pub crashing: bool,
    pub crashed: bool,
    pub squad: Option<u64>,
    pub gun_aim: Option<V3>,
    pub gun_firing: bool,
    /// What the models read beyond (sim3 goal 2): see [`RotaryView`]'s fields of the same names.
    pub tpp: [(f64, f64); 2],
    pub coll: f64,
    pub cone: f64,
    pub n1: f64,
    pub landing_light: bool,
    pub th75: Option<f64>,
    pub gear: f64,
    pub flap: f64,
    pub controls: [f64; 3],
    pub fan: f64,
    pub vanes: (f64, f64),
    pub aim: Option<V3>,
    pub alert: f64,
    pub legs: f64,
}
impl Rotary {
    fn of(r: &RotaryView) -> Rotary {
        let RotaryView {
            unit,
            airframe,
            rotor,
            nacelle,
            fold,
            ramp,
            crashing,
            crashed,
            squad,
            gun_aim,
            gun_firing,
            tpp,
            coll,
            cone,
            n1,
            landing_light,
            th75,
            gear,
            flap,
            controls,
            fan,
            vanes,
            aim,
            alert,
            legs,
        } = *r;
        Rotary {
            unit: Unit::of(&unit),
            airframe,
            rotor,
            nacelle,
            fold,
            ramp,
            crashing,
            crashed,
            squad,
            gun_aim,
            gun_firing,
            tpp,
            coll,
            cone,
            n1,
            landing_light,
            th75,
            gear,
            flap,
            controls,
            fan,
            vanes,
            aim,
            alert,
            legs,
        }
    }
    /// The view.
    pub fn view(&self) -> RotaryView<'_> {
        RotaryView {
            unit: self.unit.view(),
            airframe: self.airframe,
            rotor: self.rotor,
            nacelle: self.nacelle,
            fold: self.fold,
            ramp: self.ramp,
            crashing: self.crashing,
            crashed: self.crashed,
            squad: self.squad,
            gun_aim: self.gun_aim,
            gun_firing: self.gun_firing,
            tpp: self.tpp,
            coll: self.coll,
            cone: self.cone,
            n1: self.n1,
            landing_light: self.landing_light,
            th75: self.th75,
            gear: self.gear,
            flap: self.flap,
            controls: self.controls,
            fan: self.fan,
            vanes: self.vanes,
            aim: self.aim,
            alert: self.alert,
            legs: self.legs,
        }
    }
}
impl Keyed for Rotary {
    fn key(&self) -> u64 {
        self.unit.id
    }
}

/// An aircraft of the air war: [`AirView`] owned.
#[derive(Clone, Debug)]
pub struct Air {
    pub unit: Unit,
    pub kind: &'static str,
    pub name: String,
    pub gear: f64,
    pub hook: f64,
    pub canopy: f64,
    pub surf: [f64; 6],
    pub engines: [(f64, f64); 2],
    pub on_ground: bool,
    pub on_cat: bool,
    pub towed: bool,
    pub trapped: bool,
    pub ejected: bool,
    pub drone: bool,
    pub sweep: f64,
}
impl Air {
    fn of(a: &AirView) -> Air {
        Air {
            unit: Unit::of(&a.unit),
            kind: a.kind,
            name: a.name.to_string(),
            gear: a.gear,
            hook: a.hook,
            canopy: a.canopy,
            surf: a.surf,
            engines: a.engines,
            on_ground: a.on_ground,
            on_cat: a.on_cat,
            towed: a.towed,
            trapped: a.trapped,
            ejected: a.ejected,
            drone: a.drone,
            sweep: a.sweep,
        }
    }
    /// The view.
    pub fn view(&self) -> AirView<'_> {
        AirView {
            unit: self.unit.view(),
            kind: self.kind,
            name: &self.name,
            gear: self.gear,
            hook: self.hook,
            canopy: self.canopy,
            surf: self.surf,
            engines: self.engines,
            on_ground: self.on_ground,
            on_cat: self.on_cat,
            towed: self.towed,
            trapped: self.trapped,
            ejected: self.ejected,
            drone: self.drone,
            sweep: self.sweep,
        }
    }
}
impl Keyed for Air {
    fn key(&self) -> u64 {
        self.unit.id
    }
}

/// A structure or gun on an island: [`StructView`] owned.
#[derive(Clone, Debug, PartialEq)]
pub struct Structure {
    pub kind: String,
    pub side: u8,
    pub pos: V3,
    pub yaw: f64,
    pub r: f64,
    pub h: f64,
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    pub building: f64,
    pub rubble: bool,
    pub look: Option<Look>,
    pub sam: Option<String>,
    pub gun: Option<GunAim>,
    /// (sim5) [`StructView::hull`]
    pub hull: Option<f64>,
}
impl Structure {
    /// The view.
    pub fn view(&self) -> StructView<'_> {
        StructView {
            kind: &self.kind,
            side: self.side,
            pos: self.pos,
            yaw: self.yaw,
            r: self.r,
            h: self.h,
            hp: self.hp,
            max: self.max,
            dead: self.dead,
            building: self.building,
            rubble: self.rubble,
            look: self.look,
            sam: self.sam.as_deref(),
            gun: self.gun,
            hull: self.hull,
        }
    }
}

/// An island: [`IslandView`] owned.
#[derive(Clone, Debug)]
pub struct Island {
    pub index: usize,
    pub name: String,
    pub kind: String,
    pub owner: u8,
    pub cap: Option<Cap>,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: IslandPad,
    pub structures: Vec<Structure>,
    /// (sim5, R1) See [`IslandView::locked`].
    pub locked: bool,
}
impl Island {
    fn of(i: &IslandView) -> Island {
        Island {
            index: i.index,
            name: i.name.to_string(),
            kind: i.kind.to_string(),
            owner: i.owner,
            cap: i.cap,
            x: i.x,
            z: i.z,
            r: i.r,
            pad: i.pad,
            locked: i.locked,
            structures: i
                .structures
                .iter()
                .map(|s| Structure {
                    kind: s.kind.to_string(),
                    side: s.side,
                    pos: s.pos,
                    yaw: s.yaw,
                    r: s.r,
                    h: s.h,
                    hp: s.hp,
                    max: s.max,
                    dead: s.dead,
                    building: s.building,
                    rubble: s.rubble,
                    look: s.look,
                    sam: s.sam.map(str::to_string),
                    gun: s.gun,
                    hull: s.hull,
                })
                .collect(),
        }
    }
    /// The view (its structures' list built).
    pub fn view(&self) -> IslandView<'_> {
        IslandView {
            index: self.index,
            name: &self.name,
            kind: &self.kind,
            owner: self.owner,
            cap: self.cap,
            x: self.x,
            z: self.z,
            r: self.r,
            pad: self.pad,
            locked: self.locked,
            structures: self.structures.iter().map(Structure::view).collect(),
        }
    }
}

/// A round of the war in flight: [`RoundView`] owned.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub id: u64,
    pub kind: String,
    pub side: u8,
    pub pos: V3,
    pub vel: V3,
    pub target: Option<Target>,
    /// (scale1) See [`RoundView::ball`].
    pub ball: Option<ngc_air::rounds::Ball>,
    pub age: f64,
    /// (sim5) See [`RoundView::tracer`].
    pub tracer: bool,
}
impl Round {
    fn of(r: &RoundView) -> Round {
        Round {
            id: r.id,
            kind: r.kind.to_string(),
            side: r.side,
            pos: r.pos,
            vel: r.vel,
            target: r.target,
            ball: r.ball,
            age: r.age,
            tracer: r.tracer,
        }
    }
    /// The view.
    pub fn view(&self) -> RoundView<'_> {
        RoundView {
            id: self.id,
            kind: &self.kind,
            side: self.side,
            pos: self.pos,
            vel: self.vel,
            target: self.target,
            ball: self.ball,
            age: self.age,
            tracer: self.tracer,
        }
    }
}
impl Keyed for Round {
    fn key(&self) -> u64 {
        self.id
    }
}

/// How near the listener (m, from the ground war's unit place [`Marine::at`]) a Marine on the rich model has his
/// pose taken into the snapshot ([`Marine::soldier`]): the source draws the full soldier within 140 m of the camera
/// (groundwar.js `renderUnits`, CDX-20261114-033), and 10 m more for the camera's move between the war's step and
/// the program's frame (the snapshot is drawn a step late, the camera is the frame's), so that no man the program
/// draws in full lacks his pose. (The rich model itself is kept within 120 m, 144 m once on: groundsim.js `richLod`.)
pub const POSE_R: f64 = 150.0;

/// A Marine of the ground war: [`MarineView`] owned (his body, the AI's intent, the rich model's pose cloned), and
/// the rest of what a program draws him from (CDX-20261114-032: the carried override, the rich and cheap branches, the
/// LAW, the throw, the care look).
#[derive(Clone, Debug, PartialEq)]
pub struct Marine {
    pub id: u64,
    pub side: u8,
    pub squad: Option<String>,
    pub role: String,
    pub alive: bool,
    pub able: bool,
    pub evac: bool,
    pub body: MarBody,
    pub ai: Option<MarAi>,
    pub rich: Option<RichView>,
    /// The rich model's pose, taken on the war's thread after the step ([`Sim::marine_rich`] is a borrow that cannot
    /// cross threads): for a man on the rich model (`rich_on`), alive and able or walking wounded (`crawl.walk`), within
    /// [`POSE_R`] of the listener. None for every other man (the program poses him from `body` and `ai`).
    pub soldier: Option<Soldier>,
    /// The ground war's unit place (`u.x, u.y, u.z`): the centre of the source's tests, shown within 520 m of the
    /// camera, the full soldier within 140 m (he is drawn at `body`'s place, or the carrier's).
    pub at: [f64; 3],
    /// `u.mar.seed`: his figure's build (the camo, the full soldier's seed + 1).
    pub seed: f64,
    /// `u.mar.richOn`: on the rich model now (the rich branch's first test; a man may keep a model he is not on).
    pub rich_on: bool,
    /// `u.mar.laws`: LAWs left (the LAW drawn: `ai.fire == "law"` and laws > 0).
    pub laws: f64,
    /// `u.mar.thr`: a grenade throw in progress (the care look's throwing hands).
    pub thr: Option<Thr>,
    /// `u.cas`: the casualty record the ground war sees (`carry`: the id of the man carrying him).
    pub cas: Option<Cas>,
    /// `u.crawl`: crawling to cover (`walk`: walking wounded, posed as able).
    pub crawl: Option<Crawl>,
    /// `u.firedT`: seconds since he last fired (the cheap branch's ADS: firing and under 1.5 s).
    pub fired_t: f64,
    /// His place in the ground war's list of units (`GS.units`), shared with [`Machine::order`]: the order the
    /// source tests a round against them in (the first of equal hits is the nearest).
    pub order: usize,
    /// His body as the ground war tests a round against it (marine.js `M.segHit` / `partAt`: ngc-infantry's
    /// `HitVolume`, CDX-20261114-040), taken from `body` on the war's thread for every man (the stance clock kept as
    /// it is, NaN included). [`Snapshot::ground_hits`] tests a segment against every unit; `volume.hit(a, b, pad)`
    /// gives the point and the body part too.
    pub volume: HitVolume,
}

/// The rich Marine's pose for a program (ngc-infantry's `RichMarine::pose_source`, CDX-20261114-037): the soldier's
/// pose with the rifleman's weapon pose applied (`source.pose`, the poser's keys) and the carrier's draw key
/// (`source.weapon`). Owned and `Send`; the program overlays `down`, the care look and the LAW intent on a clone of
/// `source.pose` (CDX-20261114-032, the rich branch).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Soldier {
    pub source: PoseSource,
}
impl Marine {
    fn of(m: &MarineView, u: &GsUnit, order: usize, ear: [f64; 3]) -> Marine {
        let p = u.mar();
        let at = [u.x, u.y, u.z];
        let walk = p.crawl.is_some_and(|c| c.walk);
        let soldier = if p.rich_on
            && m.body.alive
            && (m.body.able || walk)
            && hypot3(at[0] - ear[0], at[1] - ear[1], at[2] - ear[2]) < POSE_R
        {
            p.rich.as_ref().and_then(|r| r.infantry()).map(|r| Soldier { source: r.pose_source() })
        } else {
            None
        };
        Marine {
            id: m.id,
            side: m.side,
            squad: m.squad.map(str::to_string),
            role: m.role.to_string(),
            alive: m.alive,
            able: m.able,
            evac: m.evac,
            body: m.body.clone(),
            ai: m.ai.cloned(),
            rich: m.rich.cloned(),
            soldier,
            at,
            seed: p.seed,
            rich_on: p.rich_on,
            laws: p.laws,
            thr: p.thr.clone(),
            cas: p.cas.clone(),
            crawl: p.crawl,
            fired_t: u.fired_t,
            order,
            volume: {
                let b = m.body;
                HitVolume::new([b.x, b.y, b.z], b.yaw, &b.stance_from, &b.stance_to, b.stance_t, b.able)
            },
        }
    }
    /// The view.
    pub fn view(&self) -> MarineView<'_> {
        MarineView {
            id: self.id,
            side: self.side,
            squad: self.squad.as_deref(),
            role: &self.role,
            alive: self.alive,
            able: self.able,
            evac: self.evac,
            body: &self.body,
            ai: self.ai.as_ref(),
            rich: self.rich.as_ref(),
        }
    }
}
impl Keyed for Marine {
    fn key(&self) -> u64 {
        self.id
    }
}

/// A machine's moving parts: [`MachineParts`] owned.
#[derive(Clone, Debug)]
pub enum Parts {
    Strider(Box<Strider>),
    Hover(Box<HoverTank>),
    Mbt { pos: V3, yaw: f64, pitch: f64, roll: f64, turret_yaw: f64, gun_pitch: f64, wheel_spin: [f64; 2] },
}

/// A RUNAWAY machine of the ground war: [`MachineView`] owned.
#[derive(Clone, Debug)]
pub struct Machine {
    pub id: u64,
    pub side: u8,
    pub kind: &'static str,
    pub alive: bool,
    pub pos: V3,
    pub yaw: f64,
    pub hp: f64,
    pub parts: Parts,
    /// (sim5) [`MachineView::mbt_type`], [`MachineView::weapon`]
    pub mbt_type: Option<&'static str>,
    pub weapon: &'static str,
    /// Its body as the ground war tests a round against it (`unitT`; [`HitShape::seg_t`] answers as it does).
    pub shape: HitShape,
    /// Its place in the ground war's list of units (see [`Marine::order`]).
    pub order: usize,
}
impl Machine {
    fn of(m: &MachineView, shape: HitShape, order: usize) -> Machine {
        let parts = match m.parts {
            MachineParts::Strider(s) => Parts::Strider(Box::new(s.clone())),
            MachineParts::Hover(h) => Parts::Hover(Box::new(h.clone())),
            MachineParts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin } => {
                Parts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin }
            }
        };
        Machine {
            id: m.id,
            side: m.side,
            kind: m.kind,
            alive: m.alive,
            pos: m.pos,
            yaw: m.yaw,
            hp: m.hp,
            parts,
            mbt_type: m.mbt_type,
            weapon: m.weapon,
            shape,
            order,
        }
    }
    /// The view.
    pub fn view(&self) -> MachineView<'_> {
        let parts = match &self.parts {
            Parts::Strider(s) => MachineParts::Strider(s),
            Parts::Hover(h) => MachineParts::Hover(h),
            &Parts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin } => {
                MachineParts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin }
            }
        };
        MachineView {
            id: self.id,
            side: self.side,
            kind: self.kind,
            alive: self.alive,
            pos: self.pos,
            yaw: self.yaw,
            hp: self.hp,
            parts,
            mbt_type: self.mbt_type,
            weapon: self.weapon,
        }
    }
}
impl Keyed for Machine {
    fn key(&self) -> u64 {
        self.id
    }
}

/// A figure of a squad of the people's pool, as a program draws it (squad.js `F`: the parts of
/// [`ngc_war::squad::Fig`] that are not the walk's bookkeeping).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// Place and heading (world frame).
    pub pos: V3,
    pub yaw: f64,
    /// `F.st`
    pub st: FigSt,
    /// The pose the JS gives the figure (`F.f.pose(state, phase)`).
    pub pose: (&'static str, f64),
    pub scale: f64,
    pub visible: bool,
    /// Taken by the ground war (draw the [`Marine`] instead).
    pub gw: bool,
}

/// A squad of the people's pool: [`SquadView`] owned.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub id: u64,
    pub side: u8,
    pub machine: bool,
    pub state: String,
    pub figs: Vec<Figure>,
}
impl Keyed for Squad {
    fn key(&self) -> u64 {
        self.id
    }
}

/// A deck crew round a transport: [`DeckCrewView`] owned.
#[derive(Clone, Debug, PartialEq)]
pub struct DeckCrew {
    pub crew: u64,
    pub transport: Option<u64>,
    pub frame: Option<DeckFrame>,
    pub jerseys: Vec<&'static str>,
    pub skin: Vec<f64>,
    pub poses: Vec<ngc_naval::deckcrew::Pose>,
}
impl DeckCrew {
    /// The view.
    pub fn view(&self) -> DeckCrewView<'_> {
        DeckCrewView {
            crew: self.crew,
            transport: self.transport,
            frame: self.frame,
            jerseys: self.jerseys.clone(),
            skin: &self.skin,
            poses: &self.poses,
        }
    }
}
impl Keyed for DeckCrew {
    fn key(&self) -> u64 {
        self.crew
    }
}

/// What the war aims at the player: [`crate::Threats`] owned.
#[derive(Clone, Debug, Default)]
pub struct Threats {
    pub missiles: Vec<Round>,
    pub sams: Vec<SamView>,
    pub trackers: Vec<Tracker>,
    pub hunters: Vec<u64>,
    pub rwr: ngc_war::defence::cm::Rwr,
    pub rwr_threats: Vec<ngc_war::defence::cm::Threat>,
}

/// A ship's pose on the sea at a time (the fields of the program's `jetworld::ShipMotion`): her place (`u.p`) and
/// heading, the sea's motion of the hull (ngc-naval `Att`: heave, pitch, roll and their rates), her velocity and
/// turn rate, her sinking.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipPose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub v_heave: f64,
    pub v_pitch: f64,
    pub v_roll: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub w: f64,
    pub sinking: Option<f64>,
}
impl ShipPose {
    /// ngc-naval `seamotion::ship_point_y`: the world height of a point of the hull (ship frame: x starboard, y up
    /// from the waterline, z aft).
    pub fn point_y(&self, lx: f64, ly: f64, lz: f64) -> f64 {
        seamotion::ship_point_y(self.y, self.heave, self.pitch, self.roll, lx, ly, lz)
    }
    /// ngc-naval `seamotion::ship_point_vy` plus her own vertical speed: that point's vertical velocity.
    pub fn point_vy(&self, lx: f64, ly: f64, lz: f64) -> f64 {
        self.vy + seamotion::ship_point_vy(self.v_heave, self.pitch, self.roll, self.v_pitch, self.v_roll, lx, ly, lz)
    }
    /// navy.js `toWorld(u, lx, lz)`: a point of the ship's frame in the world (x, z).
    pub fn to_world(&self, lx: f64, lz: f64) -> [f64; 2] {
        let (c, s) = (ngc_core::jsmath::cos(self.yaw), ngc_core::jsmath::sin(self.yaw));
        [self.x + lx * c + lz * s, self.z - lx * s + lz * c]
    }
}

/// A ship's motion as of a step, with what it takes to carry it on to any later time by the war's own formula:
/// ngc-naval's `seamotion::advance_sea` (the sea's clock) and `ShipMotion::step` at her place carried on along her
/// velocity and turn (what `Navy::sail_ship` does each step: `mo.step(sea, dt, speed, yaw, w, (x, z))`), then
/// `Navy::sail_ship`'s list and trim on top; her helm's last change of turn and speed is carried on. Over the step after it this is the war's next pose to well under a
/// millimetre (her helm's change of speed and turn within the step is all it does not know); see
/// tests/thread.rs `deck_to_a_millimetre`.
#[derive(Clone, Debug)]
pub struct DeckMotion {
    pub id: u64,
    /// The war's time of this pose.
    pub time: f64,
    /// Her pose then (exactly the war's).
    pub pose: ShipPose,
    /// Speed through the water (`u.speed`) and the deck's height (`dims.DECK`) in her frame.
    pub speed: f64,
    pub deck: f64,
    /// Her helm's last step: the change of her turn rate (rad/s²) and of her speed (m/s²) over it, carried on (a
    /// turn's onset and a slowing for a sharp turn are what a constant turn and speed would miss).
    pub acc_w: f64,
    pub acc_speed: f64,
    /// The seaway's model of her (`ship.mo`) and the sea (`W.sea`), as of `time`; None when she does not ride the
    /// sea (the SKY CARRIER flying: her pose then moves only along her velocity and turn).
    sea: Option<(ShipMotion, Sea)>,
}
impl DeckMotion {
    /// Ship `id`'s motion now (None: no such ship).
    pub fn of(sim: &Sim, id: u64) -> Option<DeckMotion> {
        let u = sim.war().unit(id)?;
        let navy = sim.navy();
        let s = navy.ship(id)?;
        let a = s.att;
        let pose = ShipPose {
            x: u.p.x,
            y: u.p.y,
            z: u.p.z,
            yaw: u.yaw,
            heave: a.heave,
            pitch: a.pitch,
            roll: a.roll,
            v_heave: a.v_heave,
            v_pitch: a.v_pitch,
            v_roll: a.v_roll,
            vx: u.v.x,
            vy: u.v.y,
            vz: u.v.z,
            w: s.w,
            sinking: u.sinking,
        };
        let flying = u.sky.as_ref().is_some_and(|k| k.up || k.falling);
        let (acc_w, acc_speed) = match sim.deck_before {
            Some((pid, t0, w0, s0)) if pid == id && sim.time() > t0 => {
                let h = sim.time() - t0;
                ((s.w - w0) / h, (s.speed - s0) / h)
            }
            _ => (0.0, 0.0),
        };
        Some(DeckMotion {
            id,
            time: sim.time(),
            pose,
            speed: s.speed,
            deck: s.parts.dims.DECK,
            acc_w,
            acc_speed,
            sea: (!flying).then(|| (s.mo.clone(), navy.sea.clone())),
        })
    }
    /// Her pose at war time `t` (`t` >= [`DeckMotion::time`]; a `t` before it gives the pose of `time`): the sea's
    /// clock run on by `t - time`, her place along her velocity and her heading along her turn, the seaway's motion
    /// computed there (`ShipMotion::step`), the list and trim the step put on top of it kept.
    pub fn at(&self, t: f64) -> ShipPose {
        let tau = t - self.time;
        if tau.is_nan() || tau <= 0.0 {
            return self.pose;
        }
        let p = &self.pose;
        // (Navy::sail_ship: `ship.w` and `ship.speed` change first, then the heading by the new rate, the velocity
        // along the new heading, the place by the new velocity)
        let w = p.w + self.acc_w * tau;
        let speed = self.speed + self.acc_speed * tau;
        let yaw = p.yaw + w * tau;
        let vx = p.vx + (-sin(yaw) * speed - -sin(p.yaw) * self.speed);
        let vz = p.vz + (-cos(yaw) * speed - -cos(p.yaw) * self.speed);
        let mut out = ShipPose { x: p.x + vx * tau, y: p.y + p.vy * tau, z: p.z + vz * tau, yaw, vx, vz, w, ..*p };
        if let Some((mo, sea)) = &self.sea {
            // (what the step put on the seaway's motion: a flooding ship's list and trim, a sinking one's)
            let (d_pitch, d_roll) = (p.pitch - mo.pitch, p.roll - mo.roll);
            let mut sea = sea.clone();
            seamotion::advance_sea(&mut sea, tau);
            let mut mo = mo.clone();
            mo.step(&sea, tau, speed, out.yaw, w, Some((out.x, out.z)));
            out.heave = mo.heave;
            out.v_heave = mo.v_heave;
            out.pitch = mo.pitch + d_pitch;
            out.v_pitch = mo.v_pitch;
            out.roll = mo.roll + d_roll;
            out.v_roll = mo.v_roll;
        }
        out
    }
    /// The height of her flight deck (`dims.DECK`) at a point of her frame (x starboard, z aft) at war time `t`
    /// (war.js `deckAt`).
    pub fn deck_y(&self, t: f64, lx: f64, lz: f64) -> f64 {
        self.at(t).point_y(lx, self.deck, lz)
    }
}

/// The events and the feed of the steps since the last frame (each reaches the program once).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    /// The steps they come from: `first..=last` (`first > last`: none).
    pub first: u64,
    pub last: u64,
    /// The war's shots, impacts, blasts, hits, destructions, in order.
    pub war: Vec<WarFx>,
    /// The ground war's events ([`GroundEvent`] reads them).
    pub ground: Vec<SbEvent>,
    pub lost: Vec<UnitLost>,
    pub hurt: Vec<PlayerHurt>,
    pub feed: Vec<FeedLine>,
    /// The deck's news for the player's jets.
    pub deck_news: Vec<PlayerDeckNews>,
}
impl Batch {
    pub fn is_empty(&self) -> bool {
        self.war.is_empty()
            && self.ground.is_empty()
            && self.lost.is_empty()
            && self.hurt.is_empty()
            && self.feed.is_empty()
            && self.deck_news.is_empty()
    }
    /// Appends a later batch.
    pub fn append(&mut self, mut b: Batch) {
        if b.first > b.last {
            return;
        }
        if self.first > self.last {
            self.first = b.first;
        }
        self.last = b.last;
        self.war.append(&mut b.war);
        self.ground.append(&mut b.ground);
        self.lost.append(&mut b.lost);
        self.hurt.append(&mut b.hurt);
        self.feed.append(&mut b.feed);
        self.deck_news.append(&mut b.deck_news);
    }
    /// None yet.
    pub fn none() -> Batch {
        Batch { first: 1, last: 0, ..Default::default() }
    }
}

/// The war as of one step, owned: every view a program draws from.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// Steps taken and the war's time after the last of them.
    pub steps: u64,
    pub time: f64,
    /// The fixed step (s of war).
    pub dt: f64,
    /// When this war time was due on the war's clock (the wall instant `time` stands for), and the clock's rate (s of
    /// war a second of wall time; 0 when the war does not run against the wall clock).
    pub due: Instant,
    pub rate: f64,
    pub over: Option<(String, String)>,
    pub peace: bool,
    /// The stores: side 1, side 2.
    pub stores: [Store; 2],
    pub dice_drawn: u64,
    pub units: Vec<Unit>,
    pub ships: Vec<Ship>,
    pub rotary: Vec<Rotary>,
    pub aircraft: Vec<Air>,
    pub islands: Vec<Island>,
    pub rounds: Vec<Round>,
    pub sams: Vec<SamView>,
    pub ground_rounds: Vec<GroundRoundView>,
    pub marines: Vec<Marine>,
    pub machines: Vec<Machine>,
    pub squads: Vec<Squad>,
    pub deck_crews: Vec<DeckCrew>,
    pub threats: Threats,
    /// The player's jets in the ALBATROSS's queue ([`Sim::deck_jet`] for each handle he has in it).
    pub deck_jets: Vec<(u64, DeckJetView)>,
    /// The ALBATROSS's motion (`W.carrier`), to place her at any frame time.
    pub albatross: Option<DeckMotion>,
    /// The listener as of the step ([`Sim::set_ear`]): what [`Marine::soldier`]'s gate measured from.
    pub ear: [f64; 3],
    /// What the last [`Sim::set_visibility`] left.
    pub visibility: std::sync::Arc<crate::Visibility>,
    /// (sim5) The kill table at the step ([`crate::Sim::kills`]; shared, copied only when a loss is added).
    pub kills: std::sync::Arc<crate::kills::KillTable>,
    /// (sim5) What [`Snapshot::hit_test`] tests against: the war's targets at the step (war.js `hitTest`'s).
    pub targets: Vec<HitTarget>,
}

/// (sim5) One of the war's targets as `hitTest` (war.js) tests a point against it, in its order: the units of
/// `W.units` not dead, dying, gone or out of the hit tests, then the islands' structures not dead and not neutral.
#[derive(Clone, Debug, PartialEq)]
pub struct HitTarget {
    /// What a hit on it is ([`ngc_war::tick::HitT::Unit`] or [`ngc_war::tick::HitT::Struct`]; a ship's gun mount answers
    /// [`ngc_war::tick::HitT::Gun`]).
    pub t: ngc_war::tick::HitT,
    pub side: u8,
    pub body: HitBody,
}
/// [`HitTarget`]'s shape.
#[derive(Clone, Debug, PartialEq)]
pub enum HitBody {
    /// An aircraft or a ground unit: a sphere of radius `r` (`u.r`).
    Sphere { p: Vector3, r: f64 },
    /// A ship (`u.dims`): its gun mounts first (spheres of 2.4 m), then its hull as a box turned by `yaw`, then a
    /// carrier's island (`tower`: across, along, height; None, a builder's own dims). `sinking`: never hit.
    Ship {
        p: Vector3,
        yaw: f64,
        w: f64,
        l: f64,
        deck: f64,
        sinking: bool,
        carrier: bool,
        tower: Option<[f64; 3]>,
        guns: Vec<(Vector3, bool)>,
    },
    /// A structure: a cylinder (`s.r`, from `s.y - 1` to `s.y + 2 s.h`).
    Struct { x: f64, y: f64, z: f64, r: f64, h: f64 },
}
impl HitTarget {
    /// The war's targets at the step, in `hitTest`'s order.
    pub fn table(w: &ngc_war::war::War) -> Vec<HitTarget> {
        use ngc_war::tick::HitT;
        let mut out = Vec::new();
        for u in &w.units {
            if u.dead || u.dying || u.gone || u.no_hit {
                continue;
            }
            let body = if u.dims {
                HitBody::Ship {
                    p: u.p,
                    yaw: u.yaw,
                    w: u.dims_w,
                    l: u.dims_l,
                    deck: u.dims_deck,
                    sinking: u.sinking.is_some(),
                    carrier: u.ty == "carrier",
                    tower: u.tower,
                    guns: u.guns.iter().map(|g| (g.pos, g.dead)).collect(),
                }
            } else {
                HitBody::Sphere { p: u.p, r: u.r }
            };
            out.push(HitTarget { t: HitT::Unit(u.id), side: u.side, body });
        }
        for (ii, isl) in w.islands.iter().enumerate() {
            for (k, s) in isl.structs.iter().enumerate() {
                if s.dead || s.side == 0 {
                    continue;
                }
                let body = HitBody::Struct { x: s.x, y: s.y, z: s.z, r: s.r, h: s.h };
                out.push(HitTarget { t: HitT::Struct(ii, k), side: s.side, body });
            }
        }
        out
    }
    /// war.js `hitTest`'s test of one target (the same arithmetic in the same order as ngc-war's `War::hit_test`).
    pub fn hit(&self, x: f64, y: f64, z: f64, rad: f64) -> Option<ngc_war::tick::HitT> {
        use ngc_war::tick::HitT;
        let v = Vector3::new(x, y, z);
        match &self.body {
            HitBody::Sphere { p, r } => (p.distance_to_squared(v) < pow(r + rad, 2.0)).then_some(self.t),
            HitBody::Ship { p, yaw, w, l, deck, sinking, carrier, tower, guns } => {
                if (x - p.x).abs() > 70.0 || (z - p.z).abs() > 70.0 || *sinking {
                    return None;
                }
                let HitT::Unit(id) = self.t else { return None };
                for (k, (g, dead)) in guns.iter().enumerate() {
                    if !dead && g.distance_to_squared(v) < pow(2.4 + rad, 2.0) {
                        return Some(HitT::Gun(id, k));
                    }
                }
                // (`toLocal`)
                let dx = x - p.x;
                let dz = z - p.z;
                let c = cos(*yaw);
                let s = sin(*yaw);
                let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
                if lx.abs() < w / 2.0 + rad && lz.abs() < l / 2.0 + rad && y < deck + 3.0 + p.y + rad && y > -3.0 {
                    return Some(self.t);
                }
                if *carrier {
                    let [tx, tz, th] = tower.unwrap_or([f64::NAN; 3]);
                    if (lx - tx).abs() < 3.0 + rad && (lz - tz).abs() < 9.0 + rad && y < deck + th + rad {
                        return Some(self.t);
                    }
                }
                None
            }
            HitBody::Struct { x: sx, y: sy, z: sz, r, h } => {
                let dx = x - sx;
                let dz = z - sz;
                if dx * dx + dz * dz > pow(r + rad, 2.0) {
                    return None;
                }
                (y > sy - 1.0 && y < sy + h * 2.0 + rad).then_some(self.t)
            }
        }
    }
}

impl Snapshot {
    /// The war as it stands (`dt` the step it is stepped by, `due` and `rate` the clock's: see the fields).
    pub fn take(sim: &Sim, dt: f64, due: Instant, rate: f64) -> Snapshot {
        let th = sim.threats();
        let threats = Threats {
            missiles: th.missiles.iter().map(Round::of).collect(),
            sams: th.sams,
            trackers: th.trackers,
            hunters: th.hunters,
            rwr: th.rwr.clone(),
            rwr_threats: th.rwr_threats.to_vec(),
        };
        let squads = sim
            .squads()
            .iter()
            .map(|q| Squad {
                id: q.id,
                side: q.side,
                machine: q.machine,
                state: q.state.to_string(),
                figs: q
                    .figs
                    .iter()
                    .map(|f| Figure {
                        pos: [f.x, f.y, f.z],
                        yaw: f.yaw,
                        st: f.st,
                        pose: f.pose,
                        scale: f.scale,
                        visible: f.visible,
                        gw: f.gw,
                    })
                    .collect(),
            })
            .collect();
        Snapshot {
            steps: sim.steps(),
            time: sim.time(),
            dt,
            due,
            rate,
            over: sim.over().map(|(a, b)| (a.to_string(), b.to_string())),
            peace: sim.peace,
            stores: [sim.store(1).clone(), sim.store(2).clone()],
            dice_drawn: sim.dice_drawn(),
            units: sim.units().map(|u| Unit::of(&u)).collect(),
            ships: sim.ships().map(|s| Ship::of(&s)).collect(),
            rotary: sim.rotary().map(|r| Rotary::of(&r)).collect(),
            aircraft: sim.aircraft().map(|a| Air::of(&a)).collect(),
            islands: sim.islands().map(|i| Island::of(&i)).collect(),
            rounds: sim.rounds().map(|r| Round::of(&r)).collect(),
            sams: sim.sams().collect(),
            ground_rounds: sim.ground_rounds().collect(),
            marines: {
                // (the same men in the same order as `Sim::marines`: the ground war's units with a Marine's part)
                let ear = sim.host.ear;
                let units = sim.ground_war().sim.units.iter().enumerate().filter(|(_, u)| u.mar.is_some());
                sim.marines().zip(units).map(|(m, (k, u))| Marine::of(&m, u, k, ear)).collect()
            },
            ear: sim.host.ear,
            machines: {
                // (the same machines in the same order as `Sim::machines`: the ground war's units with a machine)
                let gs = &sim.ground_war().sim;
                let units = gs.units.iter().enumerate().filter(|(_, u)| u.rw.is_some());
                sim.machines().zip(units).map(|(m, (k, _))| Machine::of(&m, gs.hit_shape(k).unwrap(), k)).collect()
            },
            squads,
            deck_crews: sim
                .deck_crews()
                .map(|c| DeckCrew {
                    crew: c.crew,
                    transport: c.transport,
                    frame: c.frame,
                    jerseys: c.jerseys,
                    skin: c.skin.to_vec(),
                    poses: c.poses.to_vec(),
                })
                .collect(),
            threats,
            deck_jets: sim.player_jets().filter_map(|j| Some((j, sim.deck_jet(j)?))).collect(),
            albatross: sim.war().carrier.and_then(|c| DeckMotion::of(sim, c)),
            visibility: sim.host.vis.clone(),
            targets: HitTarget::table(sim.war()),
            kills: sim.kills_arc(),
        }
    }
    /// (sim5) war.js `hitTest(x, y, z, side, rad)` on the snapshot: what of the other side than `side` is at the
    /// point (a ship's gun mount, its hull, a carrier's island; an aircraft or a unit as a sphere; a structure as a
    /// cylinder), the first in the war's order: [`crate::Sim::hit_test`]'s answer at the snapshot's step
    /// (tests/hits.rs), in the program's own frame. A vehicle's gunnery (vehicleguns.js, armorgunnery.js: a round's
    /// path walked in steps, each tested) runs on it and hands a hit to the war with
    /// [`crate::thread::WarThread::damage`] (and a burst with [`crate::thread::WarThread::blast`]), which the war
    /// applies before its next step. The player is not a target here (`HitT::Player` comes from the war's own rounds).
    pub fn hit_test(&self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<ngc_war::tick::HitT> {
        self.targets.iter().filter(|t| t.side != side).find_map(|t| t.hit(x, y, z, rad))
    }
    /// A unit by id.
    pub fn unit(&self, id: u64) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }
    /// [`Sim::ground_hits`] on the snapshot (marine.js 107-112, the Marine on foot's rifle against the ground war:
    /// `GS.unitT` over `GS.units`): every ground war unit the segment a -> b enters, `(id, t, marine)`, in the ground
    /// war's order, with the source's filter (the dead but for a strider, the Marines taken away by a casevac) and
    /// broad phase (more than the segment's length + 8 m off in x or z); a Marine by his [`Marine::volume`], a machine
    /// by its [`Machine::shape`], pad 0. The same answer as the war's at the snapshot's step (tests/hits.rs), in the
    /// program's frame: the war's damage still goes through [`crate::thread::WarThread::hit_ground_unit`].
    pub fn ground_hits(&self, a: V3, b: V3) -> Vec<(u64, f64, bool)> {
        let l = hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let far = |p: V3| (p[0] - a[0]).abs() > l + 8.0 || (p[2] - a[2]).abs() > l + 8.0;
        let mut out: Vec<(usize, u64, f64, bool)> = Vec::new();
        for m in &self.marines {
            if !m.alive || m.evac || far(m.at) {
                continue;
            }
            let t = m.volume.seg_hit(a, b, 0.0);
            if t >= 0.0 {
                out.push((m.order, m.id, t, true));
            }
        }
        for m in &self.machines {
            if (!m.alive && m.kind != "strider") || far(m.pos) {
                continue;
            }
            let t = m.shape.seg_t(a, b, 0.0);
            if t >= 0.0 {
                out.push((m.order, m.id, t, false));
            }
        }
        out.sort_by_key(|h| h.0);
        out.into_iter().map(|(_, id, t, mar)| (id, t, mar)).collect()
    }
}
