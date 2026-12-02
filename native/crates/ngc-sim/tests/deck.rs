//! The player's jets in the ALBATROSS's launch queue (main.js 1209-1222), driven through `Sim` as a program drives
//! them: his HORNET straight onto cat 1 on an empty deck, the shot, off the bow; his TOMCAT spotted meanwhile (wings
//! in oversweep), taxied up by the director after the cat's reset, attached, then stood down.
use ngc_sim::{DeckJetView, Player, PlayerDeckNews, Sim, SimOptions, bake_ground};

const HORNET: u64 = 7;
const TOMCAT: u64 = 9;

#[test]
fn the_players_jets_in_the_queue() {
    let grid = bake_ground();
    // a program's war: he commands (no CPU commander, no strike wing in the queue)
    let o = SimOptions {
        grid: Some(grid),
        headless: false,
        telemetry: false,
        strike_wing: false,
        task_force_cpu: false,
        ..SimOptions::default()
    };
    let mut sim = Sim::new(&o);
    let pl = Player::none();
    let dt = 1.0 / 60.0;
    assert_eq!(sim.deck_status(HORNET), "");
    assert_eq!(sim.deck_spot(HORNET, "HORNET", None), "cat", "an empty deck: straight onto cat 1");
    assert_eq!(sim.deck_news(), &[PlayerDeckNews::OnCat { jet: HORNET }]);
    let h = sim.deck_jet(HORNET).unwrap();
    assert_eq!((h.state, h.cat.as_deref(), h.tow), ("tension", Some("hold"), None));
    assert_eq!(sim.deck_spot(HORNET, "HORNET", None), "cat", "asked again on the cat");
    // the TOMCAT asks while the cat is busy: spotted, in oversweep
    assert_eq!(sim.deck_spot(TOMCAT, "TOMCAT", Some("auto")), "spot");
    let t = sim.deck_jet(TOMCAT).unwrap();
    assert_eq!((t.state, t.place, t.sweep_mode.as_deref()), ("spot", 2, Some("over")));
    assert!(t.tow.is_some() && t.status.starts_with("NUMBER 2 FOR CAT 1"), "{t:?}");
    // the HORNET's shot: the program reports its catapult each frame
    sim.set_deck_jet(HORNET, Some("hold"), None);
    sim.set_deck_jet(TOMCAT, None, Some("over"));
    sim.step(dt, &pl);
    assert!(sim.deck_news().is_empty(), "the step began: the news of the calls before it are gone");
    sim.set_deck_jet(HORNET, Some("stroke"), None);
    sim.step(dt, &pl);
    assert_eq!(sim.deck_jet(HORNET).unwrap().state, "shot");
    sim.set_deck_jet(HORNET, None, None);
    sim.step(dt, &pl);
    assert_eq!(sim.deck_news(), &[PlayerDeckNews::Airborne { jet: HORNET }]);
    assert!(sim.deck_jet(HORNET).is_none() && sim.deck_status(HORNET).is_empty());
    assert_eq!(sim.deck_ops().stats.launched, 1);
    // the TOMCAT: the cat is reset (8 s), she taxis from the spot to the hold-short line and onto the shuttle
    let mut states = vec![];
    let mut on_cat = None;
    let mut sweep = Some("over".to_string());
    for i in 0..60 * 120 {
        let v: DeckJetView = sim.deck_jet(TOMCAT).expect("still in the queue");
        sweep = v.sweep_mode.clone().or(sweep);
        sim.set_deck_jet(TOMCAT, v.cat.as_deref(), sweep.as_deref());
        sim.step(dt, &pl);
        let v = sim.deck_jet(TOMCAT).unwrap();
        if states.last() != Some(&v.state) {
            states.push(v.state);
        }
        if sim.deck_news().contains(&PlayerDeckNews::OnCat { jet: TOMCAT }) {
            on_cat = Some(i);
            break;
        }
    }
    assert!(on_cat.is_some(), "never reached the cat: {states:?}");
    assert!(states.contains(&"taxi") && states.contains(&"hold"), "{states:?}");
    let v = sim.deck_jet(TOMCAT).unwrap();
    assert_eq!((v.state, v.cat.as_deref(), v.sweep_mode.as_deref()), ("tension", Some("hold"), Some("auto")));
    println!("the TOMCAT: {states:?}, on cat 1 after {:.1} s", on_cat.unwrap() as f64 * dt);
    // stood down on the cat
    sim.deck_cancel(TOMCAT);
    assert_eq!(sim.deck_news().last(), Some(&PlayerDeckNews::Cancelled { jet: TOMCAT, why: "STOOD DOWN".into() }));
    assert!(sim.deck_jet(TOMCAT).is_none() && sim.deck_ops().cat_gap >= 2.0);
}
