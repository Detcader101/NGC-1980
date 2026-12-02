//! The node benches' assertions on SIM MODE's ground, ported unchanged:
//! - tools/simbench.mjs check 3: the baked table vs the exact ground (main.js's terrain);
//! - tools/visibilitybench.mjs checks 3 and 4 (the ones the world port left for sim/zone.js): every objective keeps a
//!   dry level pad, every site with a beach a landing hard; the fleet anchorages and the route between them in water.
use ngc_core::jsmath::hypot2;
use ngc_war::SimZone;
use ngc_war::zone::GRID_EXT;
use ngc_world::sites::ISLANDS;

#[test]
fn simbench_baked_ground_within_5cm() {
    let mut z = SimZone::new();
    let t = z.bake();
    z.use_grid(t);
    let (mut worst, mut n, mut sum) = (0.0f64, 0u32, 0.0f64);
    let ext2 = GRID_EXT * 2.0;
    for i in 0..20000u32 {
        let fi = i as f64;
        let x = (fi * 7919.0 % ext2) - GRID_EXT + (i % 13) as f64 * 0.37;
        let zz = (fi * 104729.0 % ext2) - GRID_EXT + (i % 7) as f64 * 0.53;
        let de = (z.terrain_h(x, zz) - z.exact(x, zz)).abs();
        worst = worst.max(de);
        sum += de;
        n += 1;
    }
    println!("baked vs exact: mean {:.1} cm, worst {:.0} cm (cliff edges)", sum / n as f64 * 100.0, worst * 100.0);
    assert!(sum / (n as f64) < 0.05, "baked ground within 5 cm of the exact ground on average");
}

#[test]
fn visibilitybench_pads_hards_and_fleet_route() {
    let mut z = SimZone::new();
    z.nav_ready();
    // every objective retains a dry level landing pad; every site with a beach a vehicle landing hard
    let no_hard = ["LOOKOUT", "BEACON", "CINDER", "WELLSPRING", "SPIRE"];
    for i in ISLANDS.iter() {
        assert_eq!(z.hards.iter().any(|h| h.isl == i.id), !no_hard.contains(&i.name), "{} hard", i.name);
        let p = z.pads[i.id];
        assert!(z.terrain_h(p.x, p.z) > 0.0, "{} pad", i.name);
        assert!((z.terrain_h(p.x + 4.0, p.z) - p.h).abs() < 0.02, "{} level", i.name);
    }
    // fleet anchorages and the route between them stay in navigable water
    let [ax, az, _] = z.carrier_start.unwrap();
    let [bx, bz, _] = z.enemy_start.unwrap();
    let nav = z.nav().unwrap();
    let path = nav.path(ax, az, bx, bz);
    assert!(nav.wet(ax, az) && nav.wet(bx, bz));
    let (mut x, mut zz) = (ax, az);
    for (px, pz) in path {
        let n = (hypot2(px - x, pz - zz) / 5.0).ceil();
        let mut k = 0.0;
        while k <= n {
            let d = n.max(1.0);
            assert!(nav.wet(x + (px - x) * k / d, zz + (pz - zz) * k / d));
            k += 1.0;
        }
        x = px;
        zz = pz;
    }
}
