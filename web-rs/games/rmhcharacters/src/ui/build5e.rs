//! D&D 5e (2024) build: species, background, classes, abilities, improvements, skills, mastery; and the level up.

use kit::act;
use maud::{Html, html};

use super::edit::focus_of;
use super::widgets::{self, Choose, S, V, field, muted, option, select, tc, warn_if};
use super::{AdviceMsg, App, Edit, Msg, dialog, editor, icons};
use crate::engine::dnd5e as d5;
use crate::engine::types::*;

fn edit(e: Edit) -> String {
    act(&Msg::Edit(e))
}

fn skill_name(id: &str) -> &str {
    d5::DND5E_SKILLS.iter().find(|s| s.0 == id).map_or(id, |s| s.1)
}

fn choose() -> Html {
    html! { option value="" { (tc().s("common.choose", "Choose…")) } }
}

fn app_select(value: &str, label: &str, missing: Option<bool>, msg: Edit, options: Html) -> Html {
    let warn = missing.is_some_and(|m| m);
    let class = [widgets::select_class(true), warn_if(warn)].concat();
    select(Choose { class: &class, value, label, invalid: warn, msg: Msg::Edit(msg), options })
}

pub fn view(app: &App, c: &Dnd5eCharacter) -> Html {
    let t = tc();
    let d = crate::engine::data::dnd5e();
    let species = d5::species_of(&c.species_id);
    let bg = d5::background_of(&c.background_id);
    let scores = d5::ability_scores(c);
    let level = d5::total_level(c);

    let spread = {
        let mut all = c.background_increases.clone();
        all.sort_by_key(|a| *a as u8);
        all.dedup();
        all.len() == 3
    };
    let (plus2, plus1) = if spread { (None, None) } else { focus_of(&c.background_increases) };

    let is_background_skill = |s: &str| bg.is_some_and(|b| b.skills.iter().any(|x| &**x == s));
    let first = c.classes.first().and_then(|k| d5::class_of(&k.class_id));
    let class_picks = c.skills.iter().filter(|s| !is_background_skill(s)).count();
    let allowance = first.map_or(0, |k| k.skill_choices.count)
        + species.and_then(|s| s.skill_choice.as_ref()).map_or(0, |s| s.count)
        + if c.origin_feats.iter().any(|f| f == "skilled") { 3 } else { 0 };
    let mastery: i32 = c
        .classes
        .iter()
        .map(|k| {
            d5::class_of(&k.class_id)
                .and_then(|x| x.weapon_mastery.get((k.level - 1).max(0) as usize).copied())
                .unwrap_or(0)
        })
        .sum();
    let mastery = mastery.max(0) as usize;

    let extra_origin = c.origin_feats.iter().find(|f| bg.is_none_or(|b| ***f != *b.feat_id));
    let need_species = usize::from(c.species_id.is_empty())
        + usize::from(
            species.is_some_and(|s| s.options.is_some()) && c.species_option.as_deref().unwrap_or("").is_empty(),
        )
        + usize::from(species.is_some_and(|s| s.extra_origin_feat == Some(true)) && extra_origin.is_none());
    let subclass_missing = |k: &Dnd5eClassLevel| {
        k.subclass_id.as_deref().unwrap_or("").is_empty() && k.custom_subclass.as_deref().unwrap_or("").is_empty()
    };
    let need_classes = usize::from(c.classes.is_empty())
        + c.classes
            .iter()
            .filter(|k| d5::class_of(&k.class_id).is_some_and(|x| k.level >= x.subclass_level) && subclass_missing(k))
            .count();
    let slots = d5::asi_slots(c);
    let need_asi = slots
        .iter()
        .filter(|slot| {
            let Some(ch) = c.asi.iter().find(|a| a.slot == **slot) else { return true };
            if ch.kind == "asi" {
                return ch.abilities.as_ref().map_or(0, Vec::len) < 2;
            }
            match d5::feat_by_id(ch.feat_id.as_deref()) {
                Some(f) => !f.ability_increase.is_empty() && ch.feat_abilities.as_ref().is_none_or(Vec::is_empty),
                None => true,
            }
        })
        .count();
    let styles: Vec<&Dnd5eClassLevel> = c
        .classes
        .iter()
        .filter(|k| {
            d5::class_of(&k.class_id).is_some_and(|x| {
                x.features.iter().any(|f| f.name.to_lowercase().starts_with("fighting style") && f.level <= k.level)
            })
        })
        .collect();

    // ── Species ──
    let species_label = t.s("b5.species", "Species");
    let species_body = html! {
        div class="flex flex-col gap-3" {
            (app_select(&c.species_id, species_label, Some(c.species_id.is_empty()), Edit::Species("$value".into()), html! {
                (choose())
                @for s in d.species.iter() { (option(&s.id, &c.species_id, s.name)) }
            }))
            @if let Some(species) = species {
                div class="flex flex-wrap gap-3" {
                    @if species.sizes.len() > 1 {
                        (field(t.s("b5.size", "Size"), {
                            let size = c.size.clone().unwrap_or_else(|| species.sizes[0].to_string());
                            app_select(&size, "", None, Edit::Size("$value".into()), html! {
                                @for s in species.sizes.iter() { (option(s, &size, s)) }
                            })
                        }))
                    }
                    @if let Some(options) = &species.options {
                        @let value = c.species_option.as_deref().unwrap_or("");
                        (field(&options.label, app_select(value, "", Some(value.is_empty()), Edit::SpeciesOption("$value".into()), html! {
                            (choose())
                            @for o in options.choices.iter() { (option(&o.id, value, o.name)) }
                        })))
                    }
                }
                ul class="flex flex-col" {
                    @for tr in species.traits.iter() {
                        li class="border-b border-app-border py-1.5 text-sm last:border-b-0" {
                            span class="font-medium text-app-text" { (tr.name) "." } " "
                            span class="text-app-text-muted" { (tr.text) }
                        }
                    }
                }
                @if species.extra_origin_feat == Some(true) {
                    @let value = extra_origin.map_or("", String::as_str);
                    (field(t.s("b5.extraOrigin", "Extra Origin feat (Versatile)"), app_select(value, "", Some(value.is_empty()), Edit::ExtraOrigin("$value".into()), html! {
                        (choose())
                        @for f in d.feats.iter().filter(|f| &*f.category == "origin") { (option(&f.id, value, f.name)) }
                    })))
                }
            }
        }
    };

    // ── Background ──
    let bg_label = t.s("b5.background", "Background");
    let bg_body = html! {
        div class="flex flex-col gap-3" {
            (app_select(&c.background_id, bg_label, Some(c.background_id.is_empty()), Edit::Background5("$value".into()), html! {
                (choose())
                @for b in d.backgrounds.iter() { (option(&b.id, &c.background_id, b.name)) }
            }))
            @if let Some(bg) = bg {
                @let skills = bg.skills.iter().map(|s| skill_name(s)).collect::<Vec<_>>().join(", ");
                @let feat = d5::feat_by_id(Some(&bg.feat_id)).map_or(&*bg.feat_id, |f| &f.name);
                (muted("", t.with("b5.bgGrants", "Skills: {{skills}} · Tool: {{tool}} · Origin feat: {{feat}}",
                    &[("skills", &skills), ("tool", &&*bg.tool), ("feat", &feat)])))
                div class="flex flex-wrap gap-2" {
                    (widgets::chip(!spread, false, None, &Msg::Edit(Edit::BackgroundFocus), html! { (t.s("b5.focus", "+2 and +1")) }))
                    (widgets::chip(spread, false, None, &Msg::Edit(Edit::BackgroundSpread), html! { (t.s("b5.spread", "+1 to all three")) }))
                }
                @if !spread {
                    div class="grid grid-cols-2 gap-3" {
                        (field("+2", app_select(plus2.map_or("", Ability::word), "", None, Edit::PlusTwo("$value".into()), html! {
                            @for a in bg.abilities.iter() { (option(a.word(), plus2.map_or("", Ability::word), a.name())) }
                        })))
                        (field("+1", app_select(plus1.map_or("", Ability::word), "", None, Edit::PlusOne("$value".into()), html! {
                            @for a in bg.abilities.iter().filter(|&&a| Some(a) != plus2) { (option(a.word(), plus1.map_or("", Ability::word), a.name())) }
                        })))
                    }
                }
            }
        }
    };

    // ── Classes ──
    let classes_body = html! {
        ul class="flex flex-col" {
            @for (i, k) in c.classes.iter().enumerate() {
                @if let Some(klass) = d5::class_of(&k.class_id) {
                    li class="flex flex-col gap-2 border-b border-app-border py-3 last:border-b-0" data-key=(k.class_id) {
                        div class="flex flex-wrap items-center gap-3" {
                            span class="min-w-24 text-base font-medium text-app-text" { (klass.name) }
                            @if i == 0 { span class="font-mono text-xs text-app-text-muted" { (t.s("b5.starting", "starting class")) } }
                            span class="flex-1" {}
                            (widgets::stepper(&t.with("b5.classLevel", "{{name}} level", &[("name", &&*klass.name)]), k.level, 1,
                                20 - (level - k.level), |n| Msg::Edit(Edit::ClassLevel(k.class_id.clone(), n))))
                            button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(edit(Edit::RemoveClass(k.class_id.clone())))
                                aria-label=(t.with("b5.removeClass", "Remove {{name}}", &[("name", &&*klass.name)])) { (icons::trash2("")) }
                        }
                        @let sub = k.subclass_id.as_deref().filter(|s| !s.is_empty());
                        @let custom = k.custom_subclass.as_deref();
                        @if k.level >= klass.subclass_level {
                            div class="grid gap-2 sm:grid-cols-2" {
                                @let value = sub.unwrap_or(if custom.is_some_and(|s| !s.is_empty()) { "__custom" } else { "" });
                                (field(t.s("b5.subclass", "Subclass"), app_select(value, "", Some(subclass_missing(k)),
                                    Edit::Subclass5(k.class_id.clone(), "$value".into()), html! {
                                        (choose())
                                        @for s in klass.subclasses.iter() { (option(&s.id, value, s.name)) }
                                        (option("__custom", value, t.s("b5.customSubclass", "Another book (write in)")))
                                    })))
                                @if let (Some(custom), None) = (custom, sub) {
                                    (field(t.s("b5.customSubclassName", "Subclass name"), html! {
                                        input data-slot="input" class=(widgets::INPUT) value=(custom)
                                            data-input=(edit(Edit::CustomSubclass(k.class_id.clone(), "$value".into())));
                                    }))
                                }
                            }
                        } @else {
                            (muted("", t.with("b5.subclassAt", "Subclass at level {{level}}.", &[("level", &klass.subclass_level)])))
                        }
                        @if let Some(sub) = sub {
                            (muted("", klass.subclasses.iter().find(|s| &*s.id == sub).map_or("", |s| &s.summary)))
                        }
                    }
                }
            }
        }
        @if level < 20 {
            div class="mt-3" {
                @let label = if c.classes.is_empty() { t.s("b5.chooseClass", "Choose a class") } else { t.s("b5.multiclass", "Add a class (multiclass)") };
                (field(label, app_select("", "", Some(c.classes.is_empty()), Edit::AddClass("$value".into()), html! {
                    (choose())
                    @for k in d.classes.iter().filter(|k| !c.classes.iter().any(|x| *x.class_id == *k.id)) {
                        @let ok = c.classes.is_empty() || d5::meets_multiclass(c, k);
                        option value=(k.id) {
                            (k.name)
                            @if !ok {
                                @let join = if k.multiclass.any == Some(true) { " or " } else { " and " };
                                @let need = k.multiclass.abilities.iter().map(|a| a.word().to_uppercase()).collect::<Vec<_>>().join(join);
                                " — " (t.with("b5.prereq", "needs 13 {{abilities}}", &[("abilities", &need)]))
                            }
                        }
                    }
                })))
            }
        }
    };

    // ── Abilities ──
    let method = html! {
        select class={ (widgets::NATIVE_SELECT) " w-auto" } data-value=(c.ability_method) aria-label=(t.s("b5.method", "Generation method"))
            data-change=(edit(Edit::AbilityMethod("$value".into()))) {
            (option("standard", &c.ability_method, t.s("b5.standard", "Standard array")))
            (option("pointbuy", &c.ability_method, t.s("b5.pointbuy", "Point buy")))
            (option("roll", &c.ability_method, t.s("b5.roll", "Roll 4d6")))
            (option("manual", &c.ability_method, t.s("b5.manual", "Manual")))
        }
    };
    let abilities_body = html! {
        @if c.ability_method == "pointbuy" {
            @let spent = d5::point_buy_cost(&c.base_abilities).map_or("—".to_owned(), |n| n.to_string());
            (muted("mb-2", t.with("b5.points", "{{spent}} of 27 points spent", &[("spent", &spent)])))
        }
        @if c.ability_method == "roll" {
            button type="button" data-slot="button" class={ (widgets::btn(V::Default, S::Sm)) " mb-3" } data-do=(edit(Edit::RollAll)) {
                (icons::dices("")) " " (t.s("b5.rollAll", "Roll all six"))
            }
        }
        ul class="flex flex-col" {
            @for a in ABILITIES {
                @let base = c.base_abilities[a];
                li class="flex items-center gap-3 border-b border-app-border py-2 last:border-b-0" data-key=(a.word()) {
                    span class="w-28 text-sm font-medium text-app-text" { (a.name()) }
                    @if c.ability_method == "standard" {
                        @let value = base.to_string();
                        select class={ (widgets::NATIVE_SELECT) " w-24" } data-value=(value) aria-label=(a.name())
                            data-change=(edit(Edit::BaseAbility(a, "$value".into()))) {
                            @for n in d5::STANDARD_ARRAY { (option(&n.to_string(), &value, n)) }
                        }
                    } @else if c.ability_method == "pointbuy" {
                        (widgets::stepper(a.name(), base, 8, 15, |n| Msg::Edit(Edit::BaseAbility(a, n.to_string()))))
                    } @else {
                        input data-slot="input" type="number" min="1" max="30" class=(widgets::cn(widgets::INPUT, "w-24")) value=(base)
                            aria-label=(a.name()) data-change=(edit(Edit::BaseAbility(a, "$value".into())));
                    }
                    span class="flex-1" {}
                    span class="font-mono text-sm tabular-nums text-app-text" { (scores[a]) " (" (d5::signed(d5::ability_mod(scores[a]))) ")" }
                }
            }
        }
    };

    // ── Improvements ──
    let improvements = html! {
        ul class="flex flex-col" {
            @for slot in &slots {
                @let (class_id, at) = slot.split_once(':').unwrap_or((slot.as_str(), ""));
                @let choice = c.asi.iter().find(|a| a.slot == *slot);
                @let epic = at == "19";
                @let without = { let mut w = c.clone(); w.asi.retain(|a| a.slot != *slot); w };
                @let feats = d5::eligible_feats(&without, if epic { &["general", "epic-boon"] } else { &["general"] });
                @let feat = choice.and_then(|ch| d5::feat_by_id(ch.feat_id.as_deref()));
                li class="flex flex-col gap-2 border-b border-app-border py-3 last:border-b-0" data-key=(slot) {
                    span class="text-sm font-medium text-app-text" {
                        (d5::class_of(class_id).map_or("", |k| &k.name)) " " (at)
                        @if epic { " · " (t.s("b5.epicBoon", "Epic Boon")) }
                        " " (widgets::needs(choice.is_none()))
                    }
                    div class="flex flex-wrap gap-2" {
                        @let value = choice.map_or("", |ch| if ch.kind == "asi" { "__asi" } else { ch.feat_id.as_deref().unwrap_or("") });
                        select class={ (widgets::NATIVE_SELECT) " sm:w-auto" (warn_if(choice.is_none())) } data-value=(value)
                            aria-invalid=[choice.is_none().then_some("true")]
                            aria-label=(t.with("b5.improvementFor", "Improvement for {{slot}}", &[("slot", slot)]))
                            data-change=(edit(Edit::Asi(slot.clone(), "$value".into()))) {
                            (choose())
                            (option("__asi", value, t.s("b5.asi", "Ability Score Improvement (+2 / +1 +1)")))
                            @for f in feats.iter().filter(|f| &*f.id != "ability-score-improvement") {
                                option value=(f.id) selected[*f.id == *value] {
                                    (f.name) @if let Some(p) = &f.prerequisite { " (" (p) ")" }
                                }
                            }
                        }
                        @if let Some(ch) = choice.filter(|ch| ch.kind == "asi") {
                            @for i in 0..2 {
                                @let value = ch.abilities.as_ref().and_then(|a| a.get(i)).map_or("", |a| a.word());
                                select class={ (widgets::NATIVE_SELECT) " w-auto" (warn_if(value.is_empty())) } data-value=(value)
                                    aria-invalid=[value.is_empty().then_some("true")]
                                    aria-label=(t.with("b5.asiPick", "Increase {{n}}", &[("n", &(i + 1))]))
                                    data-change=(edit(Edit::AsiAbility(slot.clone(), i, "$value".into()))) {
                                    option value="" { "+1…" }
                                    @for a in ABILITIES { option value=(a.word()) selected[a.word() == value] { "+1 " (a.name()) } }
                                }
                            }
                        }
                        @if let Some(feat) = feat.filter(|f| !f.ability_increase.is_empty()) {
                            @let value = choice.and_then(|ch| ch.feat_abilities.as_ref()).and_then(|a| a.first()).map_or("", |a| a.word());
                            select class={ (widgets::NATIVE_SELECT) " w-auto" (warn_if(value.is_empty())) } data-value=(value)
                                aria-invalid=[value.is_empty().then_some("true")] aria-label=(t.s("b5.featAbility", "Feat ability increase"))
                                data-change=(edit(Edit::FeatAbility(slot.clone(), "$value".into()))) {
                                option value="" { "+1…" }
                                @for a in feat.ability_increase.iter() { option value=(a.word()) selected[a.word() == value] { "+1 " (a.name()) } }
                            }
                        }
                    }
                    @if let Some(feat) = feat { (muted("", &*feat.text)) }
                }
            }
        }
    };

    // ── Skills ──
    let skills_body = html! {
        (muted("mb-2", match first {
            Some(k) => {
                let list = k.skill_choices.from.iter().map(|s| skill_name(s)).collect::<Vec<_>>().join(", ");
                const HINT: &str = "{{name}} chooses {{count}} from: {{list}}. Background skills are added for you.";
                t.count("b5.skillHint", HINT, HINT, k.skill_choices.count as i64).replace("{{name}}", &k.name).replace("{{list}}", &list)
            }
            None => t.s("b5.skillNoClass", "Choose a class to see its skill list.").into(),
        }))
        div class="flex flex-wrap gap-2" {
            @for (id, name, _) in d5::DND5E_SKILLS {
                (widgets::chip(c.skills.iter().any(|s| s == id), is_background_skill(id), None, &Msg::Edit(Edit::Skill(id.into())), html! { (name) }))
            }
        }
        p class="mb-2 mt-4 text-sm font-medium text-app-text-muted" { (t.s("b5.expertise", "Expertise")) }
        div class="flex flex-wrap gap-2" {
            @for id in &c.skills {
                (widgets::chip(c.expertise.contains(id), false, None, &Msg::Edit(Edit::Expertise(id.clone())), html! { (skill_name(id)) }))
            }
        }
    };

    let add_tool = t.s("b5.addTool", "Add a tool or instrument");
    let tools = html! {
        div class="mb-2 flex flex-wrap gap-2" {
            @for tool in &c.tools {
                button type="button" data-slot="button" data-key=(tool) class=(widgets::btn(V::Ghost, S::Xs)) data-do=(edit(Edit::RemoveTool(tool.clone())))
                    aria-label=(t.with("story.removeLanguage", "Remove {{name}}", &[("name", tool)])) { (tool) " ×" }
            }
        }
        form class="flex gap-2" {
            (editor::draft_input(app, "tool", add_tool))
            (widgets::submit(V::Default, &Msg::Edit(Edit::AddTool), false, html! { (icons::plus("")) " " (t.s("inv.add", "Add")) }))
        }
    };

    let small = |body: String| html! { span class="font-mono text-xs text-app-text-muted" { (body) } };
    html! {
        div class="rmhc-columns" {
            div {
                (widgets::section(species_label, need_species, "", html! {}, species_body))
                (widgets::section(bg_label, usize::from(c.background_id.is_empty()), "", html! {}, bg_body))
                (widgets::section(t.s("b5.classes", "Classes"), need_classes, "",
                    small(t.with("b5.level", "Level {{level}}", &[("level", &level)]).into_owned()), classes_body))
            }
            div {
                (widgets::section(t.s("b5.abilities", "Ability scores"), 0, "", method, abilities_body))
                @if !slots.is_empty() {
                    (widgets::section(t.s("b5.improvements", "Ability Score Improvements and feats"), need_asi, "", html! {}, improvements))
                }
                @if !styles.is_empty() {
                    (widgets::section(t.s("b5.fightingStyle", "Fighting Style"),
                        styles.iter().filter(|k| c.choices.get(&format!("{}:fighting-style", k.class_id)).is_none_or(String::is_empty)).count(),
                        "", html! {}, html! {
                            @for k in &styles {
                                @let key = format!("{}:fighting-style", k.class_id);
                                @let value = c.choices.get(&key).map_or("", String::as_str);
                                (field(d5::class_of(&k.class_id).map_or(k.class_id.as_str(), |x| &x.name),
                                    app_select(value, "", Some(value.is_empty()), Edit::Choice(key.clone(), "$value".into()), html! {
                                        (choose())
                                        @for f in d.feats.iter().filter(|f| &*f.category == "fighting-style") { (option(&f.id, value, f.name)) }
                                    })))
                            }
                        }))
                }
                (widgets::section(t.s("b5.skills", "Skills"), (allowance.max(0) as usize).saturating_sub(class_picks), "",
                    small(t.with("b5.picks", "{{used}} / {{max}} chosen", &[("used", &class_picks), ("max", &allowance)]).into_owned()), skills_body))
                @if mastery > 0 {
                    (widgets::section(t.s("b5.mastery", "Weapon Mastery"), mastery.saturating_sub(c.weapon_masteries.len()), "",
                        small(format!("{} / {mastery}", c.weapon_masteries.len())), html! {
                            div class="flex flex-wrap gap-2" {
                                @for w in d.weapons.iter() {
                                    @let on = c.weapon_masteries.iter().any(|m| **m == *w.id);
                                    (widgets::chip(on, !on && c.weapon_masteries.len() >= mastery, Some(&w.mastery),
                                        &Msg::Edit(Edit::Mastery(w.id.to_string())), html! { (w.name) " · " (w.mastery) }))
                                }
                            }
                        }))
                }
                (widgets::section(t.s("b5.tools", "Tool proficiencies"), 0, "", html! {}, tools))
            }
        }
    }
}

/// The character a level higher, `roll` being what was typed into the die's box.
pub fn levelled(c: &Dnd5eCharacter, class_id: &str, roll: &str) -> Option<Dnd5eCharacter> {
    let preview = d5::preview_level_up(c, class_id)?;
    let rolled = roll.trim().parse::<f64>().ok().map(|n| n.floor() as i32);
    let hp = rolled.filter(|&r| r >= 1 && r <= preview.hit_die);
    let mut next = c.clone();
    match next.classes.iter_mut().find(|k| k.class_id == class_id) {
        Some(k) => {
            k.level += 1;
            k.hp_rolls.push(hp);
        }
        None => next.classes.push(Dnd5eClassLevel {
            class_id: class_id.into(),
            level: 1,
            hp_rolls: vec![hp],
            ..Default::default()
        }),
    }
    let gained = d5::max_hp(&next) - d5::max_hp(c);
    next.base.hp.current += f64::from(gained);
    Some(next)
}

pub fn level_up(app: &App, c: &Dnd5eCharacter) -> Html {
    let t = tc();
    let d = crate::engine::data::dnd5e();
    let (class_id, roll) = app.editor.level_up.as_ref().map_or(("", ""), |l| (&l.0, &l.1));
    let preview = if class_id.is_empty() { None } else { d5::preview_level_up(c, class_id) };
    let options =
        d.classes.iter().filter(|k| c.classes.iter().any(|x| *x.class_id == *k.id) || d5::meets_multiclass(c, k));
    dialog::shell(
        "max-w-lg",
        "rmhc-dialog-title",
        html! {
            (dialog::header(&t.with("lu.title", "Level up to {{n}}", &[("n", &(d5::total_level(c) + 1))]), Some(t.s("lu.body5e",
                "Choose the class you gain a level in. Multiclass options need 13 in the primary abilities of every class you have."))))
            (field(t.s("lu.class", "Class"), html! {
                select class=(widgets::select_class(true)) data-value=(class_id) data-change=(act(&Msg::Editor(editor::Msg::LevelClass("$value".into())))) {
                    @for k in options {
                        option value=(k.id) selected[*k.id == *class_id] { (k.name) " " (d5::class_level(c, &k.id) + 1) }
                    }
                }
            }))
            @if let Some(p) = &preview {
                div class="flex flex-col gap-2 text-sm" {
                    ul class="flex flex-col" {
                        @for f in &p.features {
                            li class="border-b border-app-border py-1.5 last:border-b-0" {
                                span class="font-medium text-app-text" { (f.name) "." } " "
                                span class="text-app-text-muted" { (f.text) }
                            }
                        }
                    }
                    @if p.subclass_choice { (muted("", t.s("lu.subclass", "Choose a subclass on the Build tab."))) }
                    @if p.asi { (muted("", t.s("lu.asi", "You gain an Ability Score Improvement or a feat — choose it on the Build tab."))) }
                    @if p.epic_boon { (muted("", t.s("lu.boon", "You gain an Epic Boon feat — choose it on the Build tab."))) }
                    @if p.proficiency_bonus_up { (muted("", t.s("lu.pb", "Your Proficiency Bonus increases."))) }
                    @if p.cantrips_gained != 0 || p.prepared_gained != 0 {
                        (muted("", t.with("lu.spells", "+{{c}} cantrip(s), +{{p}} prepared spell(s).", &[("c", &p.cantrips_gained), ("p", &p.prepared_gained)])))
                    }
                    @if p.new_slots.iter().any(|&n| n != 0) {
                        @let list = p.new_slots.iter().enumerate().filter(|(_, n)| **n != 0).map(|(i, n)| format!("L{} +{n}", i + 1)).collect::<Vec<_>>().join(", ");
                        (muted("", t.with("lu.slots", "New spell slots: {{list}}", &[("list", &list)])))
                    }
                    @if p.mastery_gained != 0 { (muted("", t.with("lu.mastery", "+{{n}} Weapon Mastery.", &[("n", &p.mastery_gained)]))) }
                    (field(&t.with("lu.hp", "Hit points: average {{avg}}, or enter your d{{die}} roll", &[("avg", &p.hp_average), ("die", &p.hit_die)]), html! {
                        input data-slot="input" type="number" min="1" max=(p.hit_die) class=(widgets::cn(widgets::INPUT, "w-32")) value=(roll)
                            placeholder=(t.s("lu.average", "Average"))
                            data-input=(act(&Msg::Editor(editor::Msg::LevelRoll("$value".into()))));
                    }))
                }
            } @else {
                (muted("", t.s("lu.max", "This character is level 20.")))
            }
            (dialog::footer(html! {
                (widgets::button(V::Ghost, S::Default, &Msg::Advice(AdviceMsg::LevelUp), html! { (t.s("lu.ask", "Ask the advisor")) }))
                (widgets::button_off(V::Primary, S::Default, &Msg::Editor(editor::Msg::LevelApply), preview.is_none(), html! { (t.s("lu.apply", "Level up")) }))
            }))
        },
    )
}
