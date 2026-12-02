//! tools/worldpolishbench.mjs's assertions on what the towns, harbours and farms hold, ported unchanged (centre
//! (3600, 1800)). The triangle budgets, vertex ranges and chunk build time are the renderer's (buildGeo); the damage
//! checks are in tests/damage.rs and tests/solid.rs.

use ngc_world::chunkgen::{CHUNK, chunk_content};
use ngc_world::layout::P;
use ngc_world::net::{CELL, Net, Size};

#[test]
fn worldpolishbench_contents() {
    let (cx, cz) = (3600.0, 1800.0);
    let mut net = Net::new();
    let mut hf = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    for k in 0..9 {
        net.ensure(cx + ((k % 3) as f64 - 1.0) * CELL, cz + ((k / 3) as f64 - 1.0) * CELL);
    }
    let setts = net.settlements_near(cx, cz, 2400.0);
    let mut keys: Vec<(i64, i64)> = Vec::new();
    for &s in &setts {
        let k = ((net.settlements[s].x / CHUNK).floor() as i64, (net.settlements[s].z / CHUNK).floor() as i64);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    let mut pubs = 0;
    for &(i, j) in &keys {
        let c = chunk_content(&mut net, i, j, &mut hf);
        for it in &c.items {
            *counts.entry(it.t).or_insert(0) += 1;
            if it.get("pub") == Some(&P::B(true)) {
                pubs += 1;
            }
        }
    }
    println!("settlements {} | chunks {} | items {counts:?}", setts.len(), keys.len());
    assert!(setts.iter().any(|&s| net.settlements[s].size != Size::Hamlet), "there are villages / towns in the square");
    let nv = setts.iter().filter(|&&s| net.settlements[s].size != Size::Hamlet).count();
    assert!(counts.contains_key("terrace") && pubs > 0, "pubs stand on the squares");
    let mut nsch = 0;
    for &s in &setts {
        if net.settlements[s].size != Size::Hamlet {
            nsch += net.town_items(s).iter().filter(|i| i.t == "school").count();
        }
    }
    assert!(nsch >= 1, "village schools ({nsch} for {nv})");
    assert!(counts.get("psign").copied().unwrap_or(0) >= nv, "signs at the way in");
    assert!(counts.get("pcar").copied().unwrap_or(0) >= 2, "cars parked round the squares / at the pub");

    // harbours and farms further out
    for k in 0..25 {
        net.ensure(cx + ((k % 5) as f64 - 2.0) * CELL, cz + ((k / 5) as f64 - 2.0) * CELL);
    }
    let mut harb = 0;
    let quays: Vec<(f64, f64)> = net
        .settlements_near(cx, cz, 4000.0)
        .into_iter()
        .filter_map(|s| net.settlements[s].layout.as_ref().and_then(|l| l.quay).map(|q| (q.x, q.z)))
        .take(3)
        .collect();
    for (qx, qz) in quays {
        let c = chunk_content(&mut net, (qx / CHUNK).floor() as i64, (qz / CHUNK).floor() as i64, &mut hf);
        harb += c
            .items
            .iter()
            .filter(|it| ["crane", "slip", "office", "hboat", "buoy", "fishbox", "nets"].contains(&it.t))
            .count();
    }
    assert!(harb >= 4, "harbour gear on the quays ({harb})");
    let mut farm = 0;
    let farms: Vec<(f64, f64)> = net
        .farms_in(cx - 3000.0, cz - 3000.0, cx + 3000.0, cz + 3000.0)
        .into_iter()
        .take(6)
        .map(|f| (net.farms[f].x, net.farms[f].z))
        .collect();
    for (fx, fz) in farms {
        let c = chunk_content(&mut net, (fx / CHUNK).floor() as i64, (fz / CHUNK).floor() as i64, &mut hf);
        farm += c
            .items
            .iter()
            .filter(|it| ["parlour", "balestack", "muck", "trough", "trailer", "landrover", "churns"].contains(&it.t))
            .count();
    }
    assert!(farm >= 4, "farmyards ({farm})");
    println!("harbour gear {harb}, farmyard items {farm}");
}
