//! The plain in-game HUD (`components/tf2-game/tf2/Tf2Hud.tsx` without a custom HUD): the panels over the view and the
//! scoreboard. The sheet is `tf2-game.css`, and the wrapper with `--u` is the shell's.

mod aim;
mod engineer;
mod feed;
mod layout;
mod meters;
mod objective;
mod round;
mod scores;
mod status;
mod words;

use kit::{Html, html};
use tf2_client::hud::State;
use tf2_client::settings::Settings;

use layout::Panels;

/// What the HUD needs besides the game's state and the size of the screen.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub settings: &'a Settings,
    /// The touch controls are on, and some panels make room for them.
    pub touch: bool,
    /// Top, right, bottom and left: what a notch or the home indicator takes.
    pub safe: [f64; 4],
    /// A menu is up, which hides the crosshair.
    pub menu: bool,
}

/// `w` and `h` are the whole game area. With `scores` up, every HUD panel is hidden.
pub fn view(state: &State, scores: bool, w: f64, h: f64, look: Look) -> Html {
    let panels = Panels::new(w, h, look);
    if scores {
        return html! {
            (feed::kills(&state.killfeed, &panels, true))
            (scores::view(state))
        };
    }
    let local = state.local.as_ref();
    let alive = local.is_some_and(|l| l.alive);
    let zoomed = local.is_some_and(|l| l.alive && l.conditions.zoomed);
    let team = local.map_or(0, |l| l.team);
    let dead = local.is_some_and(|l| !l.alive && l.team >= 2);
    let playing = local.filter(|l| l.team >= 2 && l.cls > 0);
    let hidden = look.menu || zoomed || !alive || local.is_some_and(|l| l.conditions.taunting);
    html! {
        @if zoomed { (aim::scope(local.and_then(|l| l.meters.sniper_charge), w, h)) }
        @if state.mvm.is_none() { (objective::view(&state.round, team, &panels)) }
        (feed::kills(&state.killfeed, &panels, false))
        (round::messages(state, &panels))
        @if let Some(local) = playing {
            @if local.alive { (status::health(local, &panels, look.settings.reduced_flashing)) }
            (meters::view(local, &panels))
            (round::disguise(local, &panels))
            @if local.alive && let Some(own) = &local.engineer { (engineer::view(own, local.team, &panels)) }
        }
        @if let Some(local) = local { (round::respawn(state, local)) }
        @if dead && let Some(freeze) = &state.freezecam { (round::freeze(freeze, &panels)) }
        @if let Some(target) = &state.target { (feed::target(target, &panels)) }
        @if let Some(win) = &state.round.win { (round::win(win, &panels)) }
        @if alive && !zoomed { (aim::damage(&state.damage_numbers, look.settings)) }
        @if !hidden { (aim::crosshair(look.settings)) }
    }
}
