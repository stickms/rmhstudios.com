//! The Engineer's two PDAs and the Spy's disguise kit (`tf2/PdaMenus.tsx`).

use super::select::{class_label, team_label};
use super::{Msg, Over, press};
use crate::t;
use kit::{Html, html};
use source_sim::constants::CLASS_MENU_ORDER;
use source_sim::game::buildings::{OBJ_DISPENSER, OBJ_SENTRYGUN, OBJ_TELEPORTER, object_cost};
use tf2_client::hud::State;
use tf2_client::hud::state::{Building, Engineer};

pub(super) struct Slot {
    pub kind: i32,
    pub mode: i32,
    pub of: fn(&Engineer) -> &Building,
}

/// In the menu's order.
pub(super) const SLOTS: [Slot; 4] = [
    Slot { kind: OBJ_SENTRYGUN, mode: 0, of: |e| &e.sentry },
    Slot { kind: OBJ_DISPENSER, mode: 0, of: |e| &e.dispenser },
    Slot { kind: OBJ_TELEPORTER, mode: 0, of: |e| &e.entrance },
    Slot { kind: OBJ_TELEPORTER, mode: 1, of: |e| &e.exit },
];

fn building_name(at: usize) -> &'static str {
    let t = t();
    match at {
        0 => t.s("building_sentry", "Sentry Gun"),
        1 => t.s("building_dispenser", "Dispenser"),
        2 => t.s("building_entrance", "Teleporter Entrance"),
        _ => t.s("building_exit", "Teleporter Exit"),
    }
}

impl Over {
    pub(super) fn build_menu(&self, state: &State, destroy: bool) -> Html {
        let t = t();
        let Some((local, engineer)) = state.local.as_ref().and_then(|l| Some((l, l.engineer.as_ref()?))) else {
            return html! {};
        };
        let metal = engineer.metal;
        let label = if destroy { t.s("pda_destroy", "Destroy") } else { t.s("pda_build", "Build") };
        let hint = match (self.touch, destroy) {
            (true, true) => t.s("pda_destroy_hint_touch", "Tap a building to demolish it").into(),
            (true, false) => {
                t.with("pda_build_hint_touch", "Metal: {{metal}} · Tap a building to build it", &[("metal", &metal)])
            }
            (false, true) => t.s("pda_destroy_hint", "Press 1–4 to demolish a building").into(),
            (false, false) => t.with("pda_build_hint", "Metal: {{metal}} · Press 1–4 to build", &[("metal", &metal)]),
        };
        html! {
            div class={ "tf2g-pda tf2g-team-" (local.team) } data-key="build" role="group" aria-label=(label) {
                div class="tf2g-pda-row" {
                    @for (at, slot) in SLOTS.iter().enumerate() {
                        @let built = (slot.of)(engineer).exists;
                        @let cost = object_cost(slot.kind);
                        @let short = metal < f64::from(cost);
                        @let disabled = if destroy { !built } else { built || short };
                        @let note = match (destroy, built) {
                            (true, false) => Some(t.s("pda_not_built", "Not built")),
                            (false, true) => Some(t.s("pda_built", "Already built")),
                            (false, false) if short => Some(t.s("pda_need_metal", "Need more metal")),
                            _ => None,
                        };
                        button type="button" class="tf2g-pda-item" aria-disabled=(disabled)
                            data-do=[(!disabled).then(|| press(Msg::Pick(at + 1)))] {
                            span class="tf2g-card-key" { (at + 1) }
                            span class="tf2g-class-ph" aria-hidden="true" {}
                            span { (building_name(at)) }
                            @if !destroy { span class="tf2g-pda-cost" { (t.with("pda_cost", "{{n}} metal", &[("n", &cost)])) } }
                            @if let Some(note) = note { span class="tf2g-pda-note" { (note) } }
                        }
                    }
                }
                div class="tf2g-pda-foot tf2g-shadow" { (hint) }
            }
        }
    }

    pub(super) fn disguise_menu(&self, state: &State) -> Html {
        let t = t();
        let Some(local) = &state.local else { return html! {} };
        let team = self.disguise_team(local);
        let (key, english) = if self.touch {
            ("pda_disguise_team_touch", "Disguising as {{team}} — tap to switch team")
        } else {
            ("pda_disguise_team", "Disguising as {{team}} — press - to switch team")
        };
        html! {
            div class={ "tf2g-pda tf2g-team-" (team) } data-key="disguise" role="group" aria-label=(t.s("pda_disguise", "Disguise")) {
                div class="tf2g-pda-row" {
                    @for (at, class) in CLASS_MENU_ORDER.iter().enumerate() {
                        @let name = class_label(*class);
                        button type="button" class={ "tf2g-pda-item tf2g-team-" (team) } data-do=(press(Msg::Pick(at + 1))) {
                            span class="tf2g-card-key" { (at + 1) }
                            span class="tf2g-class-ph" aria-hidden="true" { (name.chars().take(1).collect::<String>()) }
                            span { (name) }
                        }
                    }
                }
                button type="button" class="tf2g-pda-foot tf2g-menu-item tf2g-shadow" data-do=(press(Msg::Swap)) {
                    (t.with(key, english, &[("team", &team_label(team))]))
                }
            }
        }
    }
}
