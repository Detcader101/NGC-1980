//! The AI rotorcraft kit (`game/js/units/air/rotary/`): the array-based rigid body ([`rb`]), the blade-element rotor
//! ([`rotor`]), the CH-46E tandem ([`ch46`]), the MV-22B tiltrotor ([`mv22`]) and its pilot ([`tiltpilot`]), the RW-3
//! WASP ducted-fan drone ([`wasp`]) and the AI pilot's hands ([`pilot`]).

pub mod ch46;
pub mod ch46ai;
pub mod ch46damage;
pub mod ch46play;
pub mod embark;
pub mod host;
pub mod mv22;
pub mod mv22ai;
pub mod pilot;
pub mod rb;
pub mod rotor;
pub mod tiltpilot;
pub mod transportai;
pub mod troops;
pub mod unit;
pub mod wasp;
pub mod waspai;
pub mod waspunit;
