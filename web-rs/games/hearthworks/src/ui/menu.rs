//! The front screen (`MainMenu.tsx`, `SaveStatus.tsx`). Playing together and the account's copy are React's.

use kit::{Html, act, html};

use super::art::{art, classed, icon};
use super::words::{saves, t};
use super::{Hot, Msg, Town};

pub fn view(town: &Town) -> Html {
    let t = t();
    let hot = town.hot.map(|hot| match hot {
        Hot::Start => "start",
        Hot::Quit => "quit",
    });
    html! {
        div.hw-menu data-hot=[hot] data-over=(act(&Msg::Hot(None))) {
            (art("backdrop"))
            section.app-screen.hwm-screen aria-label=(t.s("menu-aria", "Hearthworks main menu")) {
                div.hwm-col {
                    header.hwm-head {
                        img.hwm-logo src="/images/games/logos/hearthworks.webp" alt="Hearthworks" width="1024"
                            height="265";
                        p.hwm-tag { (t.s("menu-tagline", "Found a town. Plan it from above.")) }
                    }
                    nav.hwm-navwrap aria-label=(t.s("menu-nav", "Menu")) {
                        ul.hwm-nav {
                            li {
                                button class="hwm-item hwm-item--primary" type="button" data-do=(act(&Msg::Play))
                                    data-over=(act(&Msg::Hot(Some(Hot::Start)))) disabled[!town.loaded] {
                                    span.hwm-item__badge aria-hidden="true" {
                                        (icon(if town.has_save { "House" } else { "Hammer" }, 20))
                                    }
                                    span.hwm-item__text {
                                        span.hwm-item__label {
                                            @if town.has_save { (t.s("menu-continue", "Continue")) }
                                            @else { (t.s("menu-start", "Start building")) }
                                        }
                                    }
                                    (classed("ChevronRight", 18, "hwm-item__go"))
                                }
                            }
                            li {
                                button.hwm-item type="button" data-do=(act(&Msg::Quit))
                                    data-over=(act(&Msg::Hot(Some(Hot::Quit)))) {
                                    span.hwm-item__badge aria-hidden="true" { (icon("LogOut", 20)) }
                                    span.hwm-item__text { span.hwm-item__label { (t.s("quit", "Quit")) } }
                                    (classed("ChevronRight", 18, "hwm-item__go"))
                                }
                            }
                        }
                        p.hwm-save role="status" {
                            @if !town.loaded {
                                (saves().s("where-checking", "Checking your account…"))
                            } @else if town.member.is_none() {
                                (saves().s(
                                    "where-guest",
                                    "Saved on this device. Sign in to keep this town on your account.",
                                ))
                            } @else {
                                (saves().s("where-device", "Saved on this device"))
                            }
                        }
                    }
                    p.hwm-fig { (t.s("menu-fig", "Fig. — Bird’s-eye view of a château and formal garden")) }
                }
                (art("stage"))
            }
            (art("front"))
        }
    }
}
