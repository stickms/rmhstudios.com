//! Looks, bought with the town's money (`Wardrobe.tsx`). The turntable is part of the 3D scene, which is React's.

use kit::{Html, act, html, number};

use super::words::t;
use super::{Msg, Town};
use crate::engine::data::SKINS;
use crate::engine::ids::SkinId;

const TIERS: [&str; 5] = ["common", "uncommon", "rare", "epic", "legendary"];

fn tier_name(tier: &str) -> &'static str {
    let t = t();
    match tier {
        "common" => t.s("tier-common", "Common"),
        "uncommon" => t.s("tier-uncommon", "Uncommon"),
        "rare" => t.s("tier-rare", "Rare"),
        "epic" => t.s("tier-epic", "Epic"),
        _ => t.s("tier-legendary", "Legendary"),
    }
}

pub fn view(town: &Town) -> Html {
    let t = t();
    let me = town.player();
    let money = me.map_or(0, |p| p.money);
    let worn = me.map(|p| p.skin);
    let shown = town.picked.or(worn).unwrap_or(SkinId::Citizen);
    let preview = t.with("wardrobe-preview", "Preview of {{name}}", &[("name", &shown.def().name)]);
    html! {
        section class="hw-panel hw-panel--tall" aria-label=(t.s("wardrobe-title", "Wardrobe")) {
            h2.hw-panel__title { (t.s("wardrobe-title", "Wardrobe")) }
            div.hw-preview role="img" aria-label=(preview) {}
            @for tier in TIERS {
                div data-key=(tier) {
                    h3 class={ "hw-panel__sub hw-tier hw-tier--" (tier) } { (tier_name(tier)) }
                    ul.hw-list {
                        @for &id in SkinId::ALL.iter().filter(|id| SKINS[id.index()].tier.0 == tier) {
                            @let def = &SKINS[id.index()];
                            li.hw-row data-key=(id.word()) {
                                button.hw-name type="button" aria-pressed=(shown == id)
                                    data-do=(act(&Msg::Pick(id))) {
                                    (def.name)
                                }
                                @if worn == Some(id) {
                                    span.hw-muted { (t.s("skin-worn", "Wearing")) }
                                } @else if me.is_some_and(|p| p.owned_skins.contains(&id)) {
                                    button.hw-small type="button" data-do=(act(&Msg::SetSkin(id))) {
                                        (t.s("skin-wear", "Wear"))
                                    }
                                } @else {
                                    button.hw-small type="button" disabled[money < def.price]
                                        data-do=(act(&Msg::BuySkin(id))) {
                                        (t.s("skin-buy", "Buy")) " · " (number(def.price as f64))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
