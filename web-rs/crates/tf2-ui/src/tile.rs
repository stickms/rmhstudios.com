//! An item of the game as its picture (`components/tf2-hud/loadout/ItemTile.tsx`).

use kit::{Html, html};
use tf2_loadout::catalog::{CatalogItem, CatalogPaint, synced_icon_url};

use crate::{icon, icons, t};

/// The letters a picture stands in for.
fn initials(name: &str) -> String {
    let plain: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    let mut words = plain.split(' ').filter(|word| !word.is_empty());
    let first = words.next().unwrap_or("?");
    let letters: String = match words.next() {
        Some(second) => first.chars().take(1).chain(second.chars().take(1)).collect(),
        None => first.chars().take(2).collect(),
    };
    letters.to_uppercase()
}

/// The picture from the game's own files, then Steam's, then that of the weapon a decorated one is; then its letters.
pub fn picture(item: &CatalogItem) -> Html {
    let base = item.decorated.as_ref().map(|decorated| synced_icon_url(decorated.base));
    let rest: Vec<String> = item.icon_url().into_iter().chain(base).collect();
    html! {
        img data-key={ "picture-" (item.id) } src=(synced_icon_url(item.id)) data-next=(rest.join(" ")) alt="" loading="lazy" decoding="async" draggable="false"
            class="size-full object-contain";
        span data-instead aria-hidden="true" class="tf2hud-title flex size-full items-center justify-center text-2xl tracking-wide text-app-text-dim" {
            (initials(&item.name))
        }
    }
}

fn inside(item: &CatalogItem, paint: Option<&CatalogPaint>) -> Html {
    let halloween = t().s("halloween-only", "Halloween only");
    html! {
        (picture(item))
        @if item.holiday {
            span title=(halloween) class="absolute start-1 top-1 inline-flex size-4 items-center justify-center rounded-full bg-app-bg text-app-accent" {
                (icon(icons::GHOST, "size-3"))
                span class="sr-only" { (halloween) }
            }
        }
        @if let Some(paint) = paint {
            span aria-hidden="true" class="absolute end-1 top-1 size-3 rounded-full border border-app-bg" style={ "background:" (paint.rgb) } {}
        }
    }
}

const TILE: &str =
    "relative block aspect-[5/4] w-full overflow-hidden rounded-app-sm border-2 border-app-border bg-app-bg p-1 ";

/// Its edge has the colour of the item's quality, its ground that of its tier. One that cannot be worn with another is
/// yellow; one with a tier is cut in two, so that neither is lost.
fn colours(item: &CatalogItem, clash: bool) -> String {
    const WARNING: &str = "color-mix(in srgb, var(--app-warning) 32%, var(--app-bg))";
    let mut out = String::new();
    if let Some(edge) = item.quality.accent() {
        out = ["border-color:", edge, ";"].concat();
    }
    match (item.rarity.map(|tier| tier.background()), clash) {
        (Some(tier), true) => {
            out.push_str(&["background-image:linear-gradient(135deg, ", WARNING, " 50%, ", &tier, " 50%)"].concat());
        }
        (Some(tier), false) => out.push_str(&["background-color:", &tier].concat()),
        (None, true) => out.push_str(&["background-color:", WARNING].concat()),
        (None, false) => {}
    }
    out
}

pub fn tile(item: &CatalogItem, paint: Option<&CatalogPaint>) -> Html {
    html! {
        span title=(item.name) style=(colours(item, false)) class=(TILE) { (inside(item, paint)) }
    }
}

/// A tile to press. `chosen` is None for one that is not one of several.
pub fn tile_button(
    item: &CatalogItem,
    paint: Option<&CatalogPaint>,
    label: &str,
    press: &str,
    chosen: Option<bool>,
    clash: bool,
) -> Html {
    let ring = if chosen == Some(true) { "ring-2 ring-app-accent " } else { "" };
    html! {
        button type="button" title=(item.name) aria-label=(label) aria-pressed=[chosen.map(|on| if on { "true" } else { "false" })]
            data-do=(press) style=(colours(item, clash))
            class={ (TILE) (ring) "transition-[box-shadow] duration-(--app-duration-fast) hover:ring-2 hover:ring-app-border-bright" } {
            (inside(item, paint))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn letters_stand_in_for_a_picture() {
        assert_eq!(["The Ghastly Gibus", "Übersaw", "'", "Fists of Steel"].map(initials), ["TG", "ÜB", "?", "FO"]);
    }
}
