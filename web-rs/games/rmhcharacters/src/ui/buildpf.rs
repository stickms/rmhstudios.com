//! Pathfinder 2e (Remaster) build: ancestry, heritage, background, class, boosts, skills, feats; and the level up.

use kit::act;
use maud::{Html, html};

use super::edit::ancestry_boosts;
use super::widgets::{self, Choose, S, V, chip, field, muted, option, section, select, stepper, tc, warn_if};
use super::{AdviceMsg, App, Edit, Msg, dialog, editor};
use crate::engine::dnd5e::signed;
use crate::engine::pf2e as p2;
use crate::engine::types::*;

fn edit(e: Edit) -> String {
    act(&Msg::Edit(e))
}

fn cap(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn choose() -> Html {
    html! { option value="" { (tc().s("common.choose", "Choose…")) } }
}

fn app_select(value: &str, label: &str, missing: Option<bool>, msg: Edit, options: Html) -> Html {
    let warn = missing.is_some_and(|m| m);
    let class = [widgets::select_class(true), warn_if(warn)].concat();
    select(Choose { class: &class, value, label, invalid: warn, msg: Msg::Edit(msg), options })
}

pub fn view(app: &App, c: &Pf2eCharacter) -> Html {
    let t = tc();
    let d = crate::engine::data::pf2e();
    let ancestry = p2::ancestry_of(c);
    let bg = p2::background_of(c);
    let klass = p2::class_of(c);
    let mods = p2::attribute_mods(c);
    let partial = p2::partial_boosts(c);
    let (fixed, free) = ancestry_boosts(c);

    let free_slots = if c.boosts.ancestry_alt_free {
        2
    } else {
        ancestry.map_or(0, |a| a.boosts.iter().filter(|b| &***b == "free").count())
    };
    let need_ancestry = usize::from(c.ancestry_id.is_empty())
        + usize::from(c.heritage_id.is_empty())
        + free_slots.saturating_sub(free.len());
    let need_background = usize::from(c.background_id.is_empty())
        + usize::from(!c.background_id.is_empty() && c.boosts.background.len() < 2);
    let subclass = c.subclass_id.as_deref().unwrap_or("");
    let tradition = c.spells.tradition.as_deref().unwrap_or("");
    let chooses_tradition = klass.and_then(|k| k.spellcasting.as_ref()).is_some_and(|s| &*s.tradition == "choice");
    let need_class = usize::from(c.class_id.is_empty())
        + usize::from(klass.is_some() && c.boosts.class.0.is_none())
        + usize::from(klass.is_some_and(|k| !k.subclasses.is_empty()) && subclass.is_empty())
        + usize::from(chooses_tradition && tradition.is_empty());
    let boosts_at = |level: i32| c.boosts.levels.get(&level.to_string()).cloned().unwrap_or_default();
    let need_boosts = p2::BOOST_LEVELS.iter().filter(|&&l| l <= c.level && boosts_at(l).len() < 4).count();
    let allowance = klass.map_or(0, |k| {
        k.trained_skills.len() as i32
            + k.additional_skills
            + mods[Ability::Int].max(0)
            + bg.map_or(0, |b| b.skills.len() as i32)
    });
    let slots = p2::feat_slots(c, c.level);
    let increases = p2::skill_increase_levels(c, c.level);
    let increase_at = |level: i32| c.skill_increases.get(&level.to_string()).map_or("", String::as_str);

    // ── Ancestry ──
    let ancestry_body = html! {
        div class="flex flex-col gap-3" {
            (app_select(&c.ancestry_id, t.s("bp.ancestryLabel", "Ancestry"), Some(c.ancestry_id.is_empty()), Edit::Ancestry("$value".into()), html! {
                (choose())
                @for a in d.ancestries.iter() { (option(&a.id, &c.ancestry_id, a.name)) }
            }))
            @if let Some(a) = ancestry {
                (muted("", t.with("bp.ancestryStats", "{{hp}} HP · {{size}} · {{speed}} ft · {{senses}}",
                    &[("hp", &a.hp), ("size", &&*a.size), ("speed", &a.speed), ("senses", &a.senses.as_deref().unwrap_or(""))])))
                (field(t.s("bp.heritage", "Heritage"), app_select(&c.heritage_id, "", Some(c.heritage_id.is_empty()), Edit::Heritage("$value".into()), html! {
                    (choose())
                    optgroup label=(a.name) { @for h in a.heritages.iter() { (option(&h.id, &c.heritage_id, h.name)) } }
                    optgroup label=(t.s("bp.versatile", "Versatile heritages")) {
                        @for h in d.versatile_heritages.iter() { (option(&h.id, &c.heritage_id, h.name)) }
                    }
                })))
                @if let Some(h) = p2::heritage_of(c) { (muted("", &*h.text)) }
                div class="flex flex-wrap items-center gap-2" {
                    span class="text-sm font-medium text-app-text-muted" { (t.s("bp.ancestryBoosts", "Ancestry boosts")) }
                    @for f in &fixed { span class="rounded-app-sm border border-app-border px-2 py-1 text-sm" { "+ " (f.name()) } }
                    @for i in 0..free_slots {
                        @let value = free.get(i).map_or("", |a| a.word());
                        select class={ (widgets::NATIVE_SELECT) " w-auto" (warn_if(value.is_empty())) } data-value=(value)
                            aria-invalid=[value.is_empty().then_some("true")]
                            aria-label=(t.with("bp.freeBoost", "Free boost {{n}}", &[("n", &(i + 1))]))
                            data-change=(edit(Edit::FreeBoost(i, "$value".into()))) {
                            option value="" { (t.s("bp.free", "Free…")) }
                            @for ab in ABILITIES.into_iter().filter(|ab| !fixed.contains(ab) && (free.get(i) == Some(ab) || !free.contains(ab))) {
                                option value=(ab.word()) selected[ab.word() == value] { "+ " (ab.name()) }
                            }
                        }
                    }
                    @if !c.boosts.ancestry_alt_free {
                        @for f in a.flaws.iter() { span class="rounded-app-sm border border-app-danger px-2 py-1 text-sm text-app-danger" { "− " (f.name()) } }
                    }
                }
                (chip(c.boosts.ancestry_alt_free, false, None, &Msg::Edit(Edit::AlternateBoosts), html! { (t.s("bp.altBoosts", "Use two free boosts and no flaw")) }))
            }
        }
    };

    // ── Background ──
    let background_label = t.s("bp.background", "Background");
    let background_body = html! {
        div class="flex flex-col gap-3" {
            (app_select(&c.background_id, background_label, Some(c.background_id.is_empty()), Edit::BackgroundPf("$value".into()), html! {
                (choose())
                @for b in d.backgrounds.iter() { (option(&b.id, &c.background_id, b.name)) }
            }))
            @if let Some(b) = bg {
                (muted("", &*b.text))
                @let skills = b.skills.iter().map(|s| cap(s)).collect::<Vec<_>>().join(", ");
                @let feat = p2::feat_by_id(Some(&b.feat_id)).map_or(&*b.feat_id, |f| &f.name);
                (muted("", t.with("bp.bgGrants", "Trained: {{skills}}, {{lore}} · Skill feat: {{feat}}",
                    &[("skills", &skills), ("lore", &&*b.lore), ("feat", &feat)])))
                div class="grid grid-cols-2 gap-3" {
                    @let first = c.boosts.background.first().map_or("", |a| a.word());
                    @let second = c.boosts.background.get(1).map_or("", |a| a.word());
                    (field(t.s("bp.bgBoost1", "Boost (one of two)"), app_select(first, "", None, Edit::BackgroundBoost("$value".into()), html! {
                        @for a in b.boosts.iter() { (option(a.word(), first, a.name())) }
                    })))
                    (field(t.s("bp.bgBoost2", "Free boost"), app_select(second, "", Some(second.is_empty()), Edit::BackgroundFree("$value".into()), html! {
                        option value="" { (t.s("bp.free", "Free…")) }
                        @for a in ABILITIES.into_iter().filter(|a| a.word() != first) { (option(a.word(), second, a.name())) }
                    })))
                }
            }
        }
    };

    // ── Class ──
    let class_label = t.s("bp.class", "Class");
    let class_body = html! {
        div class="flex flex-col gap-3" {
            (app_select(&c.class_id, class_label, Some(c.class_id.is_empty()), Edit::Class("$value".into()), html! {
                (choose())
                @for k in d.classes.iter() { (option(&k.id, &c.class_id, k.name)) }
            }))
            @if let Some(k) = klass {
                (muted("", t.with("bp.classStats", "{{hp}} + Con HP per level · key attribute {{key}}",
                    &[("hp", &k.hp), ("key", &k.key_ability.iter().map(|a| a.name()).collect::<Vec<_>>().join(" or "))])))
                @if k.key_ability.len() > 1 {
                    @let value = c.boosts.class.0.map_or("", Ability::word);
                    (field(t.s("bp.key", "Key attribute (class boost)"), app_select(value, "", Some(value.is_empty()), Edit::KeyAbility("$value".into()), html! {
                        (choose())
                        @for a in k.key_ability.iter() { (option(a.word(), value, a.name())) }
                    })))
                }
                @if !k.subclasses.is_empty() {
                    (field(k.subclass_label.as_deref().unwrap_or_else(|| t.s("bp.option", "Class option")),
                        app_select(subclass, "", Some(subclass.is_empty()), Edit::SubclassPf("$value".into()), html! {
                            (choose())
                            @for s in k.subclasses.iter() { (option(&s.id, subclass, s.name)) }
                        })))
                }
                @if let Some(s) = k.subclasses.iter().find(|s| *s.id == *subclass) { (muted("", &*s.text)) }
                @if chooses_tradition {
                    (field(t.s("bp.tradition", "Tradition"), app_select(tradition, "", Some(tradition.is_empty()), Edit::Tradition("$value".into()), html! {
                        (choose())
                        @for x in ["arcane", "divine", "occult", "primal"] { (option(x, tradition, cap(x))) }
                    })))
                }
                (field(t.s("bp.deity", "Deity or philosophy (optional)"), html! {
                    input data-slot="input" class=(widgets::INPUT) value=(c.choices.get("deity").map_or("", String::as_str))
                        data-input=(edit(Edit::Choice("deity".into(), "$value".into())));
                }))
            }
        }
    };

    // ── Attributes ──
    let attributes_body = html! {
        div class="mb-3 grid grid-cols-6 gap-1 text-center" {
            @for a in ABILITIES {
                div class="rmhc-stat" {
                    div class="text-xs text-app-text-muted" { (a.word().to_uppercase()) }
                    div class="font-mono text-lg tabular-nums" { (signed(mods[a])) @if partial.contains(&a) { "½" } }
                }
            }
        }
        @for level in p2::BOOST_LEVELS.into_iter().filter(|&l| l <= c.level) {
            @let chosen = boosts_at(level);
            div class="border-b border-app-border py-2 last:border-b-0" data-key=(level) {
                p class="mb-2 flex items-center gap-2 text-sm text-app-text-muted" {
                    (t.with("bp.boostsAt", "Level {{lvl}}: four boosts ({{n}}/4)", &[("lvl", &level), ("n", &chosen.len())]))
                    (widgets::needs(chosen.len() < 4))
                }
                div class="flex flex-wrap gap-2" {
                    @for a in ABILITIES {
                        (chip(chosen.contains(&a), !chosen.contains(&a) && chosen.len() >= 4, None,
                            &Msg::Edit(Edit::LevelBoost(level, a)), html! { (a.name()) }))
                    }
                }
            }
        }
        (muted("mt-2", t.s("bp.partialRule", "After 1st level a boost to a +4 or higher modifier is a partial boost (½); two make +1.")))
    };

    // ── Skills ──
    let add_lore = t.s("bp.addLore", "Add a Lore (e.g. Warfare)");
    let skills_body = html! {
        @if let Some(k) = klass {
            @let trained = k.trained_skills.iter().map(|s| cap(s)).collect::<Vec<_>>().join(", ");
            (muted("mb-2", t.with("bp.skillHint", "{{name}}: {{fixed}} plus {{n}} + Int modifier more.",
                &[("name", &&*k.name), ("fixed", &if trained.is_empty() { "—".to_owned() } else { trained }), ("n", &k.additional_skills)])))
        }
        div class="flex flex-wrap gap-2" {
            @for s in PF2E_SKILLS {
                (chip(c.trained_skills.iter().any(|x| x == s), false, None, &Msg::Edit(Edit::Trained(s.into())),
                    html! { (cap(s)) " " (p2::RANK_LETTER[p2::skill_rank(c, s).clamp(0, 4) as usize]) }))
            }
        }
        div class="mt-3" {
            div class="mb-2 flex flex-wrap gap-2" {
                @for l in &c.lores {
                    button type="button" data-slot="button" data-key=(l) class=(widgets::btn(V::Ghost, S::Xs)) data-do=(edit(Edit::RemoveLore(l.clone())))
                        aria-label=(t.with("story.removeLanguage", "Remove {{name}}", &[("name", l)])) { (l) " ×" }
                }
            }
            form class="flex gap-2" {
                (editor::draft_input(app, "lore", add_lore))
                (widgets::submit(V::Default, &Msg::Edit(Edit::AddLore), false, html! { (t.s("inv.add", "Add")) }))
            }
        }
        @if !increases.is_empty() {
            div class="mt-4 flex flex-col" {
                p class="mb-1 text-sm font-medium text-app-text-muted" { (t.s("bp.increases", "Skill increases")) }
                @for &level in &increases {
                    @let value = increase_at(level);
                    div class="flex items-center gap-3 border-b border-app-border py-1.5 last:border-b-0" data-key=(level) {
                        span class="w-16 font-mono text-xs text-app-text-muted" { (t.with("bp.lvl", "Lvl {{n}}", &[("n", &level)])) }
                        (app_select(value, &t.with("bp.increaseAt", "Skill increase at level {{n}}", &[("n", &level)]), Some(value.is_empty()),
                            Edit::SkillIncrease(level, "$value".into()), html! {
                                (choose())
                                @for s in PF2E_SKILLS.into_iter().chain(c.lores.iter().map(String::as_str)) { (option(s, value, cap(s))) }
                            }))
                    }
                }
                (muted("mt-1", t.s("bp.increaseRule", "Expert from level 2, master from 7, legendary from 15.")))
            }
        }
    };

    // ── Feats ──
    let chosen = |slot: &str| {
        c.feats.iter().find(|f| f.slot == slot).filter(|f| {
            f.feat_id.as_deref().is_some_and(|x| !x.is_empty())
                || f.custom_name.as_deref().is_some_and(|x| !x.is_empty())
        })
    };
    let feats_body = html! {
        ul class="flex flex-col" {
            @for slot in &slots {
                @let choice = c.feats.iter().find(|f| f.slot == slot.slot);
                @let feat = choice.and_then(|f| p2::feat_by_id(f.feat_id.as_deref()));
                @let missing = chosen(&slot.slot).is_none();
                @let custom = choice.and_then(|f| f.custom_name.as_deref());
                @let value = choice.and_then(|f| f.feat_id.as_deref()).unwrap_or(if custom.is_some() { "__custom" } else { "" });
                li class="flex flex-col gap-1.5 border-b border-app-border py-2.5 last:border-b-0" data-key=(slot.slot) {
                    span class="text-sm text-app-text-muted" {
                        span class="font-mono text-xs" { (t.with("bp.lvl", "Lvl {{n}}", &[("n", &slot.level)])) }
                        " · " (slot.label) " " (widgets::needs(missing))
                    }
                    (app_select(value, &format!("{} {}", slot.label, slot.level), Some(missing), Edit::Feat(slot.slot.clone(), "$value".into()), html! {
                        (choose())
                        @for f in p2::eligible_feats(c, slot) {
                            option value=(f.id) selected[*f.id == *value] {
                                (f.name) " (" (f.level) ")" @if &*f.kind == "archetype" { " · " (f.owner.as_deref().unwrap_or("")) }
                            }
                        }
                        (option("__custom", value, t.s("bp.customFeat", "Another book (write in)")))
                    }))
                    @if let (Some(custom), true) = (custom, choice.is_none_or(|f| f.feat_id.as_deref().unwrap_or("").is_empty())) {
                        input data-slot="input" class=(widgets::INPUT) value=(custom) placeholder=(t.s("bp.featName", "Feat name"))
                            aria-label=(t.s("bp.featName", "Feat name")) data-input=(edit(Edit::FeatName(slot.slot.clone(), "$value".into())));
                    }
                    @if let Some(f) = feat {
                        (muted("", html! {
                            @if let Some(a) = f.actions.as_deref().filter(|a| !a.is_empty()) { "[" (a) "] " }
                            @if let Some(p) = f.prerequisites.as_deref().filter(|p| !p.is_empty()) { (t.s("bp.prereq", "Prerequisites")) ": " (p) ". " }
                            (f.text)
                        }))
                    }
                }
            }
        }
    };

    let level_label = t.s("bp.level", "Level");
    let missing_slots = slots.iter().filter(|s| chosen(&s.slot).is_none()).count();
    let need_skills = (allowance.max(0) as usize).saturating_sub(c.trained_skills.len())
        + increases.iter().filter(|&&l| increase_at(l).is_empty()).count();
    html! {
        div class="rmhc-columns" {
            div {
                (section(t.s("bp.ancestry", "Ancestry and heritage"), need_ancestry, "", html! {}, ancestry_body))
                (section(background_label, need_background, "", html! {}, background_body))
                (section(class_label, need_class, "", stepper(level_label, c.level, 1, 20, |n| Msg::Edit(Edit::Level(n))), class_body))
            }
            div {
                (section(t.s("bp.attributes", "Attribute boosts"), need_boosts, "", html! {}, attributes_body))
                (section(t.s("bp.skills", "Skills"), need_skills, "", html! {
                    span class="font-mono text-xs text-app-text-muted" {
                        (t.with("b5.picks", "{{used}} / {{max}} chosen", &[("used", &c.trained_skills.len()), ("max", &allowance)]))
                    }
                }, skills_body))
                (section(t.s("bp.feats", "Feats"), missing_slots, "", html! {}, feats_body))
            }
        }
    }
}

pub fn levelled(c: &Pf2eCharacter) -> Option<Pf2eCharacter> {
    let p = p2::preview_level_up(c)?;
    let mut next = c.clone();
    next.level = p.new_level;
    next.base.hp.current += f64::from(p.hp_gain);
    Some(next)
}

pub fn level_up(c: &Pf2eCharacter) -> Html {
    let t = tc();
    let p = p2::preview_level_up(c);
    dialog::shell(
        "max-w-lg",
        "rmhc-dialog-title",
        html! {
            (dialog::header(&t.with("lu.title", "Level up to {{n}}", &[("n", &(c.level + 1))]),
                Some(t.s("lu.bodyPf", "Here is what the next level grants. Make the choices on the Build tab afterwards."))))
            @if let Some(p) = &p {
                div class="flex flex-col gap-2 text-sm" {
                    (muted("", t.with("lu.hpGain", "+{{n}} Hit Points.", &[("n", &p.hp_gain)])))
                    @for f in &p.features {
                        p class="border-b border-app-border pb-1.5" {
                            span class="font-medium text-app-text" { (f.name) "." } " "
                            span class="text-app-text-muted" { (f.text) }
                        }
                    }
                    @if !p.improvements.is_empty() {
                        @let list = p.improvements.iter().map(|i| format!("{} → {}", i.stat, p2::RANK_NAMES[i.rank.clamp(0, 4) as usize])).collect::<Vec<_>>().join(", ");
                        (muted("", t.with("lu.improve", "Proficiency increases: {{list}}", &[("list", &list)])))
                    }
                    @if !p.slots.is_empty() {
                        @let list = p.slots.iter().map(|s| s.label).collect::<Vec<_>>().join(", ");
                        (muted("", t.with("lu.feats", "New feats: {{list}}", &[("list", &list)])))
                    }
                    @if p.skill_increase { (muted("", t.s("lu.skill", "A skill increase."))) }
                    @if p.attribute_boosts { (muted("", t.s("lu.boosts", "Four attribute boosts."))) }
                    @if p.new_spell_rank { (muted("", t.s("lu.rank", "A new spell rank and its slots."))) }
                }
            } @else {
                (muted("", t.s("lu.max", "This character is level 20.")))
            }
            (dialog::footer(html! {
                (widgets::button(V::Ghost, S::Default, &Msg::Advice(AdviceMsg::LevelUp), html! { (t.s("lu.ask", "Ask the advisor")) }))
                (widgets::button_off(V::Primary, S::Default, &Msg::Editor(editor::Msg::LevelApply), p.is_none(), html! { (t.s("lu.apply", "Level up")) }))
            }))
        },
    )
}
