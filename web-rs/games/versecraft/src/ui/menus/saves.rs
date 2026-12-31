//! The ten slots (`SaveLoadMenu.tsx`).

use kit::{Html, T, html};

use super::parts::backdrop;
use super::{Local, Msg, press, web};
use crate::engine::persistence::{format_playtime, slot};
use crate::engine::store::Store;

pub fn view(store: &Store, local: &Local, t: &T, save: bool) -> Html {
    let still = store.state.settings.reduced_motion == Some(true);
    html! {
        div class="vc-screen" data-key=(if save { "save" } else { "load" }) data-reduced-motion=[still.then_some("true")] {
            (backdrop(false, t))
            div class="vc-slots" {
                div class="vc-panel vc-slots__card" {
                    div class="vc-slots__head" {
                        h2 class="vc-slots__title" {
                            @if save { (t.s("save-game", "Save Game")) } @else { (t.s("load-game", "Load Game")) }
                        }
                        button type="button" class="vc-btn" data-do=(press(Msg::Back)) { (t.s("back", "Back")) }
                    }
                    @if let Some(message) = &local.slot_message {
                        p class="vc-slots__msg" role="status" { (message) }
                    }
                    ul class="vc-slot-list" {
                        @for (i, stored) in local.slots.iter().enumerate() {
                            @let held = stored.as_deref().and_then(slot);
                            @let number = t.with("slot-number", "Slot {{i}}", &[("i", &i)]);
                            @let auto = t.s("slot-auto", "Auto");
                            li class={ "vc-slot " (if held.is_some() { "" } else { "vc-slot--empty" }) } data-key={ "slot-" (i) } {
                                button type="button" class="vc-slot__main" data-do=(press(Msg::Slot(i))) {
                                    span class={ "vc-slot__badge " (if i == 0 { "vc-slot__badge--auto" } else { "" }) }
                                        aria-label=[(i != 0).then(|| number.to_string())] {
                                        @if i == 0 { (auto) } @else { (i) }
                                    }
                                    span class="vc-slot__body" {
                                        @if let Some(held) = &held {
                                            span class="vc-slot__name" { (held.player_name) }
                                            span class="vc-slot__meta" {
                                                (held.chapter_title) " | " (format_playtime(held.playtime)) " | "
                                                (web::stamp(held.timestamp))
                                            }
                                        } @else {
                                            span class="vc-slot__name" { @if i == 0 { (auto) } @else { (number) } }
                                            span class="vc-slot__meta" { (t.s("slot-empty", "Empty")) }
                                        }
                                    }
                                }
                                @if held.is_some() && save && i != 0 {
                                    button type="button" class="vc-slot__del" data-do=(press(Msg::Delete(i)))
                                        aria-label=(t.with("delete-slot", "Delete slot {{i}}", &[("i", &i)])) {
                                        (t.s("delete", "Del"))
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
