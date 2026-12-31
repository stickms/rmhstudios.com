//! `gen/craft.ts`: the writing rules the server puts in its prompts. They are a table.

use crate::engine::data::CRAFT;
use crate::engine::tables::Craft;

pub fn rules() -> &'static Craft {
    &CRAFT
}
