//! Which natural ground a world stands on: the JS game's (`Source`, the ported `rawH`, bit for bit) or the native
//! generator's (`Native`: the same islands, coasts, sites and roads, reshaped between them by erosion; a native
//! departure, see docs/ngc1980/findings/native-terrain.md).
//!
//! A world chooses its profile when it is built ([`crate::net::Net::with_profile`]); everything that stands on the
//! world's `islandH` (the war's zone and its baked table, the units, the flight models, the program's ground mesh)
//! then stands on that ground. The lived-in world's network is laid out on the source ground in both profiles, so the
//! settlements, roads, farms and platforms are the same; the native ground is held to the source's under them.

use crate::airbase::raw_h;

/// The natural ground of a world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TerrainProfile {
    /// The JS game's ground (`rawH`): the default, and the only one SIM MODE and the goldens know.
    #[default]
    Source,
    /// The native generator's ground.
    Native,
}

impl TerrainProfile {
    pub fn name(self) -> &'static str {
        match self {
            TerrainProfile::Source => "source",
            TerrainProfile::Native => "native",
        }
    }

    /// `"source"` or `"native"`.
    pub fn parse(s: &str) -> Option<TerrainProfile> {
        match s {
            "source" => Some(TerrainProfile::Source),
            "native" => Some(TerrainProfile::Native),
            _ => None,
        }
    }

    #[inline]
    pub fn is_source(self) -> bool {
        self == TerrainProfile::Source
    }

    /// Builds what the profile needs now rather than at its first height query.
    pub fn prepare(self) {
        let _ = crate::terrain::zone();
        if self == TerrainProfile::Native {
            let _ = crate::native::native();
        }
    }

    /// The zone's surface ids on its 2.5 m grid (`ZONE_N` per side, row-major in z): the source's (`Zone::grid`) or the
    /// native ground's (its own slopes, with scree and stream gravel).
    pub fn surf_grid(self) -> &'static [u8] {
        match self {
            TerrainProfile::Source => crate::terrain::zone().grid().1,
            TerrainProfile::Native => &crate::native::native().zone_sid,
        }
    }

    /// `zoneSurf`: the surface table row at a point on this ground (sand outside the zone grid).
    pub fn surface(self, x: f64, z: f64) -> &'static crate::terrain::Surface {
        let id = match self {
            TerrainProfile::Source => crate::terrain::zone().surf_id(x, z),
            TerrainProfile::Native => crate::native::native().surf_id(x, z),
        };
        &crate::terrain::SURFACE[id as usize]
    }

    /// The natural ground at (x, z): `rawH` for the source profile.
    #[inline]
    pub fn raw_h(self, x: f64, z: f64) -> f64 {
        match self {
            TerrainProfile::Source => raw_h(x, z),
            TerrainProfile::Native => crate::native::native().height(x, z),
        }
    }
}
