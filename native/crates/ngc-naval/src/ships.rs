//! `game/js/ships.js`, the simulation side: the war's ship builders (`buildCarrier`, `buildFreighter`,
//! `buildBattleship`) as the parts the simulation reads: the deck (`localDeck`), the waterline, the reach, the
//! mounts, the ladders, the dimensions and the motion model's name; and the ships' own moving parts (the
//! ALBATROSS's lifts, JBD and tug, the LEVIATHAN's railgun turrets). `CARRIER` and `FAN_POS` (the SKY CARRIER's lift
//! fans) are the old contract numbers. The models (tomcat, drones, gun, structures, rubble) are the model milestone's.

use crate::albatross::{self, Albatross, Dims, Ladder, Mount};
use crate::leviathan::RailTurret;
use crate::{containership, kraken, leviathan};

/// `CARRIER`: the carriers' contract dimensions (the island block's x, z and height in `tower`).
pub const CARRIER: Dims = Dims { L: 120.0, W: 28.0, DECK: 8.0, tower: Some([10.5, 6.0, 17.0]) };
/// `FAN_POS`: the SKY CARRIER's four ducted lift fans on outriggers, [side, z].
pub const FAN_POS: [[f64; 2]; 4] = [[-1.0, -38.0], [1.0, -38.0], [-1.0, 36.0], [1.0, 36.0]];
/// `TEAM`: side colours (hex).
pub const TEAM: [u32; 3] = [0xc8c8bc, 0x33bbff, 0xff3322];

/// Which hull, with its own moving parts.
#[derive(Clone, Debug, PartialEq)]
pub enum Hull {
    Albatross(Box<Albatross>),
    Kraken,
    Leviathan([RailTurret; 3]),
    Container,
}

/// What a naval builder returns, as the simulation reads it (`parts`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShipParts {
    pub hull: Hull,
    /// `m.dims`: the builder's own dimensions (war.js copies them onto the unit).
    pub dims: Dims,
    /// `m.motion`: the ship's row of seamotion.js `SHIPS`.
    pub motion: &'static str,
    pub mounts: Vec<Mount>,
    /// `parts.waterline` (hl, hw) where the builder gives one (the ALBATROSS).
    pub waterline: Option<(f64, f64)>,
    /// `parts.halfW`: how far out the ship reaches (war.js shipAt; `|| dims.W / 2`).
    pub half_w: Option<f64>,
    /// `parts.fx`: wake and funnel smoke factors.
    pub fx: (f64, f64),
    pub bow: [f64; 3],
    pub stern: [f64; 3],
    pub ladders: Vec<Ladder>,
    /// The number of guns (`parts.guns.length`).
    pub guns: usize,
}

impl ShipParts {
    /// `buildCarrier(side)`: the ALBATROSS for side 1 (ships.js passes its `buildTomcat`: the lift Tomcat is parked),
    /// the KRAKEN otherwise.
    pub fn carrier(side: u8) -> ShipParts {
        if side == 1 { ShipParts::albatross(true) } else { ShipParts::kraken() }
    }
    /// `buildAlbatross(1, opts)`; `build_tomcat`: `opts.buildTomcat` given.
    pub fn albatross(build_tomcat: bool) -> ShipParts {
        let mut ladders = albatross::island_ladders().to_vec();
        ladders.push(albatross::stern_ladder());
        ShipParts {
            hull: Hull::Albatross(Box::new(Albatross::new(build_tomcat))),
            dims: albatross::ALB,
            motion: "albatross",
            mounts: albatross::mounts(),
            waterline: Some(albatross::WATERLINE),
            half_w: Some(albatross::HALF_W),
            fx: (1.0, 1.0),
            bow: albatross::BOW,
            stern: albatross::STERN,
            ladders,
            guns: 4,
        }
    }
    /// `buildKraken()`.
    pub fn kraken() -> ShipParts {
        ShipParts {
            hull: Hull::Kraken,
            dims: kraken::KRK,
            motion: "kraken",
            mounts: kraken::mounts(),
            waterline: None,
            half_w: None,
            fx: (1.05, 0.0),
            bow: kraken::BOW,
            stern: kraken::STERN,
            ladders: vec![albatross::stern_ladder()],
            guns: 4,
        }
    }
    /// `buildBattleship()` = `buildLeviathan()`.
    pub fn battleship() -> ShipParts {
        ShipParts {
            hull: Hull::Leviathan(leviathan::turrets()),
            dims: leviathan::LEV,
            motion: "leviathan",
            mounts: leviathan::mounts(),
            waterline: None,
            half_w: None,
            fx: (0.8, 0.0),
            bow: leviathan::BOW,
            stern: leviathan::STERN,
            ladders: Vec::new(),
            guns: 4,
        }
    }
    /// `buildFreighter()` = `buildContainerShip()`.
    pub fn freighter() -> ShipParts {
        ShipParts {
            hull: Hull::Container,
            dims: containership::BOX,
            motion: "container",
            mounts: containership::mounts(),
            waterline: None,
            half_w: None,
            fx: (0.7, 0.0),
            bow: containership::BOW,
            stern: containership::STERN,
            ladders: Vec::new(),
            guns: 1,
        }
    }
    /// war.js makeShip's builder for a type (`carrier` by side, `freighter`, anything else the battleship).
    pub fn for_type(ty: &str, side: u8) -> ShipParts {
        match ty {
            "carrier" => ShipParts::carrier(side),
            "freighter" => ShipParts::freighter(),
            _ => ShipParts::battleship(),
        }
    }

    /// `parts.localDeck(lx, lz)`: the height (ship frame) of what stands there, or -1e9.
    pub fn local_deck(&self, lx: f64, lz: f64) -> f64 {
        match &self.hull {
            Hull::Albatross(a) => a.local_deck(lx, lz),
            Hull::Kraken => kraken::local_deck(lx, lz),
            Hull::Leviathan(_) => leviathan::local_deck(lx, lz),
            Hull::Container => containership::local_deck(lx, lz),
        }
    }
    /// `parts.waterHalf(z)`.
    pub fn water_half(&self, z: f64) -> f64 {
        match &self.hull {
            Hull::Albatross(_) | Hull::Kraken => albatross::water_half(z),
            Hull::Leviathan(_) => leviathan::water_half(z),
            Hull::Container => containership::water_half(z),
        }
    }
    /// `parts.tick(dt, t, dist)`, the simulation of it (war.js tickParts; SIM MODE passes dist 1e9).
    pub fn tick(&mut self, dt: f64, dist: f64, avoid: Option<&crate::deckcrew::Avoid>) {
        match &mut self.hull {
            Hull::Albatross(a) => a.tick(dt, dist, avoid),
            Hull::Leviathan(t) => {
                for t in t.iter_mut() {
                    t.tick(dt);
                }
            }
            Hull::Kraken | Hull::Container => {}
        }
    }
    pub fn albatross_mut(&mut self) -> Option<&mut Albatross> {
        match &mut self.hull {
            Hull::Albatross(a) => Some(a),
            _ => None,
        }
    }
    pub fn albatross_ref(&self) -> Option<&Albatross> {
        match &self.hull {
            Hull::Albatross(a) => Some(a),
            _ => None,
        }
    }
}
