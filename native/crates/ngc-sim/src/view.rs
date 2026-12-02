//! What a program reads back from the war to draw and play it: plain numbers (`[f64; 3]` places in metres, world
//! frame: right-handed, Y up, -Z north at yaw 0; quaternions as `[x, y, z, w]`, three.js's order), the war's own
//! records where they are already plain (`&MarBody`, `&Strider`, `&Fig`, ...). No engine type, no JSON.
//!
//! Every view is built on demand from the war's state by [`crate::Sim`]'s accessors and borrows the sim: read them
//! between two steps.
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use ngc_war::groundwar::groundsim::{MarAi, MarBody, RichView};
use ngc_war::runaway::hovertank::HoverTank;
use ngc_war::runaway::strider::Strider;
use ngc_war::squad::Fig;
use ngc_war::war::{Cap, IslandPad, Look, Sky, Target, Turret};

/// A place or a vector (metres, metres a second), world frame.
pub type V3 = [f64; 3];
/// A rotation as a unit quaternion `[x, y, z, w]` (three.js's order).
pub type Quat = [f64; 4];

pub(crate) fn v3(v: Vector3) -> V3 {
    [v.x, v.y, v.z]
}
pub(crate) fn quat(q: Quaternion) -> Quat {
    [q.x, q.y, q.z, q.w]
}
/// The rotation of a heading alone (`rotation.y = yaw`).
pub(crate) fn yaw_quat(yaw: f64) -> Quat {
    quat(Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::XYZ)))
}
/// `rotation.set(x, y, z, 'YXZ')`.
pub(crate) fn yxz_quat(x: f64, y: f64, z: f64) -> Quat {
    quat(Quaternion::from_euler(Euler::new(x, y, z, Order::YXZ)))
}

/// Who flies or sails a unit of `W.units` (which part of the war holds the rest of it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitClass {
    /// A ship (`u.dims`): see [`ShipView`].
    Ship,
    /// A helicopter or tilt-rotor of the rotary module (CH-46, MV-22, the RUNAWAY's WASP): see [`RotaryView`].
    Rotary,
    /// A squad of the rotary module on the ground (`u.squad`): its men are a squad of [`SquadView`].
    RotarySquad,
    /// A fixed-wing aircraft or drone of the air war (escort, SHRIKE, REAPER, SHAHED, the strike Hornets): see
    /// [`AirView`].
    Air,
    /// A squad proxy of the ground war (`u.ground`): not drawn (its men are [`MarineView`]s).
    GroundProxy,
    /// One of war.js's own units (none in a war of the ported domains; kept for completeness).
    War,
}

/// The state a program draws a unit in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitState {
    Alive,
    /// On the ground or a deck, at rest.
    Landed,
    /// Landed on a ship's deck (a carrier's spot, the catapult, the arresting wire).
    OnDeck,
    /// Below decks (a helicopter stowed in the hangar): not drawn.
    Stowed,
    /// Hit to death and falling or sinking (`u.dying`, a ship's `sinking`).
    Dying,
    /// Dead (taken out of the war at the end of this step).
    Dead,
}

/// A unit of the war (`W.units`), as every class shares it.
#[derive(Clone, Copy, Debug)]
pub struct UnitView<'a> {
    pub id: u64,
    /// `u.type`: 'carrier', 'battleship', 'freighter', 'escort', 'drone' (the TASK FORCE's Sea Knights), 'transport',
    /// 'gunship', 'squad', 'reaper', 'shrike', 'shahed', 'strike', ...
    pub ty: &'a str,
    /// `u.kind`: the rotary units' airframe ('ch46', 'mv22', 'wasp').
    pub kind: Option<&'a str>,
    /// 1 the TASK FORCE (the player's), 2 the RUNAWAY.
    pub side: u8,
    pub class: UnitClass,
    pub state: UnitState,
    pub pos: V3,
    pub vel: V3,
    /// The model's rotation (a ship's includes its pitch and roll on the sea; a unit with only a heading: that).
    pub att: Quat,
    pub yaw: f64,
    pub hp: f64,
    pub hp_max: f64,
    pub target: Target,
    /// (sim5, the war's third pass) Its hit radius (war.js `u.r`: an aircraft's or a unit's sphere; a ship is hit as
    /// a box: [`ShipView`]'s length, beam and deck, a carrier's `tower`).
    pub r: f64,
}

/// A ship's gun mount or an island's gun: where it is laid (the defence unit's turret and barrels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunAim {
    /// The defence unit's id (`War::defence.units`).
    pub id: u64,
    /// Its type ('ciws', 'flak', 'aaa', 'sa2', 'hawk', ...).
    pub ty: &'static str,
    /// The turret's heading and the barrels' elevation (rad, relative to the mount).
    pub yaw: f64,
    pub pitch: f64,
    /// The barrels' spin (a rotary cannon) and the radar dish's angle.
    pub spin: f64,
    pub radar: f64,
    pub dead: bool,
    /// Fired this frame or holds a target (the muzzle's light, the sound).
    pub engaged: bool,
}

/// A ship's gun mount (`u.guns`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipGunView {
    pub pos: V3,
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    pub aim: Option<GunAim>,
}

/// A ship (`u.dims`) with its motion on the sea (ngc-naval).
#[derive(Clone, Debug)]
pub struct ShipView<'a> {
    pub unit: UnitView<'a>,
    /// The hull's place with its heave (the mesh's position) and its rotation (pitch, yaw, roll 'YXZ').
    pub pose_pos: V3,
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    /// Speed through the water (m/s) and the turn rate (rad/s).
    pub speed: f64,
    pub yaw_rate: f64,
    /// Seconds since she started to sink.
    pub sinking: Option<f64>,
    /// Length, beam, deck height (`u.dims`).
    pub length: f64,
    pub beam: f64,
    pub deck: f64,
    /// (sim5, the war's third pass) A carrier's island as war.js `hitTest` tests it (`D.TOWER_X`, `D.TOWER_Z`,
    /// `D.TOWER_H`: across and along from her centre, its height above the deck); None for the other ships.
    pub tower: Option<[f64; 3]>,
    pub guns: Vec<ShipGunView>,
    /// The LEVIATHAN's railgun turrets.
    pub turrets: &'a [Turret],
    /// The ALBATROSS's sky refit (lift, telescoping, the deploy): present after `W.upgradeCarrier`.
    pub sky: Option<&'a Sky>,
    /// The ALBATROSS's own parts (ngc-naval `Albatross`: the deck-edge lifts' heights, the jet blast deflector `jbd_k`,
    /// the SPS-48 radar's angle `sps48`, the fantail tug, and her deck crew: `crew.poses` in the ship's frame, x
    /// starboard, y up, z aft; they walk only in a program's war, `SimOptions::headless` off, with the listener
    /// within 450 m).
    pub albatross: Option<&'a ngc_naval::albatross::Albatross>,
}

/// A helicopter or tilt-rotor of the rotary module, with its moving parts.
#[derive(Clone, Copy, Debug)]
pub struct RotaryView<'a> {
    pub unit: UnitView<'a>,
    /// The airframe: 'ch46', 'mv22', 'wasp'.
    pub airframe: &'static str,
    /// The rotors' speed (rad/s; spin the blades by it). The WASP's ducted fans: its thrust share instead.
    pub rotor: f64,
    /// The MV-22's nacelles (rad from the horizontal; `nac`) and its wing fold (0 spread .. 1 stowed).
    pub nacelle: Option<f64>,
    pub fold: f64,
    /// The rear ramp (0 up .. 1 down).
    pub ramp: f64,
    pub crashing: bool,
    pub crashed: bool,
    /// The squad it carries (the people's pool: [`SquadView`]).
    pub squad: Option<u64>,
    /// The CH-46's door gun: where it aims and whether it fires; the WASP's gun firing.
    pub gun_aim: Option<V3>,
    pub gun_firing: bool,
    /// The rotors' tip-path tilts (tx, ty), as the models read them: the CH-46's front and aft (`S.rf`, `S.ra`), the
    /// MV-22's right and left (`S.rR`, `S.rL`); zero for the WASP.
    pub tpp: [(f64, f64); 2],
    /// The collective (the CH-46's `S.c.coll`, the MV-22's thrust lever `S.c.tcl`; the models' default 0.3 for the WASP).
    pub coll: f64,
    /// The CH-46's coning (ch46unit.js: `min(0.12, 0.75 max(0, (rf.ct + ra.ct) / 2) / 0.058)`; 0.06, the model's default,
    /// for the others).
    pub cone: f64,
    /// The CH-46's engine 1 gas generator (`S.eng[0].n1`; the model's 0 for the others).
    pub n1: f64,
    /// The CH-46's landing light (ch46unit.js: the AI descending, or in transit within 200 m).
    pub landing_light: bool,
    /// The MV-22's blade pitch at 75 % radius (`S.th75`; None before its first step, and for the others).
    pub th75: Option<f64>,
    /// The MV-22's gear (0 up .. 1 down) and flaps (`S.gear`, `S.flap`; the model's defaults 1 and 0 for the others).
    pub gear: f64,
    pub flap: f64,
    /// The MV-22's controls as its model reads them: elevator `-S.c.lon`, rudder `S.c.ped`, ailerons `S.c.lat` (zero
    /// for the others).
    pub controls: [f64; 3],
    /// The WASP's ducted fans' power share (`S.power / WASP.P_MAX`: what its model spins them by; `rotor` is its
    /// thrust share); the model's default 0.6 for the others.
    pub fan: f64,
    /// The WASP's vane commands (pitch, roll): pitch `S.c.pitch`, which waspfm.js never writes (0: a JS defect
    /// carried), roll the pilot's `P.ctl.lat`.
    pub vanes: (f64, f64),
    /// The WASP's sensor head's aim: its target less its place (world frame), None without a target.
    pub aim: Option<V3>,
    /// The WASP's alertness (0..1): not the war's (waspunit.js keeps it in the model's inputs: towards 1 at 1 a
    /// second while it has a target, back at 0.3 a second without); always 0 here: a program integrates it from
    /// [`RotaryView::aim`].
    pub alert: f64,
    /// The WASP's legs (`clamp(1 - S.agl / 3, 0, 1)`: down near the ground; the model's `gear`).
    pub legs: f64,
}
impl<'a> RotaryView<'a> {
    /// A view of `unit` with every moving part at rest (the models' own defaults).
    pub fn defaults(unit: UnitView<'a>, airframe: &'static str) -> RotaryView<'a> {
        RotaryView {
            unit,
            airframe,
            rotor: 0.0,
            nacelle: None,
            fold: 0.0,
            ramp: 0.0,
            crashing: false,
            crashed: false,
            squad: None,
            gun_aim: None,
            gun_firing: false,
            tpp: [(0.0, 0.0); 2],
            coll: 0.3,
            cone: 0.06,
            n1: 0.0,
            landing_light: false,
            th75: None,
            gear: 1.0,
            flap: 0.0,
            controls: [0.0; 3],
            fan: 0.6,
            vanes: (0.0, 0.0),
            aim: None,
            alert: 0.0,
            legs: 0.0,
        }
    }
}

/// A fixed-wing aircraft (or a SHAHED drone) of the air war, with its moving parts.
#[derive(Clone, Copy, Debug)]
pub struct AirView<'a> {
    pub unit: UnitView<'a>,
    /// `escort` (F-14A), `shrike`, `reaper`, `shahed`, `strike` (F/A-18A).
    pub kind: &'static str,
    /// The callsign (`u.name`).
    pub name: &'a str,
    /// Gear (0 up .. 1 down), the flap's deflection, the hook (0 up .. 1 down), the canopy (0 shut .. 1 open).
    pub gear: f64,
    pub hook: f64,
    pub canopy: f64,
    /// The control surfaces (rad): stabilator, aileron, rudder, flap, leading-edge flap, speed brake.
    pub surf: [f64; 6],
    /// Each engine's spool (`n`, 0..1) and afterburner (0..1).
    pub engines: [(f64, f64); 2],
    pub on_ground: bool,
    /// On the catapult, under a tug's tow, in the arresting wire.
    pub on_cat: bool,
    pub towed: bool,
    pub trapped: bool,
    pub ejected: bool,
    /// A drone (SHAHED) has no pilot and no moving parts.
    pub drone: bool,
    /// The wings' sweep (degrees: the F-14A's 20 to 68, 75 oversweep on deck); 0 for an aircraft without swing
    /// wings.
    pub sweep: f64,
}

/// A structure or gun on an island.
#[derive(Clone, Copy, Debug)]
pub struct StructView<'a> {
    /// 'hq', 'shipyard', 'fuel', 'factory', 'radar', 'aa' (an island gun, or a SAM battery when `sam` is set)
    pub kind: &'a str,
    pub side: u8,
    pub pos: V3,
    pub yaw: f64,
    /// Its size (`userData.r`, `.h`).
    pub r: f64,
    pub h: f64,
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    /// Seconds until a gun is built (0: up).
    pub building: f64,
    /// A flattened structure without its own ruin leaves rubble.
    pub rubble: bool,
    /// A faction structure's look (1980 or RUNAWAY style, intact / damaged / destroyed, how far a RUNAWAY site has
    /// grown).
    pub look: Option<Look>,
    /// A SAM battery's type ('sa2').
    pub sam: Option<&'a str>,
    /// A gun's (or battery's) defence unit: where it is laid.
    pub gun: Option<GunAim>,
    /// (sim5) The shipyard's slipway: how far the LEVIATHAN's hull has grown, as war.js draws it (`ud.hull.scale.y =
    /// Math.max(0.01, W.E.bship / 100)`, the structures' tick: 0.01 to 1, more than 1 never drawn by the JS: `E.bship`
    /// stops at 99 while she is afloat and is spent at 100; the JS stops updating it once the yard is dead). None for
    /// every other structure.
    pub hull: Option<f64>,
}

/// An island of the war.
#[derive(Clone, Debug)]
pub struct IslandView<'a> {
    pub index: usize,
    pub name: &'a str,
    pub kind: &'a str,
    /// 0 neutral, 1 the TASK FORCE, 2 the RUNAWAY.
    pub owner: u8,
    /// Who is taking the pad and how far (s).
    pub cap: Option<Cap>,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: IslandPad,
    pub structures: Vec<StructView<'a>>,
    /// (sim5, R1) Its owner is locked: the war's own capture holds off ([`crate::Sim::set_owner_lock`]).
    pub locked: bool,
}

/// A round of the war in flight (`W.proj`): bullets 'b', cannon 'jb', 'ciws', 'flak', 'rocket', 'bomb', 'shell',
/// 'aam' (an air-to-air missile; `target` while it homes).
#[derive(Clone, Copy, Debug)]
pub struct RoundView<'a> {
    /// The round's identity (`Proj::id`: the `id` of its `WarFx::Shot` and `WarFx::Impact`).
    pub id: u64,
    pub kind: &'a str,
    pub side: u8,
    pub pos: V3,
    pub vel: V3,
    pub target: Option<Target>,
    /// (scale1) The real round it is on `Scale::Real` (None: the source rules) and its age (s since the muzzle; 0
    /// on the source rules): a tracer burns out at `ngc_air::rounds::tracer_time(ball)`.
    pub ball: Option<ngc_air::rounds::Ball>,
    pub age: f64,
    /// (sim5) Drawn as a tracer: on `Scale::Real` one round in a belt's mix (`ngc_air::rounds::is_tracer(ball, id)`:
    /// the M60's and the M2's four ball to one tracer; every round where no mix is read); on the source rules every
    /// round, as the JS draws them. A program draws only these as streaks (the ball rounds still fly and hit).
    pub tracer: bool,
}

/// A surface-to-air missile of the air defence (`W.defence.missiles`).
#[derive(Clone, Copy, Debug)]
pub struct SamView {
    pub ty: &'static str,
    pub side: u8,
    pub pos: V3,
    /// Its heading as a unit vector and its speed (m/s).
    pub dir: V3,
    pub speed: f64,
    pub age: f64,
}

/// A round of the ground war in flight (`GS.proj`).
#[derive(Clone, Copy, Debug)]
pub struct GroundRoundView {
    /// The ammunition ('556', 'm67', 'law', 'gl', the machines' ...).
    pub ammo: &'static str,
    pub side: u8,
    pub pos: V3,
    pub vel: V3,
    /// A grenade (thrown or launched) and a heavy round.
    pub grenade: bool,
    pub big: bool,
}

/// A Marine of the ground war (or a RUNAWAY soldier: side 2 Marines are the machines' infantry when there are any).
#[derive(Clone, Copy, Debug)]
pub struct MarineView<'a> {
    pub id: u64,
    pub side: u8,
    /// `u.squad.id`
    pub squad: Option<&'a str>,
    /// 'rifleman', 'medic', 'gunner', ...
    pub role: &'a str,
    pub alive: bool,
    pub able: bool,
    /// Taken away by a casevac (not drawn once aboard).
    pub evac: bool,
    /// The body (marine.js `M`): place, heading, stance and its blend, gait, wounds by part.
    pub body: &'a MarBody,
    /// The squad AI's intent for him: where he aims, what he fires, his pace and stance.
    pub ai: Option<&'a MarAi>,
    /// A near man on the real rifleman (richmarine.js): his own pose (aim, weapon yaw, gait phase).
    pub rich: Option<&'a RichView>,
}

/// A machine's moving parts.
#[derive(Clone, Copy, Debug)]
pub enum MachineParts<'a> {
    /// The STRIDER: its feet, lean, aim and head (`Strider`).
    Strider(&'a Strider),
    /// The hover tank: attitude (`q`), fans, turret and gun (`HoverTank`).
    Hover(&'a HoverTank),
    /// A seized MBT: the hull's pose on its tracks, the turret and gun, the wheels' spin.
    Mbt { pos: V3, yaw: f64, pitch: f64, roll: f64, turret_yaw: f64, gun_pitch: f64, wheel_spin: [f64; 2] },
}

/// A RUNAWAY machine of the ground war.
#[derive(Clone, Copy, Debug)]
pub struct MachineView<'a> {
    pub id: u64,
    pub side: u8,
    /// 'strider', 'hovertank', 'mbt'
    pub kind: &'static str,
    pub alive: bool,
    pub pos: V3,
    pub yaw: f64,
    pub hp: f64,
    pub parts: MachineParts<'a>,
    /// (sim5) A seized MBT's type (`u.mbtType`: "m1a2" the M1A2 SEPv3, "t90m" the T-90M; None for the others): which
    /// hull, turret and gun to draw (groundwar.js `buildMBT(type)`; the feed's SEIZED M1A2 / T-90M).
    pub mbt_type: Option<&'static str>,
    /// (sim5) The machine's weapon (`u.weaponName`: a STRIDER's "xm7", the seized rifle, or "coil", the coil carbine
    /// of one STRIDER in a squad; "" for the vehicles, whose guns are their own).
    pub weapon: &'static str,
}

/// A squad of the people's pool (squad.js): the troops in a transport, on its ramp, walking off, holding an island.
#[derive(Clone, Copy, Debug)]
pub struct SquadView<'a> {
    pub id: u64,
    pub side: u8,
    /// The RUNAWAY's squads are machines' crews (drawn as such).
    pub machine: bool,
    /// 'aboard', 'stick', 'deploy', 'hold', 'dead', ...
    pub state: &'a str,
    /// Each figure: place, heading, `pose` (state, phase), `scale`, `visible`. A figure with `gw` set is a ground war
    /// Marine now (draw the [`MarineView`] instead).
    pub figs: &'a [Fig],
}

/// The deck spot's frame a rotary deck crew stands in (the transport's spot on its carrier).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckFrame {
    pub pos: V3,
    pub hdg: f64,
}

/// A deck crew round a transport on a carrier's spot (embark.js's LSE and chock-and-chain men, naval/deckcrew.js).
#[derive(Clone, Debug)]
pub struct DeckCrewView<'a> {
    pub crew: u64,
    /// The transport they serve.
    pub transport: Option<u64>,
    /// Where their group stands (embark.js: `crew.group.position` = the deck spot, `rotation.y` = its heading); None
    /// when the spot is gone (the group hidden).
    pub frame: Option<DeckFrame>,
    /// Each person's jersey colour and skin die, in the poses' order.
    pub jerseys: Vec<&'static str>,
    pub skin: &'a [f64],
    /// Each person's pose in the frame (place, heading, lean, arms, legs).
    pub poses: &'a [ngc_naval::deckcrew::Pose],
}

/// A line of the feed (the ticker the player reads).
#[derive(Clone, Debug, PartialEq)]
pub struct FeedLine {
    pub t: f64,
    pub text: String,
    /// 'info', 'good', 'bad', 'warn', ...
    pub kind: String,
}

/// The war hurt the player (main.js `hurtPlayer(a, why, at, dir, kind)`): the program takes it off his health and
/// shakes his view.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerHurt {
    /// How much (0..1 of his health).
    pub amount: f64,
    /// 'HIT', 'MISSILE', 'BLAST', 'FLAK', 'CANNON', ...
    pub why: String,
    /// Where it struck him and from which way (a body part's hit), when the war knows.
    pub at: Option<V3>,
    pub dir: Option<V3>,
    pub kind: Option<String>,
}

/// A unit lost this frame (it started to fall or sink, or was taken out dead).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitLost {
    pub id: u64,
    pub ty: String,
    pub kind: Option<String>,
    pub side: u8,
    pub pos: V3,
    /// (sim5) What it was lost to and by which side: [`crate::kills::KillKey::cause`], `by`.
    pub cause: String,
    pub by: u8,
}

/// What the last step did that a program turns into effects and sounds.
#[derive(Clone, Copy, Debug)]
pub struct Events<'a> {
    /// The war's shots, impacts, blasts, hits and destructions (ngc-war `WarFx`, in the step's order).
    pub war: &'a [ngc_war::war::WarFx],
    /// The ground war's events (`GS.events`: 'shot', 'impact', 'hit', 'kia', 'wia', 'destroyed', 'step', 'thud',
    /// 'arrived', ...): read their fields with [`GroundEvent`].
    pub ground: &'a [ngc_war::runaway::sandbox::SbEvent],
    /// Units lost.
    pub lost: &'a [UnitLost],
    /// What hurt the player.
    pub hurt: &'a [PlayerHurt],
    /// The feed's new lines.
    pub feed: &'a [FeedLine],
}

/// Reading a ground war event's fields.
pub trait GroundEvent {
    /// The event's name ('shot', 'impact', ...).
    fn name(&self) -> &'static str;
    /// A numeric field.
    fn get(&self, key: &str) -> Option<f64>;
    /// A text field ('ammo', 'part', 'kind', 'mbtType').
    fn text(&self, key: &str) -> Option<&str>;
    /// A flag ('unit', 'ground', 'pen', 'dow', ...).
    fn flag(&self, key: &str) -> Option<bool>;
    /// Where it happened (`x`, `y`, `z`; `y` 0 when the event has none).
    fn at(&self) -> Option<V3> {
        Some([self.get("x")?, self.get("y").unwrap_or(0.0), self.get("z")?])
    }
}
impl GroundEvent for ngc_war::runaway::sandbox::SbEvent {
    fn name(&self) -> &'static str {
        self.e
    }
    fn get(&self, key: &str) -> Option<f64> {
        self.num(key)
    }
    fn text(&self, key: &str) -> Option<&str> {
        use ngc_war::runaway::sandbox::Ev;
        self.f.iter().find(|(k, _)| *k == key).and_then(|(_, v)| if let Ev::S(s) = v { Some(s.as_str()) } else { None })
    }
    fn flag(&self, key: &str) -> Option<bool> {
        use ngc_war::runaway::sandbox::Ev;
        self.f.iter().find(|(k, _)| *k == key).and_then(|(_, v)| if let Ev::B(b) = v { Some(*b) } else { None })
    }
}
