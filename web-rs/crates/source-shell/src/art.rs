//! What is drawn: icons, and the pictures behind Half-Life 2's and Portal's menus (`components/sp-game/source-art.tsx`).

use kit::{Html, html};
use tf2_client::Game;

use crate::SHELL;
use crate::tables::Art;

/// Markup that is a table's.
fn drawn(markup: &'static str) -> Html {
    Html::from_already_escaped(markup.to_owned())
}

/// One of the icons that the TF2 pages have not (`tables.ts`).
pub fn icon(id: &str, class: &str) -> Html {
    let shape = SHELL.icons.iter().find(|icon| &*icon.id == id).map_or("", |icon| icon.shape.0);
    html! {
        svg class=(class) viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (drawn(shape)) }
    }
}

fn art(game: Game) -> &'static Art {
    if game == Game::Portal { &SHELL.portal } else { &SHELL.hl2 }
}

/// The game's logo has an outline of its own, so it reads on any ground.
pub fn logo(game: Game) -> &'static str {
    if game == Game::Portal { "/images/games/logos/portal.svg" } else { "/images/games/logos/half-life-2.svg" }
}

/// The game's console background over a drawn scene. `src` is empty until there is one.
pub fn backdrop(game: Game, src: &str) -> Html {
    html! {
        div class="gui-backdrop" aria-hidden="true" {
            div class="gui-scene" { (drawn(art(game).scene.0)) }
            // One that fails goes, and the scene is there (`data-next`, tf2-ui).
            @if !src.is_empty() { img class="gui-background" src=(src) alt="" data-next="" data-key=(src); }
            @if game == Game::Portal {
                span class="gui-ring gui-ring-blue" {}
                span class="gui-ring gui-ring-orange" {}
            }
            div class="gui-vignette" {}
        }
    }
}

/// The mark in a dialog's title: the lambda, or the two rings.
pub fn glyph(game: Game) -> Html {
    drawn(art(game).glyph.0)
}

/// A chapter that has no picture.
pub fn chapter(game: Game) -> Html {
    drawn(art(game).chapter.0)
}
