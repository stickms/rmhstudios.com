//! A community's mod tools (`ModPanel.tsx`), a tab for its moderators: `?tab=mod&sub=`.

use leptos::prelude::*;

use super::Answers;
use super::community::Ctx;
use crate::address::Address;

/// What the open sub-tab is drawn from.  The answers start at `community::FIRST`.
pub(super) fn asks(_address: &Address) -> Vec<String> {
    Vec::new()
}

pub(super) fn panel(_ctx: &Ctx, _address: &Address, _answers: &Answers) -> Option<AnyView> {
    None
}
