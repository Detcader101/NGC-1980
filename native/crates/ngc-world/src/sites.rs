//! The control zone's sites (`ISLANDS` of `game/js/world.js`): named places on the land. Who owns them is game state.

/// The control zone's half side in metres (`world/bound.js`): the war is inside `|x|, |z| <= BOUND`.
pub const BOUND: f64 = 2560.0;
/// The sea bed's height where nothing else says otherwise.
pub const SEA_FLOOR: f64 = -14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
    /// A side's headquarters; has a cave. Taken only through its cave.
    Hq,
    /// Enemy-held cave fortress.
    Fortress,
    /// Oil derricks.
    Fuel,
    /// Materiel.
    Factory,
    /// Long-range sight through the fog of war.
    Radar,
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub id: usize,
    pub name: &'static str,
    pub kind: SiteKind,
    /// The owner at the start: 0 neutral, 1 the Marines, 2 the enemy.
    pub owner: u8,
    pub x: f64,
    pub z: f64,
    /// The war's radius for buildings and guns.
    pub r: f64,
    /// Cave tier (cave sites only).
    pub tier: Option<u8>,
    /// The designed basin height of the site's ground (`SITE_H` of `world/terrain.js`).
    pub basin_h: f64,
}

impl Site {
    /// `I.cave`: headquarters and fortresses have one.
    pub const fn cave(&self) -> bool {
        matches!(self.kind, SiteKind::Hq | SiteKind::Fortress)
    }
}

const fn site(
    id: usize,
    name: &'static str,
    kind: SiteKind,
    owner: u8,
    x: f64,
    z: f64,
    r: f64,
    tier: Option<u8>,
    basin_h: f64,
) -> Site {
    Site { id, name, kind, owner, x, z, r, tier, basin_h }
}

/// `ISLANDS`, in the JS order (the index is the site's id), with `SITE_H` folded in.
pub const ISLANDS: [Site; 17] = [
    site(0, "HOME ISLAND", SiteKind::Hq, 1, -1500.0, 1500.0, 230.0, Some(0), 9.0),
    site(1, "IRONHOLD", SiteKind::Hq, 2, 1690.0, -1450.0, 250.0, Some(4), 10.0),
    site(2, "NORTH ROCK", SiteKind::Fortress, 2, -1440.0, -1300.0, 190.0, Some(1), 11.0),
    site(3, "SOUTH REEF", SiteKind::Fortress, 2, 1450.0, 1360.0, 165.0, Some(2), 6.0),
    site(4, "CITADEL", SiteKind::Fortress, 2, 120.0, -20.0, 250.0, Some(3), 14.0),
    site(5, "PELICAN", SiteKind::Fuel, 1, -560.0, 1640.0, 74.0, None, 5.0),
    site(6, "ANVIL", SiteKind::Factory, 2, 760.0, -1690.0, 118.0, None, 6.0),
    site(7, "LOOKOUT", SiteKind::Radar, 0, -1880.0, 350.0, 88.0, None, 58.0),
    site(8, "BEACON", SiteKind::Radar, 0, 1930.0, -400.0, 72.0, None, 96.0),
    site(9, "FORGE", SiteKind::Factory, 0, -800.0, 580.0, 160.0, None, 9.0),
    site(10, "CINDER", SiteKind::Factory, 0, 830.0, -640.0, 118.0, None, 108.0),
    site(11, "WELLSPRING", SiteKind::Fuel, 0, -720.0, -780.0, 92.0, None, 34.0),
    site(12, "SANDBAR", SiteKind::Fuel, 0, 520.0, 900.0, 140.0, None, 3.5),
    site(13, "DRIFTWOOD", SiteKind::Factory, 0, -1940.0, -420.0, 70.0, None, 7.0),
    site(14, "KILN", SiteKind::Factory, 0, 1940.0, 420.0, 145.0, None, 8.0),
    site(15, "SPIRE", SiteKind::Radar, 0, -250.0, -1720.0, 66.0, None, 64.0),
    site(16, "ECHO", SiteKind::Radar, 0, 260.0, 1980.0, 100.0, None, 22.0),
];

/// `inZone(x, z)`.
pub fn in_zone(x: f64, z: f64) -> bool {
    ngc_core::jsmath::max(x.abs(), z.abs()) <= BOUND
}

/// `islandAt(x, z, pad)`: the first site whose radius (+ pad) holds (x, z).
pub fn island_at(x: f64, z: f64, pad: f64) -> Option<&'static Site> {
    ISLANDS.iter().find(|i| ngc_core::jsmath::hypot2(x - i.x, z - i.z) < i.r + pad)
}

/// `fleetStart(side)`: the initial anchorage [x, z, yaw]: the Marines' carrier (side 1) south of HOME ISLAND heading
/// east, the enemy's north of IRON BAY's mouth heading west. The nav grid moves them to verified deep water.
pub fn fleet_start(side: u8) -> [f64; 3] {
    if side == 1 {
        [-1150.0, 2230.0, -std::f64::consts::PI / 2.0]
    } else {
        [1100.0, -2250.0, std::f64::consts::PI / 2.0]
    }
}
