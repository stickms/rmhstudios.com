//! The computed D&D 5e sheet with the trackers used at the table, its class resources, spells and short rest.
//! `read_only` is the game master's view of a shared sheet: no tracker, no toggles, no rules check, no roll buttons.

use kit::{act, use_t};
use maud::{Html, html};

use super::widgets::{self, PickerItem, S, V, chip, muted, section, stat_row, stepper, tc};
use super::{App, Edit, Msg, dialog, rolls};
use crate::engine::conditions::DND5E_CONDITIONS;
use crate::engine::dnd5e as d5;
use crate::engine::pending::pending;
use crate::engine::rest;
use crate::engine::types::*;

/// The short rest dialog.
#[derive(Clone, Default)]
pub struct Rest {
    /// Hit Dice to spend, by die.
    pub counts: Vec<(i32, i32)>,
    pub busy: bool,
    /// Each die's healing, once rested.
    pub done: Option<Vec<i32>>,
    /// Dice still to be rolled by the server.
    pub queue: Vec<i32>,
    pub totals: Vec<i32>,
    pub rolled: Vec<(i32, i32)>,
}

fn number(n: f64) -> String {
    kit::js::short(n)
}

pub fn view(app: &App, c: &Dnd5eCharacter, read_only: bool) -> Html {
    let t = tc();
    let scores = d5::ability_scores(c);
    let level = d5::total_level(c);
    let pb = d5::proficiency_bonus(level);
    let saves = d5::save_proficiencies(c);
    let max_hp = d5::max_hp(c);
    let ac = d5::armor_class(c);
    let skills = d5::skill_lines(c);
    let perception = skills.iter().find(|s| s.id == "perception").map_or(0, |s| s.bonus);
    let dice = d5::hit_dice(c);
    let total_dice: i32 = dice.iter().map(|x| x.count).sum();
    let roll = |spec: rolls::Spec, label: String| rolls::button(spec, label, read_only);
    let save_word = t.s("s5.save", "Save");

    let combat = html! {
        (stat_row(t.s("s5.ac", "Armor Class"), html! { (ac.value) }, &ac.formula))
        (stat_row(t.s("s5.hp", "Hit Points"), html! {
            (number(c.base.hp.current)) " / " (max_hp) @if c.base.hp.temp != 0.0 { " (+" (number(c.base.hp.temp)) ")" }
        }, ""))
        @let initiative = d5::initiative(c);
        (stat_row(t.s("s5.init", "Initiative"), roll(rolls::Spec::initiative(initiative), d5::signed(initiative)), ""))
        (stat_row(t.s("s5.speed", "Speed"), html! { (d5::speed(c)) " ft" }, ""))
        (stat_row(t.s("s5.pb", "Proficiency Bonus"), html! { (d5::signed(pb)) }, ""))
        (stat_row(t.s("s5.passive", "Passive Perception"), html! { (10 + perception) }, ""))
        (stat_row(t.s("s5.hitDice", "Hit Dice"), html! { (total_dice - c.hit_dice_used) " / " (total_dice) },
            &dice.iter().map(|x| format!("{}d{}", x.count, x.die)).collect::<Vec<_>>().join(" + ")))
    };

    let tracker = || {
        let temp = t.s("s5.temp", "Temporary HP");
        let spent = t.s("s5.hitDiceUsed", "Hit Dice spent");
        let successes = t.s("s5.successes", "Death save successes");
        let failures = t.s("s5.failures", "Failures");
        let exhaustion = t.s("s5.exhaustion", "Exhaustion");
        let counter = |label: &str, value: i32, max: i32, msg: fn(i32) -> Edit| {
            html! {
                div class="flex items-center gap-2 text-sm text-app-text-muted" {
                    (label)
                    (stepper(label, value, 0, max, |n| Msg::Edit(msg(n))))
                }
            }
        };
        section(
            t.s("s5.tracker", "Hit point tracker"),
            0,
            "rmhc-noprint",
            html! {},
            html! {
                div class="flex flex-wrap items-end gap-2" {
                    input data-slot="input" type="number" min="0" class=(widgets::cn(widgets::INPUT, "w-24")) value=(app.draft("amount"))
                        aria-label=(t.s("s5.amount", "Amount")) data-input=(act(&Msg::Draft("amount".into(), "$value".into())));
                    (widgets::button(V::Default, S::Default, &Msg::Edit(Edit::Hp(-1)), html! { (t.s("s5.damage", "Damage")) }))
                    (widgets::button(V::Default, S::Default, &Msg::Edit(Edit::Hp(1)), html! { (t.s("s5.heal", "Heal")) }))
                    (widgets::button(V::Ghost, S::Default, &Msg::Edit(Edit::FullHp), html! { (t.s("s5.full", "Full")) }))
                }
                div class="mt-3 flex flex-wrap gap-4" {
                    (counter(temp, c.base.hp.temp as i32, 999, Edit::TempHp))
                    (counter(spent, c.hit_dice_used, total_dice, Edit::HitDiceUsed))
                }
                @if c.base.hp.current == 0.0 {
                    div class="mt-3 flex flex-wrap gap-4" {
                        (counter(successes, c.death_saves.successes, 3, Edit::DeathSuccesses))
                        (counter(failures, c.death_saves.failures, 3, Edit::DeathFailures))
                    }
                }
                div class="mt-3 flex flex-wrap items-center gap-4" {
                    (chip(c.heroic_inspiration, false, None, &Msg::Edit(Edit::Inspiration), html! { (t.s("s5.inspiration", "Heroic Inspiration")) }))
                    (counter(exhaustion, c.exhaustion, 6, Edit::Exhaustion))
                    (widgets::button(V::Ghost, S::Default, &Msg::Edit(Edit::LongRest), html! { (t.s("s5.longRest", "Long Rest")) }))
                    (widgets::button(V::Ghost, S::Default, &Msg::Editor(super::editor::Msg::Rest), html! { (t.s("s5.shortRest", "Short Rest")) }))
                }
                @if c.exhaustion != 0 {
                    (muted("mt-2", t.with("s5.exhaustionRule", "Exhaustion: −{{n}} to every d20 test and −{{speed}} ft speed.",
                        &[("n", &(c.exhaustion * 2)), ("speed", &(c.exhaustion * 5))])))
                }
            },
        )
    };

    let conditions = html! {
        @if read_only {
            @let on: Vec<&str> = c.base.conditions.iter().map(String::as_str).filter(|x| DND5E_CONDITIONS.contains(x)).collect();
            (muted("", if on.is_empty() { "—".to_owned() } else { on.join(", ") }))
        } @else {
            div class="flex flex-wrap gap-2" {
                @for cond in DND5E_CONDITIONS {
                    (chip(c.base.conditions.iter().any(|x| x == cond), false, None, &Msg::Edit(Edit::Condition(cond.into())), html! { (cond) }))
                }
            }
        }
    };

    let attacks = html! {
        @for (i, a) in d5::attacks(c).iter().enumerate() {
            (stat_row(&a.name, html! {
                span class="inline-flex flex-wrap items-center justify-end gap-2" {
                    (roll(rolls::Spec::attack(&a.name, a.to_hit, &a.damage, i), d5::signed(a.to_hit)))
                    (roll(rolls::Spec::damage(&a.name, &a.damage, i), a.damage.clone()))
                }
            }, &a.notes))
        }
    };

    html! {
        div class="flex flex-col gap-2" {
            div class="rmhc-abilities" {
                @for a in ABILITIES {
                    @let m = d5::ability_mod(scores[a]);
                    @let save = m + if saves.contains(&a) { pb } else { 0 };
                    div class="rmhc-stat" {
                        div class="text-xs font-medium text-app-text-muted" { (a.name()) }
                        div class="font-mono text-2xl tabular-nums text-app-text" {
                            (roll(rolls::Spec::check(a, m), d5::signed(m)))
                        }
                        div class="font-mono text-xs text-app-text-muted" { (scores[a]) }
                        div class="mt-1 border-t border-app-border pt-1 font-mono text-xs text-app-text-muted" {
                            (save_word) " "
                            (roll(rolls::Spec::save(a.name(), a.word(), save), d5::signed(save)))
                            @if saves.contains(&a) { " ●" }
                        }
                    }
                }
            }
            div class="rmhc-columns" {
                div {
                    (section(t.s("s5.combat", "Combat"), 0, "", html! {}, combat))
                    @if !read_only { (tracker()) }
                    (section(t.s("s5.conditions", "Conditions"), 0, "", html! {}, conditions))
                    (section(t.s("s5.attacks", "Attacks"), 0, "", html! {}, attacks))
                    @if !d5::resources(c).is_empty() { (resources(c, read_only)) }
                }
                div {
                    (section(t.s("s5.skills", "Skills"), 0, "", html! {}, html! {
                        @for s in &skills {
                            @let mark = if s.proficient { if s.expertise { "◆ " } else { "● " } } else { "" };
                            (stat_row(&format!("{mark}{} ({})", s.name, s.ability.word().to_uppercase()),
                                roll(rolls::Spec::skill(s.name, s.id, s.bonus), d5::signed(s.bonus)), ""))
                        }
                    }))
                    @if !read_only {
                        (section(t.s("s5.check", "Rules check"), 0, "rmhc-noprint", html! {}, widgets::issues(&d5::validate(c))))
                    }
                    (section(t.s("s5.features", "Features and traits"), 0, "", html! {}, html! {
                        ul class="flex flex-col" {
                            @for f in d5::features(c) {
                                li class="border-b border-app-border py-2 text-sm last:border-b-0" {
                                    span class="font-medium text-app-text" { (f.name) } " "
                                    span class="font-mono text-xs text-app-text-muted" { (f.source) @if f.level > 1 { " " (f.level) } }
                                    p class="text-app-text-muted" { (f.text) }
                                }
                            }
                            @for e in &c.base.custom {
                                li class="border-b border-app-border py-2 text-sm last:border-b-0" {
                                    span class="font-medium text-app-text" { (e.name) } " "
                                    span class="font-mono text-xs text-app-text-muted" { (e.kind.as_deref().unwrap_or("")) }
                                    p class="rmhc-prose text-app-text-muted" { (e.text) }
                                }
                            }
                        }
                    }))
                }
            }
        }
    }
}

/// A counted resource shows what is left (with a stepper on the player's own sheet), the rest as figures.
fn resources(c: &Dnd5eCharacter, read_only: bool) -> Html {
    let t = use_t("character-resources");
    let tracked = rest::trackable_resources(c);
    // A counted resource two classes share (Channel Divinity) is one pool, so one row.
    let all = d5::resources(c);
    let rows: Vec<_> =
        all.iter().enumerate().filter(|(i, r)| all.iter().position(|x| x.name == r.name) == Some(*i)).collect();
    section(
        t.s("res.title", "Class resources"),
        0,
        "",
        html! {},
        html! {
            @for (_, r) in rows {
                @if let Some(counted) = tracked.iter().find(|x| x.name == r.name) {
                    @let left = rest::uses_left(c, counted);
                    div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 border-b border-app-border py-1.5 last:border-b-0" {
                        span class="min-w-0 flex-1 text-sm text-app-text-muted" {
                            (r.name)
                            span class="block text-xs" { (counted.recharge) }
                        }
                        span class="inline-flex items-center gap-2" {
                            span aria-live="polite" class="font-mono text-sm tabular-nums text-app-text" {
                                (t.with("res.left", "{{left}} of {{max}} left", &[("left", &left), ("max", &counted.max)]))
                            }
                            @if !read_only {
                                (stepper(&t.with("res.stepper", "Uses of {{name}} left", &[("name", &r.name)]), left, 0, counted.max,
                                    |n| Msg::Edit(Edit::Resource(r.name.to_owned(), n))))
                            }
                        }
                    }
                } @else {
                    (stat_row(r.name, html! { (r.value) }, r.recharge.unwrap_or("")))
                }
            }
        },
    )
}

pub fn rest_dialog(c: &Dnd5eCharacter, state: &Rest) -> Html {
    let t = use_t("character-resources");
    let pools = rest::hit_dice_left(c);
    let con = d5::ability_mod(d5::ability_scores(c)[Ability::Con]);
    let n: i32 = rest::spendable(c, &state.counts).iter().map(|s| s.1).sum();
    dialog::shell(
        "max-w-md",
        "rmhc-dialog-title",
        html! {
            (dialog::header(t.s("rest.title", "Short Rest"), Some(t.s("rest.description",
                "Spend Hit Dice to heal. Each die rolls with your Constitution modifier and gives at least 1. Short-rest resources and pact slots come back."))))
            @if let Some(done) = &state.done {
                div role="status" aria-live="polite" class="flex flex-col gap-1 text-sm text-app-text" {
                    @if !done.is_empty() {
                        p { (t.with("rest.healed", "You healed {{hp}} hit points.", &[("hp", &done.iter().sum::<i32>())])) }
                        p class="font-mono text-xs text-app-text-muted" { (done.iter().map(ToString::to_string).collect::<Vec<_>>().join(" + ")) }
                    } @else {
                        p { (t.s("rest.rested", "You took a short rest.")) }
                    }
                }
            } @else {
                div class="flex flex-col" {
                    @for p in &pools {
                        div class="flex flex-wrap items-center justify-between gap-2 border-b border-app-border py-2 last:border-b-0" {
                            span class="min-w-0 text-sm text-app-text" {
                                (t.with("rest.pool", "d{{die}}: {{left}} of {{total}} left", &[("die", &p.die), ("left", &p.left), ("total", &p.count)]))
                            }
                            (stepper(&t.with("rest.spend", "Spend d{{die}} Hit Dice", &[("die", &p.die)]),
                                state.counts.iter().find(|x| x.0 == p.die).map_or(0, |x| x.1).min(p.left), 0, p.left,
                                |v| Msg::Roll(rolls::Msg::RestCount(p.die, v))))
                        }
                    }
                    (muted("mt-2", t.with("rest.modifier", "Constitution modifier: {{mod}}", &[("mod", &d5::signed(con))])))
                }
            }
            (dialog::footer(html! {
                @if state.done.is_some() {
                    (widgets::button(V::Primary, S::Default, &Msg::Dialog(dialog::Msg::Close), html! { (t.s("rest.close", "Close")) }))
                } @else {
                    (widgets::button_off(V::Ghost, S::Default, &Msg::Dialog(dialog::Msg::Close), state.busy, html! { (t.s("rest.cancel", "Cancel")) }))
                    (widgets::button_off(V::Primary, S::Default, &Msg::Roll(rolls::Msg::RestRun), state.busy, html! {
                        @if state.busy { (super::icons::loader2("animate-spin")) }
                        @if n > 0 { (t.with("rest.roll", "Roll {{n}} and rest", &[("n", &n)])) }
                        @else { (t.s("rest.take", "Rest without rolling")) }
                    }))
                }
            }))
        },
    )
}

fn slot_boxes(total: i32, used: i32, label: &str, msg: impl Fn(i32) -> Edit) -> Html {
    html! {
        div class="flex items-center gap-1.5" role="group" aria-label=(label) {
            @for i in 0..total {
                (widgets::checkbox(i < used, Some(&format!("{label} {}", i + 1)), &Msg::Edit(msg(if i < used { i } else { i + 1 }))))
            }
        }
    }
}

pub fn spells(app: &App, c: &Dnd5eCharacter) -> Html {
    let t = tc();
    let d = crate::engine::data::dnd5e();
    let casters = d5::casters(c);
    let slots = d5::spell_slots(c);
    let pact = d5::pact_slots(c);
    let max_level = d5::max_spell_level(c);
    let always = d5::always_prepared_spells(c);
    let title = t.s("sp5.title", "Spellcasting");
    if casters.is_empty() {
        return section(title, 0, "", html! {}, muted("", t.s("sp5.none",
            "This character has no Spellcasting feature yet. Feats like Magic Initiate, or species traits, grant spells you can note under Story → Homebrew.")));
    }
    let level_word = |n: i32| t.with("sp5.level", "Level {{n}}", &[("n", &n)]);
    let needs = pending(&Character::Dnd5e(c.clone())).spells.max(0) as usize;
    html! {
        div class="flex flex-col gap-2" {
            (section(title, needs, "", html! {}, html! {
                @for k in &casters {
                    @let count = |cantrip: bool| c.spells.prepared.iter().filter(|id| d.spells.iter().any(|s| *s.id == **id && (s.level == 0) == cantrip && s.classes.iter().any(|x| **x == *k.casting.list))).count();
                    (stat_row(&format!("{} {} · {}", k.name, k.level, k.ability.name()),
                        html! { (t.with("sp5.dcAttack", "DC {{dc}} · {{attack}} to hit", &[("dc", &k.save_dc), ("attack", &d5::signed(k.attack))])) },
                        &t.with("sp5.counts", "Cantrips {{c}}/{{cmax}} · Prepared {{p}}/{{pmax}}",
                            &[("c", &count(true)), ("cmax", &k.cantrips), ("p", &count(false)), ("pmax", &k.prepared)])))
                }
            }))
            (section(t.s("sp5.slots", "Spell slots"), 0, "", html! {}, html! {
                @for (i, &n) in slots.iter().enumerate() {
                    @let label = level_word(i as i32 + 1);
                    div class="flex items-center justify-between border-b border-app-border py-2 last:border-b-0" {
                        span class="text-sm text-app-text-muted" { (label) }
                        (slot_boxes(n, c.spells.slots_used.get(i).copied().unwrap_or(0), &label, |u| Edit::SlotUsed(i, u)))
                    }
                }
                @if let Some(pact) = &pact {
                    div class="flex items-center justify-between py-2" {
                        span class="text-sm text-app-text-muted" { (t.with("sp5.pact", "Pact Magic (level {{n}})", &[("n", &pact.level)])) }
                        (slot_boxes(pact.slots, c.spells.pact_slots_used, t.s("sp5.pactShort", "Pact slot"), Edit::PactUsed))
                    }
                }
                @if slots.is_empty() && pact.is_none() { (muted("", t.s("sp5.noSlots", "No spell slots at this level."))) }
            }))
            @if !always.is_empty() {
                (section(t.s("sp5.always", "Always prepared"), 0, "", html! {}, muted("",
                    always.iter().map(|id| d5::spell_by_id(id).map_or(id.as_str(), |s| &s.name)).collect::<Vec<_>>().join(", "))))
            }
            @for k in &casters {
                @let list = {
                    let mut all: Vec<_> = d.spells.iter()
                        .filter(|s| s.classes.iter().any(|x| **x == *k.casting.list) && s.level <= max_level && !always.iter().any(|a| **a == *s.id))
                        .collect();
                    all.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
                    all.into_iter().map(|s| {
                        let level = if s.level == 0 { t.s("sp5.cantrip", "Cantrip").into() } else { level_word(s.level) };
                        let marks = [if s.concentration { " · C" } else { "" }, if s.ritual { " · R" } else { "" }].concat();
                        let higher = s.higher.as_ref().map(|h| format!("\n\n{h}")).unwrap_or_default();
                        PickerItem {
                            id: s.id.to_string(),
                            name: s.name.to_string(),
                            meta: format!("{level} · {} · {}{marks}", s.school, s.casting_time),
                            text: format!("{} · {} · {}\n\n{}{higher}", s.range, s.components, s.duration, s.text),
                        }
                    }).collect::<Vec<_>>()
                };
                @let key = format!("spells-{}", k.class_id);
                (section(&t.with("sp5.listFor", "{{name}} spells", &[("name", &k.name)]), 0, "", html! {},
                    widgets::picker(&key, &list, &c.spells.prepared, app.picker_state(&key),
                        t.s("sp5.search", "Search spells by name or school"), t.s("sp5.noMatch", "No spells match."),
                        |id| Msg::Edit(Edit::Prepared(id.into())))))
            }
        }
    }
}
