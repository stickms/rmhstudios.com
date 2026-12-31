//! A plain HUD: health, ammunition, the hill's clocks and who killed whom. The game's own HUD is `tf2-hud`'s.

use kit::{Html, html};
use tf2_client::hud::State;
use tf2_client::hud::state::clock;

pub fn view(state: &State) -> Html {
    let local = state.local.as_ref();
    let box_ = "absolute rounded bg-black/70 px-4 py-2 text-white";
    html! {
        div class="pointer-events-none absolute inset-0 font-bold" {
            div class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 text-2xl text-white" aria-hidden="true" { "+" }
            @if let Some(koth) = &state.round.koth {
                div class={ (box_) " top-2 left-1/2 flex -translate-x-1/2 gap-4" } {
                    span { "RED " (clock(koth.red)) }
                    span { "BLU " (clock(koth.blue)) }
                }
            }
            @if let Some(local) = local {
                div class={ (box_) " bottom-4 left-4 text-3xl" } data-health { (local.health.round()) }
                @if let Some(seconds) = local.respawn_in {
                    div class={ (box_) " top-1/3 left-1/2 -translate-x-1/2" } { "Respawn in " (seconds.ceil()) }
                } @else {
                    div class={ (box_) " right-4 bottom-4 text-3xl" } data-ammo {
                        @if local.ammo.clip >= 0.0 { (local.ammo.clip) " / " }
                        (local.ammo.reserve)
                    }
                }
            }
            div class="absolute top-14 right-2 flex flex-col items-end gap-1 text-sm" {
                @for kill in &state.killfeed {
                    div class="rounded bg-black/70 px-2 py-1 text-white" {
                        @if let Some(by) = &kill.attacker { (by.name) } " [" (kill.weapon_name) "] " (kill.victim.name)
                    }
                }
            }
        }
    }
}
