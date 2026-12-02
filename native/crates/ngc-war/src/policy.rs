//! SIM MODE: research under a doctrine. A port of `game/js/sim/policy.js` `installResearch`.
//!
//! war.js asks `W.researchPolicy[side](T, econ, situation, doctrine)` in its 2 s commander tick; the JS policy is a
//! function (with a `.plan` for the budget it would reserve). The port names the three kinds of policy a side can
//! have: none (the player picks), the default (`aiPickResearch`), a doctrine's (the default policy walking the
//! doctrine's order with a reserve set by how much it spends on research).

use ngc_core::jsmath::round;

use crate::doctrine::Doctrine;
use crate::techtree::{Econ, Mode, Plan, Situation, Tech, ai_pick_research, ai_research_plan};

/// `W.researchPolicy[side]`.
#[derive(Clone, Debug, PartialEq)]
pub enum ResearchPolicy {
    /// `null`: nobody picks (the player, or a tree that starts 'all').
    None,
    /// `aiPickResearch` (and its `.plan`, `aiResearchPlan`).
    Default,
    /// `installResearch`'s: the reserve is `Math.round(25 / spend) + (D.reserve || 0) * 0.5`.
    Doctrine { reserve: f64 },
}

impl ResearchPolicy {
    /// `pol(T, econ, sit, doctrine)`: the research to start, if any.
    pub fn pick(&self, t: &Tech, econ: &Econ, sit: &Situation, doctrine: &str) -> Option<&'static str> {
        match self {
            ResearchPolicy::None => None,
            ResearchPolicy::Default => ai_pick_research(Some(t), econ, sit, doctrine),
            ResearchPolicy::Doctrine { reserve } => {
                ai_pick_research(Some(t), econ, &Situation { reserve: Some(*reserve), ..sit.clone() }, doctrine)
            }
        }
    }

    /// `pol.plan(T, sit, doctrine)`: the next programme's budget (`None` where the policy has no plan).
    pub fn plan(&self, t: &Tech, sit: &Situation, doctrine: &str) -> Option<Plan> {
        match self {
            ResearchPolicy::None => None,
            ResearchPolicy::Default => ai_research_plan(Some(t), sit, doctrine),
            ResearchPolicy::Doctrine { reserve } => {
                ai_research_plan(Some(t), &Situation { reserve: Some(*reserve), ..sit.clone() }, doctrine)
            }
        }
    }

    /// Whether the JS policy has a `.plan` (and is not null).
    pub fn has_plan(&self) -> bool {
        !matches!(self, ResearchPolicy::None)
    }
}

/// `installResearch(W, side, D)`: the doctrine order the side follows (`W.doctrine[side]`) and its policy
/// (`W.researchPolicy[side]`). `tree`: the side's tree (`W.tech[side]`); with none, nothing is installed (`None`).
/// The JS `log(side, 'RESEARCH <name>', { research: id })` on a pick is the caller's to write.
pub fn install_research(tree: Option<&Tech>, d: &Doctrine) -> Option<(String, ResearchPolicy)> {
    let t = tree?;
    let order = d.research_order.clone();
    let spend = d.research_spend.unwrap_or(1.0);
    if t.mode == Mode::All || spend <= 0.0 {
        return Some((order, ResearchPolicy::None));
    }
    // (D.reserve || 0): 0 and NaN read as 0
    let dr = if d.reserve != 0.0 && !d.reserve.is_nan() { d.reserve } else { 0.0 };
    Some((order, ResearchPolicy::Doctrine { reserve: round(25.0 / spend) + dr * 0.5 }))
}
