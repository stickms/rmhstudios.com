//! What opens over the game: how to play, the deck, the codex and the pause. Escape closes it, and the kit keeps the
//! keyboard inside.

use kit::js::{short, sort_few};
use kit::{Html, act, html, use_t};

use super::card::{Look, card};
use super::{Forge, Msg, NS, Overlay, Screen, Tab, art, label, screens};
use crate::engine::balance;
use crate::engine::combat::effective;
use crate::engine::data::{self, TEXTS, WAVES, Wave};
use crate::engine::state::Timing;

fn frame(title: &str, wide: bool, inside: Html) -> Html {
    let t = use_t(NS);
    html! {
        div class="sf-modal" role="dialog" aria-modal="true" aria-label=(title) {
            div .sf-modal-box .is-wide[wide] {
                div class="sf-modal-head" {
                    h2 class="sf-title" { (title) }
                    button type="button" class="sf-iconbtn" data-do=(act(&Msg::Close)) aria-label=(t.s("close", "Close")) {
                        (art::icon("close", 18.0, art::INK))
                    }
                }
                div class="sf-modal-body" { (inside) }
            }
        }
    }
}

impl Forge {
    pub(super) fn modal(&self, overlay: Overlay) -> Html {
        let t = use_t(NS);
        match overlay {
            Overlay::Help => self.help(),
            Overlay::Codex(tab) => codex(tab),
            Overlay::Deck => {
                let mut deck: Vec<_> = self.run.iter().flat_map(|run| &run.deck).collect();
                sort_few(&mut deck, |inst| inst.id);
                frame(
                    &t.with("deck.title", "Your deck ({{n}})", &[("n", &deck.len())]),
                    true,
                    html! {
                        div class="sf-card-grid sf-card-grid-dense" {
                            @for inst in deck {
                                (card(&effective(inst), &Look { up: inst.up, grid: true, key: Some(inst.uid), ..Look::default() }))
                            }
                        }
                    },
                )
            }
            Overlay::Pause => frame(
                t.s("pause.title", "Paused"),
                false,
                html! {
                    div class="sf-pause" {
                        button type="button" class="sf-btn sf-btn-hot" data-do=(act(&Msg::Close)) {
                            (t.s("pause.resume", "Resume"))
                        }
                        button type="button" class="sf-btn" data-do=(act(&Msg::ToMenu)) {
                            (t.s("pause.save-quit", "Save and return to menu"))
                        }
                        button type="button" class="sf-btn sf-btn-ghost" data-do=(act(&Msg::Abandon)) {
                            (t.s("pause.abandon", "Abandon run"))
                        }
                    }
                },
            ),
        }
    }

    fn help(&self) -> Html {
        let t = use_t(NS);
        let part = |title: &str, text: &str, more: Html| {
            html! { section { h3 class="sf-subtitle" { (title) } p { (text) } (more) } }
        };
        let (perfect, good) = (short(balance::timing_mult(Timing::Perfect)), short(balance::timing_mult(Timing::Good)));
        frame(
            t.s("help.title", "How to play"),
            false,
            html! {
                div class="sf-help" {
                    (part(t.s("help.goal-h", "The climb"), t.s("help.goal", "Three acts, each a board of chips: fights, elites, events, shops, the Cooling Bay and caches. Beat the act boss to go deeper. Win a run to open the next Ascension."), html! {}))
                    (part(t.s("help.phrase-h", "The phrase"), t.s("help.phrase", "Each turn the signal shows a phrase of waveforms. A card whose waveform matches the next slot lands on the phrase: it is multiplied and builds Heat. Finish the phrase to fire a Forge Burst at every enemy."), html! {
                        ul class="sf-wave-legend" {
                            @for wave in WAVES {
                                li {
                                    (art::wave(wave, 28, None, 2.4))
                                    span { (label(t, &["wave.", wave.word()].concat())) }
                                }
                            }
                            li { (art::wave(Wave::Any, 28, None, 2.4)) span { (t.s("wave.any", "Any waveform")) } }
                        }
                    }))
                    (part(t.s("help.timing-h", "Timed and Steady"), &t.with("help.timing", "Timed: play on the beat. Perfect x{{p}} and 2 Heat, Good x{{g}}, Late x1. Steady: no clock, every on-phrase card counts as Good (x{{g}}). Pick either when you start a run.", &[("p", &perfect), ("g", &good)]), html! {}))
                    (part(t.s("help.heat-h", "Heat, Burst and Vent"), &t.with("help.heat", "A Forge Burst deals {{base}} plus {{per}} per Heat to every enemy and spends the Heat. Or Vent once a turn: {{vent}} Block per Heat.", &[("base", &balance::BURST_BASE), ("per", &balance::BURST_PER_HEAT), ("vent", &balance::VENT_PER_HEAT)]), html! {}))
                    (part(t.s("help.static-h", "Static and Glitch"), t.s("help.static", "Each card played off the phrase adds 1 Static. When Static fills up it overloads: a Glitch card enters your discard for the rest of the fight."), html! {}))
                    (part(t.s("help.intents-h", "Intents and statuses"), t.s("help.intents", "Enemies show what they will do. Weak hits for less, Vulnerable takes more, Bleed loses HP each turn, Frail gains less Block, a Jammed enemy skips its move. Armor reduces every hit. Phased enemies take half from off-phrase cards."), html! {}))
                    (part(t.s("help.keys-h", "Keys"), t.s("help.keys", "1 to 9 play a card. V vents. E ends the turn. Q changes target. Tab and Enter work everywhere."), html! {}))
                    @if self.screen != Screen::Run {
                        button type="button" class="sf-btn sf-btn-cyan" data-do=(act(&Msg::Tutorial)) {
                            (t.s("help.replay-tutorial", "Play the tutorial"))
                        }
                    }
                }
            },
        )
    }
}

fn codex(tab: Tab) -> Html {
    let t = use_t(NS);
    let title = t.s("codex.title", "Codex");
    let (cards, relics, enemies) = (&data::CARDS.cards, &*data::RELICS, &data::ENEMIES.enemies);
    let tabs = [
        (Tab::Cards, t.with("codex.cards", "Cards ({{n}})", &[("n", &cards.len())])),
        (Tab::Relics, t.with("codex.relics", "Relics ({{n}})", &[("n", &relics.len())])),
        (Tab::Enemies, t.with("codex.enemies", "Enemies ({{n}})", &[("n", &enemies.len())])),
        (Tab::Ascension, t.s("codex.ascension", "Ascension").into()),
    ];
    frame(
        title,
        true,
        html! {
            div class="sf-seg" role="group" aria-label=(title) {
                @for (one, name) in &tabs {
                    button type="button" class="sf-seg-btn" aria-pressed=(*one == tab)
                        data-do=(act(&Msg::Open(Overlay::Codex(*one)))) { (name) }
                }
            }
            @match tab {
                Tab::Cards => div class="sf-card-grid sf-card-grid-dense" {
                    @for def in cards { (card(def, &Look { grid: true, ..Look::default() })) }
                },
                Tab::Relics => div class="sf-reward-list" {
                    @for def in relics {
                        div class="sf-relic-row" {
                            (screens::relic(&def.id, 40))
                            div class="sf-relic-row-text" {
                                b { (t.of(&format!("relic.{}.name", def.id), &def.name)) }
                                span { (t.of(&format!("relic.{}.text", def.id), &def.text)) }
                            }
                        }
                    }
                },
                Tab::Enemies => div class="sf-enemy-grid" {
                    @for def in enemies.iter().filter(|def| def.id != *"calibration_drone") {
                        @let tier = label(t, &["tier.", def.tier.word()].concat());
                        div class={ "sf-enemy-card sf-tier-" (def.tier.word()) } {
                            (art::enemy(def, 84, &["codex-", &def.id].concat()))
                            b { (t.of(&format!("enemy.{}.name", def.id), &def.name)) }
                            span class="sf-label" {
                                (t.with("codex.enemy-meta", "Act {{act}}, {{tier}}", &[("act", &def.act), ("tier", &tier)]))
                            }
                            span class="sf-muted" { (t.of(&format!("enemy.{}.lore", def.id), &def.lore)) }
                        }
                    }
                },
                Tab::Ascension => ol class="sf-asc-list" {
                    @for one in &TEXTS.ascension {
                        li {
                            b class="sf-mono" { "A" (one.level) } " " (t.of(&format!("asc.{}", one.level), &one.text))
                        }
                    }
                },
            }
        },
    )
}
