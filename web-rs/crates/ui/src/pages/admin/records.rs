//! /admin/audit (`audit.tsx`): who did what. The filters are the address, and the CSV is of what is on screen.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame, Who};
use crate::address::{Address, href};
use crate::i18n::use_t;

#[derive(Deserialize)]
struct Log {
    items: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    target_type: Option<String>,
    target_id: Option<String>,
    detail: Option<String>,
    created_at: String,
    #[serde(default)]
    admin: Who,
}

const FILTERS: [&str; 5] = ["action", "targetType", "targetId", "from", "to"];

fn said<'a>(address: &'a Address, name: &str) -> Option<&'a str> {
    address.query(name).map(str::trim).filter(|v| !v.is_empty())
}

fn query(address: &Address, path: &str, format: Option<&str>) -> String {
    let mut pairs: Vec<(&str, Option<&str>)> = FILTERS.iter().map(|name| (*name, said(address, name))).collect();
    pairs.push(("format", format));
    href(path, &pairs)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([query(address, "/api/admin/audit-log", None)])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let input = |name: &'static str, kind: &'static str, label: &'static str| {
        let value = said(address, name).unwrap_or_default().to_owned();
        desk::field(label, view! { <input type=kind name=name value=value autocomplete="off" /> })
    };
    let filters = desk::filters(
        "/admin/audit",
        Vec::new(),
        view! {
            {input("action", "text", t.s("audit-filter-action", "Action starts with…"))}
            {input("targetType", "text", t.s("audit-filter-target", "Target type"))}
            {input("targetId", "text", t.s("audit-filter-target-id", "Target id"))}
            <div class="dk-pair">
                {input("from", "date", t.s("audit-filter-from", "From"))}
                {input("to", "date", t.s("audit-filter-to", "To"))}
            </div>
        },
    );
    let filtered = FILTERS.iter().any(|name| said(address, name).is_some());
    let csv = query(address, "/api/admin/audit-log", Some("csv"));
    let export = view! { <a class="dk-btn" href=csv download="">{t.s("audit-export-csv", "Export CSV")}</a> };
    let body = match answers.found::<Log>(1) {
        None => desk::trouble(),
        Some(log) if log.items.is_empty() => desk::empty(if filtered {
            t.s("audit-no-match", "No actions match these filters.")
        } else {
            t.s("no-admin-actions", "No admin actions logged yet.")
        }),
        Some(log) => {
            let rows = log
                .items
                .iter()
                .map(|e| {
                    let target = e.target_type.clone().unwrap_or_default();
                    let id = e.target_id.clone().unwrap_or_default();
                    let about =
                        (!id.is_empty()).then(|| crate::link::localized(&href("/admin/lookup", &[("q", Some(&id))])));
                    view! {
                        <tr>
                            {desk::cell(desk::when(&e.created_at))} {desk::cell(desk::who(&e.admin))}
                            {desk::cell(view! { <code>{e.action.clone()}</code> })}
                            {desk::cell(
                                view! { {target} " " {about.map(|to| view! { <a href=to><code>{id}</code></a> })} },
                            )}
                            {desk::cell(view! { <span dir="auto">{e.detail.clone()}</span> })}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            desk::table(
                t.s("audit-log", "Audit Log"),
                vec![
                    desk::col(t.s("desk-col-when", "When")),
                    desk::col(t.s("audit-admin-fallback", "Admin")),
                    desk::col(t.s("desk-col-action", "Action")),
                    desk::col(t.s("desk-col-target", "Target")),
                    desk::col(t.s("desk-col-detail", "Detail")),
                ],
                rows,
            )
        }
    };
    let frame = Frame::of("/admin/audit").title(t.s("audit-log", "Audit Log")).actions(export);
    desk::page(address, answers, frame, view! { {filters} {body} })
}
