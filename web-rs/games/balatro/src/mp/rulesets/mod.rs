//! Rulesets as data (`mp/rulesets`): what is in `data/rules.json` and how a ruleset is composed from it.

use kit::data::{List, Text};

mod tables;
pub use tables::{LayerDef, LayerFlags, LayerTimer, Rules, RulesetDef, Scalar};

pub mod layers;
pub mod options;
pub mod resolve;
#[allow(clippy::module_inception)]
pub mod rulesets;

pub use layers::*;
pub use options::*;
pub use resolve::*;
pub use rulesets::*;

pub static RULES: Rules = kit::table!("rules");
