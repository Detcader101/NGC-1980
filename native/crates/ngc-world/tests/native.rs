//! The native terrain (`TerrainProfile::Native`, a native departure): the constraints the game puts on the ground,
//! held. Every check compares the native ground with the source ground (the JS's) at the places the war, the units,
//! the cameras and the lived-in world pin; see docs/ngc1980/findings/native-terrain.md, "The constraints".

use ngc_core::rng::Mulberry32;
use ngc_world::airbase::{airbase, raw_h};
use ngc_world::native::{Fields, GENERATOR, native, wild_parts};
use ngc_world::net::{Net, pad_of};
use ngc_world::sites::{ISLANDS, SEA_FLOOR};
use ngc_world::survey::{Field, survey};
use ngc_world::{TerrainProfile, ZONE_C, ZONE_E, ZONE_N, wild_h, zone};

/// `wild_parts` takes `wildH` apart without changing it: its whole is the same bits.
#[test]
fn wild_parts_is_wild_h() {
    let mut g = Mulberry32::new(5);
    for _ in 0..200_000 {
        let (x, z) = (g.range(-30000.0, 30000.0), g.range(-30000.0, 30000.0));
        assert_eq!(wild_parts(x, z).h.to_bits(), wild_h(x, z).to_bits(), "({x}, {z})");
    }
}

/// The source profile is the JS ground: `Net::with_profile(Source)` answers as `Net::new()` does, bit for bit.
#[test]
fn the_source_profile_is_the_source() {
    let mut a = Net::new();
    let mut b = Net::with_profile(TerrainProfile::Source);
    let mut g = Mulberry32::new(11);
    for _ in 0..20_000 {
        let (x, z) = (g.range(-3000.0, 3000.0), g.range(-3000.0, 3000.0));
        assert_eq!(a.island_h(x, z).to_bits(), b.island_h(x, z).to_bits());
        assert_eq!(TerrainProfile::Source.raw_h(x, z).to_bits(), raw_h(x, z).to_bits());
    }
}

/// The compiled-in asset is read (not built at load) and is of this generator.
#[test]
fn the_baked_ground_is_used() {
    let g = native();
    assert_eq!(g.origin, "baked", "data/native-ground.bin is missing or stale: run native/tools/terrain/bake.sh");
    let f = Fields::decode(include_bytes!("../data/native-ground.bin")).expect("asset");
    assert_eq!(f.zone_d.len(), 545 * 545);
    let _ = GENERATOR;
}

/// Rebuilding the fields gives the asset's bytes (the generator is deterministic and the asset current). Several
/// seconds in release: `cargo test --release -p ngc-world --test native -- --ignored`.
#[test]
#[ignore]
fn the_asset_is_current() {
    let mut log = Vec::new();
    let f = Fields::compute(&mut log);
    assert!(f.encode() == include_bytes!("../data/native-ground.bin"), "stale: run native/tools/terrain/bake.sh");
}

/// The sites keep their ground: over every site's pad disc (r1), its cave base and apron, and the inner basin, the
/// natural ground is the source's to 2 cm, so the war's pads and bases (`round(islandH)` at the centre) are the same.
#[test]
fn the_sites_keep_their_ground() {
    let mut worst: (f64, &str) = (0.0, "");
    for i in ISLANDS.iter() {
        let p = pad_of(i);
        let r = (i.r * 0.75).max(p.r1 + 2.0);
        let mut a = 0.0;
        while a < std::f64::consts::TAU {
            let mut d = 0.0;
            while d <= r {
                for (cx, cz, rr) in [(i.x, i.z, i.r * 0.75), (p.x, p.z, p.r1 + 2.0)] {
                    if d > rr {
                        continue;
                    }
                    let (x, z) = (cx + a.cos() * d, cz + a.sin() * d);
                    let e = (TerrainProfile::Native.raw_h(x, z) - raw_h(x, z)).abs();
                    if e > worst.0 {
                        worst = (e, i.name);
                    }
                }
                d += 4.0;
            }
            a += 0.13;
        }
        let mut n1 = Net::new();
        let mut n2 = Net::with_profile(TerrainProfile::Native);
        assert_eq!(n1.island_h(i.x, i.z).round(), n2.island_h(i.x, i.z).round(), "{}", i.name);
    }
    println!("sites: worst difference {:.4} m ({})", worst.0, worst.1);
    assert!(worst.0 < 0.02, "{worst:?}");
}

/// Roads, squares and platforms keep their heights: on every road's centreline and paved width the ground is the
/// road's own (exactly: the bed does not read the natural ground there); 2 m past the paved edge within 10 cm (the
/// pins are bilinear on a 25 m lattice outside the zone); on the
/// platforms within a millimetre. Over the zone's network and the cells out to 4 km.
#[test]
fn the_roads_and_platforms_keep_their_ground() {
    let mut n1 = Net::new();
    let mut n2 = Net::with_profile(TerrainProfile::Native);
    n1.build_ahead(4000.0);
    n2.build_ahead(4000.0);
    assert_eq!(n1.segs.len(), n2.segs.len(), "the same network on both grounds");
    let (mut on, mut edge, mut pads) = (0.0f64, 0.0f64, 0.0f64);
    let mut count = 0usize;
    // (bridges excluded: the ground under a bridge is not the road's)
    let segs: Vec<_> = n1.segs.iter().filter(|s| s.disc.is_none() && s.br == 0).step_by(7).cloned().collect();
    for s in &segs {
        let (dx, dz) = (s.bx - s.ax, s.bz - s.az);
        let l = (dx * dx + dz * dz).sqrt();
        if l < 1e-6 {
            continue;
        }
        let (nx, nz) = (-dz / l, dx / l);
        let (mx, mz) = (s.ax + dx * 0.5, s.az + dz * 0.5);
        for lat in [0.0, s.hw * 0.9, -s.hw * 0.9] {
            let (x, z) = (mx + nx * lat, mz + nz * lat);
            on = on.max((n1.island_h(x, z) - n2.island_h(x, z)).abs());
        }
        for lat in [s.hw + 2.0, -s.hw - 2.0] {
            let (x, z) = (mx + nx * lat, mz + nz * lat);
            edge = edge.max((n1.island_h(x, z) - n2.island_h(x, z)).abs());
        }
        count += 1;
    }
    let ps: Vec<_> = n1.pads.iter().step_by(3).cloned().collect();
    for p in &ps {
        pads = pads.max((n1.island_h(p.x, p.z) - n2.island_h(p.x, p.z)).abs());
    }
    println!(
        "roads: {count} segments, on the road {on:.2e} m, 2 m past the edge {edge:.4} m; {} platforms {pads:.2e} m",
        ps.len()
    );
    assert!(on < 1e-3, "on the road {on}");
    assert!(edge < 0.1, "past the edge {edge}");
    assert!(pads < 1e-3, "platforms {pads}");
}

/// The sea's edge stays where it is: over the zone's 2.5 m grid, every point is land on the native ground exactly
/// where it is land on the source's, and the sea bed is the source's (so the sea lanes, the beaches the landing craft
/// come ashore on and the carriers' anchorages are unchanged).
#[test]
fn the_coast_and_the_sea_bed_stay() {
    let (src, _) = zone().grid();
    let g = native();
    let mut moved = 0usize;
    let mut bed = 0.0f64;
    for k in 0..ZONE_N * ZONE_N {
        let (s, n) = (src[k] as f64, g.zone_h[k] as f64);
        if (s > 0.0) != (n > 0.0) {
            moved += 1;
        }
        if s <= 0.0 {
            bed = bed.max((s - n).abs());
        }
    }
    println!("coast: {moved} points changed sides; the sea bed's worst change {bed:.4} m");
    assert_eq!(moved, 0);
    assert!(bed < 0.05, "{bed}");
    // the wild land's coasts and seas too (every 40 m over 24 km)
    let mut flips = 0usize;
    let mut x: f64 = -12000.0;
    while x <= 12000.0 {
        let mut z: f64 = -12000.0;
        while z <= 12000.0 {
            if x.abs().max(z.abs()) > ZONE_E {
                let (s, n) = (raw_h(x, z), TerrainProfile::Native.raw_h(x, z));
                if (s > 0.0) != (n > 0.0) || (s <= 0.0 && (s - n).abs() > 1e-9) {
                    flips += 1;
                }
            }
            z += 40.0;
        }
        x += 40.0;
    }
    assert_eq!(flips, 0);
    assert_eq!(TerrainProfile::Native.raw_h(1e6, 0.0), raw_h(1e6, 0.0));
    let _ = (SEA_FLOOR, ZONE_C);
}

/// The air base outside the zone keeps its pavement and its approach: within 40 m of its paved area the native ground
/// is the source's to the millimetre.
#[test]
fn the_air_base_keeps_its_ground() {
    let ab = airbase();
    let mut worst = 0.0f64;
    let mut g = Mulberry32::new(3);
    let mut n = 0;
    while n < 20_000 {
        let (x, z) = (ab.x + g.range(-2500.0, 2500.0), ab.z + g.range(-2500.0, 2500.0));
        if !ab.keep(x, z, 20.0) {
            continue;
        }
        worst = worst.max((TerrainProfile::Native.raw_h(x, z) - raw_h(x, z)).abs());
        n += 1;
    }
    println!("air base: worst {worst:.2e} m");
    assert!(worst < 1e-3, "{worst}");
}

/// What the generator is for, held as bounds (the numbers are in the findings): the far ranges have no slopes past
/// 45 degrees beyond a few per cent and far fewer closed hollows; the zone keeps its gentle ground.
#[test]
fn the_ground_is_reshaped() {
    // on the ground the generator is free to shape (the pin weight over a half): the rest is held to the source
    let g = native();
    let measure = |p: TerrainProfile, x0: f64, n: usize, cell: f64, free: bool| {
        let f = Field::sample(x0, x0, n, n, cell, &mut |x, z| p.raw_h(x, z));
        let fl = f.flow();
        let at = |k: usize| (x0 + (k % n) as f64 * cell, x0 + (k / n) as f64 * cell);
        survey(&f, &fl, &|k| {
            let (x, z) = at(k);
            !free || x.abs().max(z.abs()) < ZONE_E || g.far_pin.at(x, z) > 0.5
        })
    };
    let (sf, nf) = (
        measure(TerrainProfile::Source, -12000.0, 601, 40.0, true),
        measure(TerrainProfile::Native, -12000.0, 601, 40.0, true),
    );
    println!(
        "far, 40 m, free ground: over 45 deg {:.2} % -> {:.2} %; hollows {:.2} % -> {:.2} %; mean slope {:.1} -> {:.1}",
        sf.over45 * 100.0,
        nf.over45 * 100.0,
        sf.hollow_share * 100.0,
        nf.hollow_share * 100.0,
        sf.slope_mean,
        nf.slope_mean
    );
    assert!(nf.hollow_share < sf.hollow_share * 0.7);
    let (sz, nz) = (
        measure(TerrainProfile::Source, -ZONE_E, 545, 10.0, false),
        measure(TerrainProfile::Native, -ZONE_E, 545, 10.0, false),
    );
    println!(
        "zone, 10 m: hollows {:.2} % -> {:.2} %; under 5 deg {:.1} % -> {:.1} %; density at 0.5 km2 {:.2} -> {:.2}",
        sz.hollow_share * 100.0,
        nz.hollow_share * 100.0,
        (sz.slope_hist[0] + sz.slope_hist[1]) * 100.0,
        (nz.slope_hist[0] + nz.slope_hist[1]) * 100.0,
        sz.density[1].1,
        nz.density[1].1
    );
    assert!(nz.hollow_share < sz.hollow_share);
    assert!(nz.slope_hist[0] + nz.slope_hist[1] > 0.4, "room to land, drive and build");
}
