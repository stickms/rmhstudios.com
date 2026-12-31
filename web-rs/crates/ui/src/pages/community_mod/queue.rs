//! The queue (`ModQueue.tsx`): what is held, flagged or reported, and what was decided.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Here, answer, around, button, link_button, nothing};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::pages::Answers;
use crate::ui::RelativeTime;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Cited {
    position: u32,
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    entity_type: String,
    action: String,
    rule_name: String,
    snapshot: String,
    reporters: Option<usize>,
    cited_rule: Option<Cited>,
    status: String,
    created_at: String,
    #[serde(default)]
    author: Author,
}

#[derive(Deserialize, Default)]
struct Items {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Macro {
    id: String,
    title: String,
    body: String,
}

#[derive(Deserialize, Default)]
struct Macros {
    items: Vec<Macro>,
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    title: String,
    position: u32,
}

pub(super) fn queue(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let log = use_t("community-modlog");
    let resolved = here.address.query("view") == Some("log");
    let items = answer::<Items>(answers, 0).unwrap_or_default().items;
    let macros = answer::<Macros>(answers, 1).unwrap_or_default().items;
    let rules: Vec<Rule> =
        here.ctx.extras.get("rules").and_then(|rules| serde_json::from_value(rules.clone()).ok()).unwrap_or_default();
    let waiting = items.iter().filter(|item| item.status == "PENDING").count();
    let count = (!resolved).then(|| view! { <p class="md-count" data-count="">{waiting}</p> });
    let list = if items.is_empty() {
        nothing(t.s("queue-empty", "Nothing here"), None)
    } else {
        let rows = items.into_iter().map(|item| row(item, &rules, &macros)).collect_view();
        view! { <ul class="md-rows">{rows}</ul> }.into_any()
    };
    let full = here.url.replace("sub=queue", "sub=log");
    view! {
        <div class="md-head">
            {count}
            <nav class="md-segs" aria-label=t.s("mod-queue", "Queue")>
                {link_button(here.view(""), !resolved, t.s("queue-pending", "Needs review"))}
                {link_button(here.view("&view=log"), resolved, t.s("queue-log", "Resolved and removed"))}
            </nav>
            <a class="md-link" href=crate::link::localized(&[&full, "#mod"].concat())>
                {log.s("queue-full-log", "Full moderation log")}
            </a>
        </div>
        <div data-live="queue">{list}</div>
    }
    .into_any()
}

fn row(item: Item, rules: &[Rule], macros: &[Macro]) -> AnyView {
    let t = use_t("f-communities-plus");
    let community = use_t("community-rules");
    let author = item.author;
    let name = author.name.clone().filter(|n| !n.is_empty()).or_else(|| author.handle.clone());
    let shown = name.clone().unwrap_or_else(|| t.s("someone", "Someone").to_owned());
    let kind = if item.entity_type == "comment" {
        t.s("queue-kind-comment", "comment")
    } else {
        t.s("queue-kind-post", "post")
    };
    let reported = item.action == "report";
    let why = if reported {
        community.with("queue-reported-rule", "Reported: {{rule}}", &[("rule", &item.rule_name)]).into_owned()
    } else {
        let act = match item.action.as_str() {
            "hold" => t.s("queue-action-hold", "Held"),
            "flag" => t.s("queue-action-flag", "Flagged"),
            _ => t.s("queue-action-remove", "Removed"),
        };
        let rule = t.with("queue-rule", "rule: {{rule}}", &[("rule", &item.rule_name)]);
        [act, " · ", &rule].concat()
    };
    let reporters = item.reporters.filter(|n| reported && *n > 1).map(|n| {
        let words =
            community.count("queue-reporters", "{{count}} member reported this", "{{count}} members reported this", n);
        view! { <span>{words.into_owned()}</span> }
    });
    let pending = item.status == "PENDING";
    let flag = item.action == "flag";
    let foot = if pending {
        let remove =
            if flag { t.s("queue-remove-live", "Remove it") } else { t.s("queue-keep-removed", "Keep removed") };
        let keep = if flag { t.s("queue-dismiss", "Looks fine") } else { t.s("queue-approve", "Approve") };
        view! {
            {answering(name.as_deref(), &item.rule_name, macros)}
            {(!rules.is_empty()).then(|| cite(&item.id, rules))}
            <div class="md-acts">
                {button(Variant::Default, Size::Sm, "remove", remove)}
                {button(Variant::Default, Size::Sm, "approve", keep)}
            </div>
        }
        .into_any()
    } else {
        let words = if item.status == "APPROVED" {
            t.s("queue-status-approved", "Approved").to_owned()
        } else if let Some(cited) = &item.cited_rule {
            let line = community.s("queue-status-removed-cited", "Removed for breaking rule {{n}}: {{title}}");
            let (before, after) = around(line, "{{n}}");
            [before, cited.position.to_string(), after].concat().replace("{{title}}", &cited.title)
        } else {
            t.s("queue-status-removed", "Removed").to_owned()
        };
        view! { <p class="t-meta">{words}</p> }.into_any()
    };
    let at = Moment::read(&item.created_at);
    let (member, named) = (author.id.clone(), shown.clone());
    view! {
        <li class="md-row" data-id=item.id data-member=member data-name=named>
            <p class="md-facts">
                <strong><bdi>{shown}</bdi></strong>
                <span>{kind}</span>
                <span>{why}</span>
                {reporters}
                <span>{at.map(|at| view! { <RelativeTime at=at /> })}</span>
            </p>
            <p class="md-text" dir="auto">{item.snapshot}</p>
            <div class="md-notes" data-notes=author.id></div>
            {foot}
        </li>
    }
    .into_any()
}

/// The message to the author (`MacroField.tsx`): from a saved response, and saved as one.
fn answering(name: Option<&str>, rule: &str, macros: &[Macro]) -> AnyView {
    let t = use_t("f-safety");
    let options = macros
        .iter()
        .map(|m| view! { <option value=m.id.clone() data-body=m.body.clone()>{m.title.clone()}</option> })
        .collect_view();
    let pick = t.s("macro-pick", "Insert a saved response");
    let title = t.s("macro-title-placeholder", "Name this response");
    view! {
        <div class="md-macro" data-user=name.unwrap_or_default().to_owned() data-reason=rule.to_owned()>
            <div class="md-inline">
                <select data-slot="select" class="md-field" data-macros="" aria-label=pick>
                    <option value="">{t.s("macro-none", "Saved responses…")}</option>
                    {options}
                </select>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="macro-delete"
                    hidden=""
                >
                    {t.s("macro-delete", "Delete this saved response")}
                </button>
            </div>
            <textarea
                data-slot="textarea"
                class="md-field"
                data-message=""
                dir="auto"
                rows="2"
                maxlength="1000"
                aria-label=t.s("field-macro-message", "Message to the author")
                placeholder=t
                    .s(
                        "macro-message-placeholder",
                        "Optional message to the author. Use {{user}} and {{reason}} in saved responses.",
                    )
            ></textarea>
            <div class="md-inline" data-macro-save="" hidden="">
                {button(Variant::Ghost, Size::Sm, "macro-save-as", t.s("macro-save-as", "Save as a macro"))}
            </div>
            <div class="md-inline" data-macro-name="" hidden="">
                <input data-slot="input" class="md-field" maxlength="80" aria-label=title placeholder=title />
                {button(Variant::Default, Size::Sm, "macro-save", t.s("macro-save", "Save"))}
            </div>
        </div>
    }
    .into_any()
}

fn cite(id: &str, rules: &[Rule]) -> AnyView {
    let t = use_t("community-rules");
    let options = rules
        .iter()
        .map(|rule| {
            let words = t.with("cite-option", "{{n}}. {{title}}", &[("n", &rule.position), ("title", &rule.title)]);
            view! { <option value=rule.id.clone()>{words.into_owned()}</option> }
        })
        .collect_view();
    let name = ["cite-", id].concat();
    view! {
        <div class="md-inline">
            <label for=name.clone() class="t-meta">{t.s("cite-label", "Cite a rule")}</label>
            <select data-slot="select" class="md-field" id=name data-cite="">
                <option value="">{t.s("cite-none", "No rule")}</option>
                {options}
            </select>
        </div>
    }
    .into_any()
}
