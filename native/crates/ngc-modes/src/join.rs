//! A mode joined to the war without touching it: what it decides goes back through the war's own calls for it
//! (ngc-sim's sim5 answers to this crate's requests R1-R7: `set_owner_lock`, `set_objective`, `order_free`,
//! `add_squad`, `end`).
use std::time::Instant;

use ngc_sim::snap::{Batch, Snapshot};
use ngc_sim::thread::{Answer, WarThread};
use ngc_sim::{Order, Sim};

use crate::def::ModeDef;
use crate::intake::{Intake, PlayerAt};
use crate::resolve::ResolveError;
use crate::state::ModeState;

/// What a mode asks of the war. (`non_exhaustive`: a program applies them with [`apply`] / [`apply_thread`] rather
/// than matching them itself; a new kind of command then needs no change of the program.)
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// `Sim::set_owner(island, side, "")`: the island to the zone's holder (the war's consequences follow: the other
    /// side's guns knocked out, the RUNAWAY's AA brought; IRONHOLD to the TASK FORCE ends the war).
    SetOwner { island: usize, side: u8 },
    /// `Sim::set_owner_lock(island, lock)` (sim5 R1): the war's own capture of the island held off while locked (a
    /// mode with [`crate::def::Mirror::Hold`] locks every zone's island at the start).
    Lock { island: usize, lock: bool },
    /// `Sim::set_objective(side, island)` (sim5 R2): the side's commander lands its next party there (or puts it first
    /// to reinforce or fortify while it holds it); None: its own choice. Given at every change of a side's objective
    /// ([`ModeState::objectives`]).
    Objective { side: u8, island: Option<usize> },
    /// `Order::SendDrone(island)` free of the store (`Sim::order_free`, sim5 R7): the TASK FORCE's Sea Knight with 13
    /// Marines.
    SendDrone { island: usize },
    /// `Order::SendEscort(Some(island))` free of the store: an F-14 CAP over it.
    SendEscort { island: usize },
    /// `Sim::add_squad(side, at, men)` (sim5 R6): a squad of the side put down at `at` (the war lands it on the island
    /// nearest the point that is not a cave).
    AddSquad { side: u8, at: [f64; 3], men: u32 },
    /// The match is over (0: a draw): `Sim::end(result, why)` (sim5 R3) with the result as the war says it from the
    /// TASK FORCE's side ([`war_result`]); the war steps no more.
    End { winner: u8, why: String },
}

/// The war's result for a match's winner (the war's results are the TASK FORCE's: `win`, `lose`; a draw `draw`).
pub fn war_result(winner: u8) -> &'static str {
    match winner {
        1 => "win",
        2 => "lose",
        _ => "draw",
    }
}

/// Applies commands to a war held as a [`Sim`] (between two steps). True when one ended the match.
pub fn apply(sim: &mut Sim, cmds: &[Command]) -> bool {
    apply_answers(sim, cmds).0
}

/// [`apply`], with the war's answers to the orders (`SendDrone`, `SendEscort`: the feed's line, "" none) beside the
/// order they answer.
pub fn apply_answers(sim: &mut Sim, cmds: &[Command]) -> (bool, Vec<(Command, String)>) {
    let mut end = false;
    let mut answers = Vec::new();
    for c in cmds {
        match c {
            Command::SetOwner { island, side } => sim.set_owner(*island, *side, ""),
            Command::Lock { island, lock } => sim.set_owner_lock(*island, *lock),
            Command::Objective { side, island } => sim.set_objective(*side, *island),
            Command::SendDrone { island } => answers.push((c.clone(), sim.order_free(Order::SendDrone(*island)))),
            Command::SendEscort { island } => {
                answers.push((c.clone(), sim.order_free(Order::SendEscort(Some(*island)))));
            }
            Command::AddSquad { side, at, men } => drop(sim.add_squad(*side, *at, *men)),
            Command::End { winner, why } => {
                sim.end(war_result(*winner), why);
                end = true;
            }
        }
    }
    (end, answers)
}

/// Applies commands to a threaded war (each a call served before its next step; `End` ends the war: it steps no
/// more). True when one ended the match.
pub fn apply_thread(war: &WarThread, cmds: &[Command]) -> bool {
    apply_thread_answers(war, cmds).0
}

/// [`apply_thread`], with the war's answers to the orders to come (take each with `Answer::try_take` on a later
/// frame: the feed's line, "" none) beside the order they answer.
pub fn apply_thread_answers(war: &WarThread, cmds: &[Command]) -> (bool, Vec<(Command, Answer<String>)>) {
    let mut end = false;
    let mut answers = Vec::new();
    for c in cmds {
        match c {
            Command::SetOwner { island, side } => war.set_owner(*island, *side, ""),
            Command::Lock { island, lock } => war.set_owner_lock(*island, *lock),
            Command::Objective { side, island } => war.set_objective(*side, *island),
            Command::SendDrone { island } => answers.push((c.clone(), war.order_free(Order::SendDrone(*island)))),
            Command::SendEscort { island } => {
                answers.push((c.clone(), war.order_free(Order::SendEscort(Some(*island)))));
            }
            Command::AddSquad { side, at, men } => drop(war.add_squad(*side, *at, *men)),
            Command::End { winner, why } => {
                war.end(war_result(*winner), why);
                end = true;
            }
        }
    }
    (end, answers)
}

/// The events of the last step of a [`Sim`] as a [`Batch`] (what a threaded war's frame carries).
pub fn batch_of(sim: &Sim) -> Batch {
    let e = sim.events();
    Batch {
        first: sim.steps(),
        last: sim.steps(),
        war: e.war.to_vec(),
        ground: e.ground.to_vec(),
        lost: e.lost.to_vec(),
        hurt: e.hurt.to_vec(),
        feed: e.feed.to_vec(),
        deck_news: sim.deck_news().to_vec(),
    }
}

/// The intake of a [`Sim`] after a step (its snapshot, with the war's kill table, and the step's events).
pub fn intake_of_sim(sim: &Sim, dt: f64, player: Option<PlayerAt>) -> Intake {
    let snap = Snapshot::take(sim, dt, Instant::now(), 0.0);
    Intake::from_frame(&snap, &batch_of(sim), player)
}

/// Attaches a mode to a war held as a [`Sim`]: the match starts now (the terrain is the war's own). The first intake
/// carries the war's kill table, so what the war lost before the match is not the match's. Apply the commands with
/// [`apply`]: with [`crate::def::Mirror::Hold`] they lock every zone's island to the war's own capture (R1) and
/// hand the islands to the zones' holders; they give each side its first objective (R2) and the first orders.
pub fn attach_sim(def: ModeDef, sim: &Sim) -> Result<(ModeState, Vec<Command>), ResolveError> {
    let first = intake_of_sim(sim, 0.0, None);
    ModeState::new(def, &first, &|x, z| sim.terrain_h(x, z))
}

/// Attaches a mode to a threaded war: resolved on the war's thread between two steps (its terrain), answered a frame
/// or two later. Apply the commands with [`apply_thread`] (the locks, the owners, the objectives, the first orders:
/// as [`attach_sim`]); step the state on the program's thread from each frame ([`Intake::from_frame`]) and apply
/// each step's commands the same way.
pub fn attach_thread(def: ModeDef, war: &WarThread) -> Answer<Result<(ModeState, Vec<Command>), ResolveError>> {
    war.call(move |sim| attach_sim(def, sim))
}
