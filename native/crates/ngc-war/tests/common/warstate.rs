//! A war's state as the exporters record it (tools/golden/war/war.mjs, think.mjs) -> `War`.
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Value, f64s};
use ngc_war::doctrine::doctrine;
use ngc_war::policy::{ResearchPolicy, install_research};
use ngc_war::techtree::{Mode, Snapshot, Start, Tech};
use ngc_war::war::{
    Cap, Island, IslandPad, Look, Player, Proj, ShipGun, Sky, Store, Structure, Target, Tunables, Turret, Unit,
    VisionSource, War,
};

pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}

pub fn target(v: &Value) -> Target {
    if v.is_null() {
        Target::None
    } else if v["player"].as_bool() == Some(true) {
        Target::Player
    } else if let Some(u) = v["unit"].as_u64() {
        Target::Unit(u)
    } else if let Some(s) = v["struct"].as_u64() {
        Target::Struct(v["isl"].as_u64().unwrap() as usize, s as usize)
    } else {
        Target::Island(v["isl"].as_u64().unwrap() as usize)
    }
}

pub fn war_of(st: &Value) -> War {
    let store = |v: &Value| Store {
        mat: v["mat"].as_f64().unwrap(),
        fuel: v["fuel"].as_f64().unwrap(),
        fuel_max: v["fuelMax"].as_f64(),
        bship: v["bship"].as_f64().unwrap_or(0.0),
    };
    let mut tech: [Option<Tech>; 3] = [None, None, None];
    let mut pol = [ResearchPolicy::None, ResearchPolicy::None, ResearchPolicy::None];
    for s in 1..=2u8 {
        let t = &st["tech"][s as usize - 1];
        if t.is_null() {
            continue;
        }
        let mut tr = Tech::new(s, Start::None);
        let done: Vec<String> = t["done"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
        let cur = if t["current"].is_null() {
            None
        } else {
            Some((
                t["current"]["id"].as_str().unwrap().into(),
                t["current"]["t"].as_f64().unwrap(),
                t["current"]["time"].as_f64().unwrap(),
            ))
        };
        tr.restore(&Snapshot {
            side: s,
            mode: Mode::from_name(t["mode"].as_str().unwrap()),
            done,
            current: cur,
            clock: t["clock"].as_f64().unwrap(),
        });
        pol[s as usize] = match st["policy"][s as usize - 1].as_str() {
            None => ResearchPolicy::None,
            Some("default") => ResearchPolicy::Default,
            Some(_) => {
                // the sim's runner installs BALANCED (TASK FORCE) and DEFAULT (RUNAWAY)
                let d = doctrine(s, None).unwrap();
                install_research(Some(&tr), &d).unwrap().1
            }
        };
        tech[s as usize] = Some(tr);
    }
    let islands = st["islands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| Island {
            name: i["name"].as_str().unwrap().into(),
            kind: i["kind"].as_str().unwrap().into(),
            owner: i["owner"].as_u64().unwrap() as u8,
            owner0: i["owner0"].as_u64().unwrap() as u8,
            cave: i["cave"].as_bool().unwrap(),
            x: i["x"].as_f64().unwrap(),
            z: i["z"].as_f64().unwrap(),
            r: i["r"].as_f64().unwrap(),
            pad: IslandPad {
                x: i["pad"]["x"].as_f64().unwrap(),
                z: i["pad"]["z"].as_f64().unwrap(),
                h: i["pad"]["h"].as_f64().unwrap(),
                r: i["pad"]["r"].as_f64().unwrap(),
            },
            cap: if i["cap"].is_null() {
                None
            } else {
                Some(Cap { side: i["cap"]["side"].as_u64().unwrap() as u8, t: i["cap"]["t"].as_f64().unwrap() })
            },
            cap_blocked: i["capBlocked"].as_f64(),
            seen: i["seen"].as_f64().unwrap(),
            last_hit: i["lastHit"].as_f64().unwrap_or(f64::NAN),
            lost_t: i["lostT"].as_f64(),
            lost_sk: i["lostSK"].as_f64(),
            stock: i["stock"].as_f64().unwrap(),
            yard: i["yard"].as_u64().map(|y| y as usize),
            structs: i["structs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| Structure {
                    kind: s["kind"].as_str().unwrap().into(),
                    side: s["side"].as_u64().unwrap() as u8,
                    x: s["x"].as_f64().unwrap(),
                    y: s["y"].as_f64().unwrap(),
                    z: s["z"].as_f64().unwrap(),
                    hp: s["hp"].as_f64().unwrap(),
                    max: s["max"].as_f64().unwrap(),
                    dead: s["dead"].as_bool().unwrap(),
                    r: s["r"].as_f64().unwrap(),
                    h: s["h"].as_f64().unwrap(),
                    rebuild: s["rebuild"].as_f64().unwrap(),
                    building: s["building"].as_f64().unwrap(),
                    sam: s["sam"].as_str().map(String::from),
                    cd: s["cd"].as_f64().unwrap_or(0.0),
                    yaw: s["yaw"].as_f64().unwrap_or(0.0),
                    rubble: s["rubble"].as_bool().unwrap_or(false),
                    set_state: s["setState"].as_bool().unwrap_or(false),
                    def: s["def"].as_u64(),
                    look: look_of(&s["look"]),
                    ..Default::default()
                })
                .collect(),
        })
        .collect();
    let units = st["units"].as_array().unwrap().iter().map(unit_of).collect();
    let opt_str = |v: &Value| v.as_str().map(String::from);
    War {
        time: st["time"].as_f64().unwrap(),
        econ_t: st["econT"].as_f64().unwrap(),
        think_t: st["thinkT"].as_f64().unwrap(),
        raid_t: st["raidT"].as_f64().unwrap(),
        trans_t: st["transT"].as_f64(),
        freight_t: st["freightT"].as_f64(),
        over: if st["over"].is_null() {
            None
        } else {
            Some((st["over"]["result"].as_str().unwrap().into(), st["over"]["why"].as_str().unwrap().into()))
        },
        p: store(&st["P"]),
        e: store(&st["E"]),
        research_hold: {
            let a = f64s(&st["researchHold"]);
            [a[0], a[1], a[2]]
        },
        doctrine: [opt_str(&st["doctrine"][0]), opt_str(&st["doctrine"][1]), opt_str(&st["doctrine"][2])],
        tech,
        research_policy: pol,
        islands,
        units,
        ghosts: Vec::new(),
        gone: Vec::new(),
        proj: st["proj"].as_array().map(|a| a.iter().map(proj_of).collect()).unwrap_or_default(),
        carrier: st["carrier"].as_u64(),
        enemy_carrier: st["enemyCarrier"].as_u64(),
        battleship: st["battleship"].as_u64(),
        tun: Tunables::default(),
        defence: ngc_war::defence::brain::Defence::new(),
        next_def: 0,
        carrier_start: [0.0; 3],
        enemy_start: [0.0; 3],
        fx: Vec::new(),
        shots: 0,
        aams_gone: Vec::new(),
        cause: None,
        locked: Default::default(),
        objective: [None, None],
        player_proj: Default::default(),
    }
}

pub fn player(v: &Value) -> Player {
    Player {
        alive: v["alive"].as_bool().unwrap(),
        in_cave: v["inCave"].as_bool().unwrap(),
        landed: v["landed"].as_bool().unwrap(),
        kind: v["kind"].as_str().unwrap().into(),
        cap_time: v["capTime"].as_f64(),
        pos: v3(&v["pos"]),
        sight: v["sight"].as_f64(),
        sources: v["sources"].as_array().map(|a| {
            a.iter()
                .map(|s| VisionSource {
                    x: s["x"].as_f64().unwrap(),
                    z: s["z"].as_f64().unwrap(),
                    r: s["r"].as_f64().unwrap(),
                })
                .collect()
        }),
        detect: v["detect"].as_f64(),
        vel: if v["vel"].is_array() { v3(&v["vel"]) } else { Vector3::default() },
        hit_r: v["hitR"].as_f64(),
    }
}

/// One recorded unit.
pub fn unit_of(u: &Value) -> Unit {
    Unit {
        id: u["id"].as_u64().unwrap(),
        ty: u["type"].as_str().unwrap().into(),
        side: u["side"].as_u64().unwrap() as u8,
        p: v3(&u["p"]),
        v: if u["v"].is_null() { Vector3::new(0.0, 0.0, 0.0) } else { v3(&u["v"]) },
        hp: u["hp"].as_f64().unwrap_or(f64::NAN),
        hp_max: u["hpMax"].as_f64().unwrap_or(f64::NAN),
        dead: u["dead"].as_bool().unwrap(),
        dying: u["dying"].as_bool().unwrap(),
        gone: u["gone"].as_bool().unwrap(),
        landed: u["landed"].as_bool().unwrap(),
        target: target(&u["target"]),
        cap_time: u["capTime"].as_f64(),
        dims: u["dims"].as_bool().unwrap(),
        sinking: u["sinking"].as_f64(),
        last_hit: u["lastHit"].as_f64(),
        no_hit: u["noHit"].as_bool().unwrap(),
        ext: u["ext"].as_bool().unwrap(),
        from: u["from"].as_u64().map(|f| f as usize),
        home: u["home"].as_array().map(|h| [h[0].as_f64().unwrap(), h[1].as_f64().unwrap()]),
        raid: target(&u["raid"]),
        phase: u["phase"].as_f64(),
        plan: u["plan"].as_f64(),
        path: u["path"]
            .as_array()
            .map(|a| a.iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect())
            .unwrap_or_default(),
        cargo: u["cargo"].as_f64(),
        repath: u["repath"].as_f64(),
        air: u["air"].as_bool().unwrap_or(false),
        goal: u["goal"].as_array().map(|g| [g[0].as_f64().unwrap(), g[1].as_f64().unwrap()]),
        sky: sky_of(&u["sky"]),
        yaw: u["yaw"].as_f64().unwrap_or(0.0),
        dims_l: u["dimsL"].as_f64().unwrap_or(0.0),
        turrets: u["turrets"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|t| Turret {
                        cd: t["cd"].as_f64().unwrap(),
                        z: t["z"].as_f64().unwrap(),
                        ry: t["ry"].as_f64().unwrap(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        reinforce: u["reinforce"].as_bool().unwrap_or(false),
        r: u["r"].as_f64().unwrap_or(f64::NAN),
        decoys: u["decoys"].as_f64(),
        flares: u["flares"].as_f64(),
        dims_w: u["dimsW"].as_f64().unwrap_or(0.0),
        dims_deck: u["dimsDeck"].as_f64().unwrap_or(0.0),
        tower: u["tower"].as_array().map(|t| [t[0].as_f64().unwrap(), t[1].as_f64().unwrap(), t[2].as_f64().unwrap()]),
        guns: u["guns"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|g| ShipGun {
                        pos: v3(&g["pos"]),
                        hp: g["hp"].as_f64().unwrap(),
                        max: g["max"].as_f64().unwrap(),
                        dead: g["dead"].as_bool().unwrap(),
                        rebuild: g["rebuild"].as_f64().unwrap_or(f64::NAN),
                        def: g["def"].as_u64(),
                        cd: g["cd"].as_f64().unwrap_or(f64::NAN),
                        range: g["range"].as_f64().unwrap_or(f64::NAN),
                        aim: None,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        rot: u["rot"].as_bool().unwrap_or(false),
        flown: u["flown"].as_bool().unwrap_or(false),
        stowed: u["stowed"].as_bool().unwrap_or(false),
        kind: u["kind"].as_str().map(String::from),
        ground: u["ground"].as_bool().unwrap_or(false),
        ph: u["ph"].as_f64().unwrap_or(f64::NAN),
        cd: u["cd"].as_f64().unwrap_or(f64::NAN),
        state: u["state"].as_str().map(String::from),
        retarget: u["retarget"].as_f64(),
        pose: u["pose"].as_object().map(|p| {
            let q = f64s(&p["q"]);
            (v3(&p["p"]), Quaternion::new(q[0], q[1], q[2], q[3]))
        }),
        captured: false,
    }
}

/// A faction structure's look (`ud.state`).
pub fn look_of(v: &Value) -> Option<Look> {
    let o = v.as_object()?;
    Some(Look {
        rw: o["style"].as_str() == Some("rw"),
        cond: match o["cond"].as_str() {
            Some("damaged") => 1,
            Some("destroyed") => 2,
            _ => 0,
        },
        grow: o["grow"].as_f64().unwrap(),
        had_rw: o["hadRW"].as_bool().unwrap(),
        side: o["side"].as_u64().unwrap() as u8,
    })
}

/// `u.sky` as the exporters record it (an object; the older goldens only say whether there is one).
pub fn sky_of(v: &Value) -> Option<Sky> {
    if v.as_bool() == Some(true) {
        return Some(Sky::default());
    }
    if !v.is_object() {
        return None;
    }
    let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
    let b = |k: &str| v[k].as_bool().unwrap_or(false);
    Some(Sky {
        refit: f("refit"),
        up: b("up"),
        deploy: f("deploy"),
        spin: f("spin"),
        tel: f("tel"),
        helm_in: f("helmIn"),
        lift: f("lift"),
        tel_v: f("telV"),
        helm_v: f("helmV"),
        lift_v: f("liftV"),
        yaw_rate: f("yawRate"),
        vy: f("vy"),
        pitch: f("pitch"),
        roll: f("roll"),
        manual: b("manual"),
        hold: f("hold"),
        scrape_t: f("scrapeT"),
        last_v: v["lastV"].as_f64(),
        wash_t: v["washT"].as_f64(),
        falling: b("falling"),
        fallen: b("fallen"),
    })
}

/// One round in flight.
pub fn proj_of(b: &Value) -> Proj {
    Proj {
        id: 0,
        kind: b["kind"].as_str().unwrap().into(),
        side: b["side"].as_u64().unwrap() as u8,
        p: v3(&b["p"]),
        v: v3(&b["v"]),
        life: b["life"].as_f64().unwrap(),
        tgt: if b["tgt"].is_null() { None } else { Some(target(&b["tgt"])) },
        age: b["age"].as_f64().unwrap_or(f64::NAN),
        spd: b["spd"].as_f64().unwrap_or(f64::NAN),
        dc: b["dc"].as_f64(),
        boom: b["boom"].as_bool().unwrap_or(false),
        gw_hit: b["gwHit"].as_bool().unwrap_or(false),
        gw: b["gw"].as_bool().unwrap_or(false),
        ..Default::default()
    }
}
