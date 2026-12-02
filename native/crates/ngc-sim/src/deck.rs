//! The player's jet in the ALBATROSS's launch queue (main.js 1209-1222 `deckSpot`, `deckCancel`, `jetPlayCtx
//! .deckStatus`): the HORNET or the TOMCAT he flies joins the deck's queue (units/naval/deckops.js) as the AI jets do.
//!
//! The JS's entry holds his airframe (`e.A`): the deck reads its catapult state live and writes its tow; its `attach`
//! is `A.attachCat(env)`, which fails only when there is no carrier afloat (jetplay.js `env.carrier()`). Here the
//! program names its airframe with a handle of its own (any `u64`: one per jet it may put in the queue) and:
//! - before each step tells the deck its jet's catapult state ([`Sim::set_deck_jet`]: `A.cat`'s state, `A.sweepMode`);
//! - after each step (and after [`Sim::deck_spot`]) reads where the director has her ([`Sim::deck_jet`]: the tow, the
//!   wings' mode the deck set) and the news ([`Sim::deck_news`]): [`PlayerDeckNews::OnCat`] is the deck's `attach`
//!   for his jet: the program puts its airframe on the shuttle then (`A.attachCat(env)` and the HUD's "ON CAT 1"
//!   line); the host has answered the deck as `attachCat` answers (true while the ALBATROSS is afloat) and set the
//!   entry's catapult to 'hold', as `attachCat` sets `A.cat`.
use ngc_naval::deckops::{DeckAircraft, Request, State, Tow};

use crate::Sim;

/// What the deck did with one of the player's jets (since the last step began).
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerDeckNews {
    /// The deck put her on cat 1 (`attach`): the program calls its airframe's `attachCat`.
    OnCat { jet: u64 },
    /// Off the bow (the deck's `onAirborne`): out of the queue.
    Airborne { jet: u64 },
    /// Out of the queue (`onCancel`): 'DECK FULL', 'STOOD DOWN', 'OFF THE CAT', 'NO DECK', 'COULD NOT HOOK UP'.
    Cancelled { jet: u64, why: String },
}

/// One of the player's jets in the queue.
#[derive(Clone, Debug, PartialEq)]
pub struct DeckJetView {
    /// 'hangar', 'spot', 'moveup', 'taxi', 'hold', 'oncat', 'tension', 'shot'.
    pub state: &'static str,
    /// Her place in the line (1 = next).
    pub place: usize,
    /// Where the director has her on deck (`A.tow`: deck frame, x starboard, z aft; heading 0 = bow), None on the cat.
    pub tow: Option<Tow>,
    /// The catapult state the deck holds for her ('hold' once attached, 'stroke' as the program reports the shot).
    pub cat: Option<String>,
    /// The wings' mode the deck set (`A.sweepMode`: 'over' spotted, 'auto' at the hold-short line), None without.
    pub sweep_mode: Option<String>,
    /// `D.status(e)` (the HUD's line).
    pub status: String,
}

impl Sim {
    fn deck_entry_of(&self, jet: u64) -> Option<u64> {
        self.host.pl_jets.iter().find(|p| p.0 == jet).map(|p| p.1)
    }
    fn carrier_afloat(&self) -> bool {
        self.war.carrier.and_then(|c| self.war.unit(c)).is_some_and(|c| c.sinking.is_none())
    }

    /// main.js `deckSpot(A, env, who)`: his jet (`jet`, the program's handle; `who` 'HORNET' or 'TOMCAT';
    /// `sweep_mode` the airframe's `A.sweepMode`, None for a jet without swing wings) joins the launch queue: 'cat'
    /// (straight onto cat 1: [`PlayerDeckNews::OnCat`] is in [`Sim::deck_news`]), 'spot' (spotted; the director taxis
    /// her up), 'bump' (asked again while in the queue: the commander's priority, next onto the cat) or '' (no
    /// carrier afloat, or the deck is full: cancelled 'DECK FULL'; main.js says "DECK FULL - EVERY SPOT IS TAKEN").
    pub fn deck_spot(&mut self, jet: u64, who: &str, sweep_mode: Option<&str>) -> &'static str {
        if !self.carrier_afloat() {
            return "";
        }
        if let Some(e) = self.deck_entry_of(jet) {
            let on_cat = |s: &Sim| s.deck_ops().entry(e).is_some_and(|x| x.a.cat.is_some());
            if on_cat(self) {
                return "cat";
            }
            let Sim { war, host, dice, .. } = self;
            host.with_deck(war, dice, |ops, h| ops.bump(e, h));
            return if on_cat(self) { "cat" } else { "bump" };
        }
        let e = self.host.pl_entry_id();
        self.host.pl_jets.push((jet, e));
        let r = Request {
            id: e,
            name: if who == "TOMCAT" { "TOMCAT (YOU)" } else { "HORNET (YOU)" }.into(),
            player: true,
            kind: who.to_lowercase(),
            prio: None,
            a: DeckAircraft { tow: None, cat: None, sweep_mode: sweep_mode.map(str::to_owned) },
        };
        let Sim { war, host, dice, .. } = self;
        host.with_deck(war, dice, |ops, h| {
            ops.request(r, h);
            if ops.quick(e, h) {
                return "cat";
            }
            if ops.entry(e).is_some_and(|x| x.state == State::Hangar) {
                ops.cancel(e, "DECK FULL", h);
                return "";
            }
            "spot"
        })
    }

    /// main.js `deckCancel(A)`: out of the queue ('STOOD DOWN'); the program clears its airframe's tow.
    pub fn deck_cancel(&mut self, jet: u64) {
        let Some(e) = self.deck_entry_of(jet) else { return };
        let Sim { war, host, dice, .. } = self;
        host.with_deck(war, dice, |ops, h| ops.cancel(e, "STOOD DOWN", h));
    }

    /// `jetPlayCtx.deckStatus(A)`: the queue's line for his jet ('' when not in it).
    pub fn deck_status(&self, jet: u64) -> String {
        self.deck_entry_of(jet).map_or(String::new(), |e| self.deck_ops().status(e))
    }

    /// His jet in the queue, after the last step (None: not in it).
    pub fn deck_jet(&self, jet: u64) -> Option<DeckJetView> {
        let e = self.deck_entry_of(jet)?;
        let ops = self.deck_ops();
        let x = ops.entry(e)?;
        Some(DeckJetView {
            state: x.state.name(),
            place: ops.place(e),
            tow: x.a.tow,
            cat: x.a.cat.clone(),
            sweep_mode: x.a.sweep_mode.clone(),
            status: ops.status(e),
        })
    }

    /// Before a step: his jet's catapult as the airframe has it (`A.cat`: None off it, 'hold', 'stroke' once the shot
    /// fires; the deck cancels 'OFF THE CAT' when an attached jet reports None before the shot, and counts her
    /// launched when one in the shot reports None) and its wings' mode (`A.sweepMode`). The deck reads them as the
    /// JS's reads the airframe live.
    pub fn set_deck_jet(&mut self, jet: u64, cat: Option<&str>, sweep_mode: Option<&str>) {
        let Some(e) = self.deck_entry_of(jet) else { return };
        if let Some(x) = self.host.deck.as_mut().unwrap().entries.iter_mut().find(|x| x.id == e) {
            x.a.cat = cat.map(str::to_owned);
            x.a.sweep_mode = sweep_mode.map(str::to_owned);
        }
    }

    /// What the deck did with his jets since the last step began (the calls between steps included).
    pub fn deck_news(&self) -> &[PlayerDeckNews] {
        &self.host.pl_deck_news
    }
}
