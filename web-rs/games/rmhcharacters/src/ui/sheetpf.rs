//! The computed Pathfinder 2e sheet (hit points, hero points, dying and conditions) and its spells.

use kit::act;
use maud::{Html, html};

use super::widgets::{self, PickerItem, S, V, chip, muted, section, stat_row, stepper, tc};
use super::{App, Edit, Msg, rolls};
use crate::engine::conditions::PF2E_CONDITIONS;
use crate::engine::dnd5e as d5;
use crate::engine::pending::pending;
use crate::engine::pf2e as p2;
use crate::engine::types::*;

fn number(n: f64) -> String {
    kit::js::short(n)
}

fn letter(rank: i32) -> &'static str {
    p2::RANK_LETTER[rank.clamp(0, 4) as usize]
}

pub fn view(app: &App, c: &Pf2eCharacter, read_only: bool) -> Html {
    let t = tc();
    let mods = p2::attribute_mods(c);
    let partial = p2::partial_boosts(c);
    let max_hp = p2::max_hp(c);
    let ac = p2::armor_class(c);
    let per = p2::perception(c);
    let klass = p2::class_of(c);
    let bulk = p2::bulk(c);
    let roll = |spec: rolls::Spec, label: String| rolls::button(spec, label, read_only);

    let save_row = |key: &'static str, label: &str| {
        let s = p2::save(c, key);
        stat_row(
            &format!("{label} ({})", letter(s.rank)),
            roll(rolls::Spec::save(label, key, s.bonus), d5::signed(s.bonus)),
            "",
        )
    };

    let defenses = html! {
        (stat_row(&format!("{} ({})", t.s("s5.ac", "Armor Class"), letter(ac.rank)), html! { (ac.value) }, &ac.formula))
        (stat_row(t.s("s5.hp", "Hit Points"), html! {
            (number(c.base.hp.current)) " / " (max_hp) @if c.base.hp.temp != 0.0 { " (+" (number(c.base.hp.temp)) ")" }
        }, ""))
        (save_row("fortitude", t.s("sp.fort", "Fortitude")))
        (save_row("reflex", t.s("sp.ref", "Reflex")))
        (save_row("will", t.s("sp.will", "Will")))
        (stat_row(&format!("{} ({})", t.s("sp.perception", "Perception"), letter(per.rank)),
            roll(rolls::Spec::perception(per.bonus), d5::signed(per.bonus)),
            p2::ancestry_of(c).and_then(|a| a.senses.as_deref()).unwrap_or("")))
        (stat_row(t.s("sp.classDc", "Class DC"), html! { (p2::class_dc(c).value) }, ""))
        (stat_row(t.s("s5.speed", "Speed"), html! { (p2::speed(c)) " ft" }, ""))
        (stat_row(t.s("sp.bulk", "Bulk"), html! { (number(bulk.carried)) " / " (bulk.encumbered) },
            &t.with("sp.bulkMax", "Encumbered above {{e}}, maximum {{m}}", &[("e", &bulk.encumbered), ("m", &bulk.max)])))
    };

    let tracker = || {
        type Counter = (&'static str, i32, i32, fn(i32) -> Edit);
        let counters: [(Counter, &str); 5] = [
            (("temp", c.base.hp.temp as i32, 999, Edit::TempHp), t.s("s5.temp", "Temporary HP")),
            (("heroPoints", c.hero_points, 3, Edit::HeroPoints), t.s("sp.hero", "Hero Points")),
            (
                ("focusPoints", c.focus_points, p2::focus_points_max(c).max(0), Edit::FocusPoints),
                t.s("sp.focus", "Focus Points"),
            ),
            (("dying", c.dying, 4, Edit::Dying), t.s("sp.dying", "Dying")),
            (("wounded", c.wounded, 4, Edit::Wounded), t.s("sp.wounded", "Wounded")),
        ];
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
                div class="mt-3 grid gap-3 sm:grid-cols-2" {
                    @for ((key, value, max, msg), label) in counters {
                        div class="flex items-center justify-between gap-2 text-sm text-app-text-muted" data-key=(key) {
                            (label)
                            (stepper(label, value, 0, max, |n| Msg::Edit(msg(n))))
                        }
                    }
                }
                div class="mt-3 flex flex-wrap gap-2" {
                    (chip(c.shield_raised, false, None, &Msg::Edit(Edit::Shield), html! { (t.s("sp.raise", "Shield raised")) }))
                    (widgets::button(V::Ghost, S::Default, &Msg::Edit(Edit::Rest), html! { (t.s("sp.rest", "Rest 8 hours")) }))
                    (widgets::button(V::Ghost, S::Default, &Msg::Edit(Edit::Refocus), html! { (t.s("sp.refocus", "Refocus")) }))
                }
            },
        )
    };

    let conditions = html! {
        @if read_only {
            @let on: Vec<&str> = c.base.conditions.iter().map(String::as_str).filter(|x| PF2E_CONDITIONS.contains(x)).collect();
            (muted("", if on.is_empty() { "—".to_owned() } else { on.join(", ") }))
        } @else {
            div class="flex flex-wrap gap-2" {
                @for cond in PF2E_CONDITIONS {
                    (chip(c.base.conditions.iter().any(|x| x == cond), false, None, &Msg::Edit(Edit::Condition(cond.into())), html! { (cond) }))
                }
            }
        }
    };

    let strikes = html! {
        @for (index, s) in p2::strikes(c).iter().enumerate() {
            (stat_row(&s.name, html! {
                span class="inline-flex flex-wrap items-center justify-end gap-2" {
                    @for (i, &bonus) in s.attack.iter().enumerate() {
                        (roll(rolls::Spec::strike(&s.name, bonus, &s.damage, i + 1, index), d5::signed(bonus)))
                    }
                    (roll(rolls::Spec::damage(&s.name, &s.damage, index), s.damage.clone()))
                }
            }, &s.traits))
        }
    };

    let features: Vec<(&str, &str, i32)> = p2::ancestry_of(c)
        .map(|a| a.features.iter().map(|f| (&*f.name, &*f.text, 1)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain(p2::heritage_of(c).map(|h| (&*h.name, &*h.text, 1)))
        .chain(
            klass
                .into_iter()
                .flat_map(|k| k.features.iter().filter(|f| f.level <= c.level).map(|f| (&*f.name, &*f.text, f.level))),
        )
        .collect();

    html! {
        div class="flex flex-col gap-2" {
            div class="rmhc-abilities" {
                @for a in ABILITIES {
                    div class="rmhc-stat" {
                        div class="text-xs font-medium text-app-text-muted" { (a.name()) }
                        div class="font-mono text-2xl tabular-nums text-app-text" {
                            (roll(rolls::Spec::check(a, mods[a]), d5::signed(mods[a])))
                            @if partial.contains(&a) { "½" }
                        }
                    }
                }
            }
            div class="rmhc-columns" {
                div {
                    (section(t.s("sp.defense", "Defenses"), 0, "", html! {}, defenses))
                    @if !read_only { (tracker()) }
                    (section(t.s("s5.conditions", "Conditions"), 0, "", html! {}, conditions))
                    (section(t.s("sp.strikes", "Strikes"), 0, "", html! {}, strikes))
                }
                div {
                    (section(t.s("s5.skills", "Skills"), 0, "", html! {}, html! {
                        @for s in p2::skill_lines(c) {
                            @let note = if s.armor_penalty != 0 { t.with("sp.armorPenalty", "armor {{n}}", &[("n", &s.armor_penalty)]).into_owned() } else { String::new() };
                            (stat_row(&format!("{} ({})", s.name, letter(s.rank)),
                                roll(rolls::Spec::skill(&s.name, &s.id, s.bonus), d5::signed(s.bonus)), &note))
                        }
                    }))
                    @if !read_only {
                        (section(t.s("s5.check", "Rules check"), 0, "rmhc-noprint", html! {}, widgets::issues(&p2::validate(c))))
                    }
                    (section(t.s("sp.featsTitle", "Feats"), 0, "", html! {}, html! {
                        ul class="flex flex-col" {
                            @for f in &c.feats {
                                @let feat = p2::feat_by_id(f.feat_id.as_deref());
                                li class="border-b border-app-border py-2 text-sm last:border-b-0" {
                                    span class="font-medium text-app-text" {
                                        (feat.map_or(f.custom_name.as_deref().unwrap_or(""), |x| &x.name))
                                    } " "
                                    span class="font-mono text-xs text-app-text-muted" { (f.slot) }
                                    @if let Some(feat) = feat { p class="text-app-text-muted" { (feat.text) } }
                                }
                            }
                        }
                    }))
                    (section(t.s("sp.classFeatures", "Class and ancestry features"), 0, "", html! {}, html! {
                        ul class="flex flex-col" {
                            @for (name, text, level) in &features {
                                li class="border-b border-app-border py-2 text-sm last:border-b-0" {
                                    span class="font-medium text-app-text" { (name) } " "
                                    span class="font-mono text-xs text-app-text-muted" { (level) }
                                    p class="text-app-text-muted" { (text) }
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
                        @if klass.is_none() { (muted("", t.s("sp.noClass", "Choose a class on the Build tab."))) }
                    }))
                }
            }
        }
    }
}

pub fn spells(app: &App, c: &Pf2eCharacter) -> Html {
    let t = tc();
    let d = crate::engine::data::pf2e();
    let casting = p2::spellcasting(c);
    let title = t.s("pfs.title", "Spellcasting");
    let rank_word = |n: i32| t.with("pfs.rank", "Rank {{n}}", &[("n", &n)]);
    let focus: Vec<PickerItem> = d
        .spells
        .iter()
        .filter(|s| s.focus == Some(true) && s.owner.as_ref().is_none_or(|o| o.is_empty() || **o == *c.class_id))
        .map(|s| {
            let heightened = s.heightened.as_ref().map(|h| format!("\n\n{h}")).unwrap_or_default();
            PickerItem {
                id: s.id.to_string(),
                name: s.name.to_string(),
                meta: format!("{} · {}", s.owner.as_deref().unwrap_or(""), s.actions),
                text: format!("{}{heightened}", s.text),
            }
        })
        .collect();
    html! {
        div class="flex flex-col gap-2" {
            @if let Some(sc) = &casting {
                (section(title, pending(&Character::Pf2e(c.clone())).spells.max(0) as usize, "", html! {}, html! {
                    (stat_row(&t.with("pfs.tradition", "{{tradition}} {{type}} ({{rank}})",
                            &[("tradition", &sc.tradition), ("type", &sc.kind), ("rank", &p2::RANK_NAMES[sc.rank.clamp(0, 4) as usize])]),
                        html! { (t.with("pfs.dc", "DC {{dc}} · {{attack}} attack", &[("dc", &sc.dc), ("attack", &d5::signed(sc.attack))])) }, ""))
                    (stat_row(&t.with("pfs.cantrips", "Cantrips (heightened to rank {{r}})", &[("r", &sc.max_rank)]), html! { (sc.cantrips) }, ""))
                    @for (i, &n) in sc.slots.iter().enumerate() {
                        @if n != 0 {
                            @let rank = i + 1;
                            @let label = rank_word(rank as i32);
                            @let used = c.spells.slots_used.get(&rank.to_string()).copied().unwrap_or(0);
                            div class="flex items-center justify-between border-b border-app-border py-2 last:border-b-0" {
                                span class="text-sm text-app-text-muted" { (label) }
                                div class="flex items-center gap-1.5" role="group" aria-label=(label) {
                                    @for j in 0..n {
                                        (widgets::checkbox(j < used, Some(&format!("{label} {}", j + 1)),
                                            &Msg::Edit(Edit::RankUsed(rank, if j < used { j } else { j + 1 }))))
                                    }
                                }
                            }
                        }
                    }
                }))
                @let book = if sc.kind == "prepared" { t.s("pfs.book", "Spellbook / prepared list") } else { t.s("pfs.repertoire", "Repertoire") };
                (section(book, 0, "", html! {}, html! {
                    (muted("mb-2", t.with("pfs.listHint", "Spells of the {{tradition}} tradition up to rank {{r}}.",
                        &[("tradition", &sc.tradition), ("r", &sc.max_rank)])))
                    @let list = {
                        let mut all: Vec<_> = d.spells.iter()
                            .filter(|s| s.focus != Some(true) && s.traditions.iter().any(|x| x.to_lowercase() == sc.tradition) && s.rank <= sc.max_rank)
                            .collect();
                        all.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.name.cmp(&b.name)));
                        all.into_iter().map(|s| {
                            let rank = if s.rank == 0 { t.s("sp5.cantrip", "Cantrip").into() } else { rank_word(s.rank) };
                            let traits = s.traits.iter().map(|x| &**x).collect::<Vec<_>>().join(", ");
                            let facts: Vec<String> = [("Range", &s.range), ("Area", &s.area), ("Targets", &s.targets), ("Defense", &s.defense), ("Duration", &s.duration)]
                                .iter()
                                .filter_map(|(name, v)| v.as_deref().filter(|v| !v.is_empty()).map(|v| format!("{name} {v}")))
                                .collect();
                            let heightened = s.heightened.as_ref().map(|h| format!("\n\n{h}")).unwrap_or_default();
                            PickerItem {
                                id: s.id.to_string(),
                                name: s.name.to_string(),
                                meta: format!("{rank} · {} · {traits}", s.actions),
                                text: format!("{}\n\n{}{heightened}", facts.join(" · "), s.text),
                            }
                        }).collect::<Vec<_>>()
                    };
                    (widgets::picker("known", &list, &c.spells.known, app.picker_state("known"),
                        t.s("sp5.search", "Search spells by name or school"), t.s("sp5.noMatch", "No spells match."),
                        |id| Msg::Edit(Edit::Known(id.into()))))
                }))
            } @else {
                (section(title, 0, "", html! {}, muted("", t.s("pfs.none",
                    "This class does not cast spells. Focus spells from a class feature or an archetype go below."))))
            }
            (section(t.s("pfs.focus", "Focus spells"), 0, "",
                html! { span class="font-mono text-xs text-app-text-muted" { (t.with("pfs.pool", "Pool {{n}}", &[("n", &p2::focus_points_max(c))])) } },
                widgets::picker("focus", &focus, &c.spells.focus_spells, app.picker_state("focus"),
                    t.s("pfs.focusSearch", "Search focus spells"),
                    t.s("pfs.noFocus", "No focus spells for this class in the data set. Add one under Story → Homebrew."),
                    |id| Msg::Edit(Edit::FocusSpell(id.into())))))
        }
    }
}
