//! What a visitor sees of the casino: the open tables, read and not joined (`SignedOutLobby.tsx`).

use std::fmt::Write as _;

use serde_json::Value;

use super::view::{num, str};
use crate::calc::html::esc;
use crate::i18n::use_t;

pub fn rooms(rooms: &[Value]) -> String {
    let t = use_t("c-rmhcoins");
    if rooms.is_empty() {
        return format!(
            r#"<div data-slot="empty-state" class="flex flex-col items-center gap-2 py-8 text-center">{}<p class="text-sm font-semibold text-site-text">{}</p><p class="text-sm text-site-text-muted">{}</p></div>"#,
            super::view::lucide(crate::icons::Icon::Users, "size-6 text-site-text-muted"),
            esc(t.s("no-open-tables", "No open tables right now")),
            esc(t.s("no-open-tables-body", "Sign in to open one — everyone else browsing will see it here.")),
        );
    }
    let mut out = String::from(r#"<ul class="flex flex-col">"#);
    for room in rooms {
        let mut host = esc(str(room, "ownerName"));
        if num(room, "bigBlind") > 0 {
            let words = t.with(
                "table-blinds",
                "{{small}}/{{big}} blinds",
                &[("small", &num(room, "smallBlind")), ("big", &num(room, "bigBlind"))],
            );
            let _ = write!(host, " · {}", esc(&words));
        }
        let progress = if room["inProgress"] == true {
            format!(r#"<span class="text-site-warning">{}</span>"#, esc(t.s("in-progress", "In progress")))
        } else {
            String::new()
        };
        let _ = write!(
            out,
            r#"<li data-key="{}" class="rule-row flex items-center justify-between gap-3 py-4"><div class="min-w-0"><p class="truncate text-sm font-semibold text-site-text" dir="auto">{}</p><p class="truncate text-xs text-site-text-muted">{host}</p></div><div class="flex shrink-0 items-center gap-2 text-xs text-site-text-muted">{progress}<span class="tabular-nums" dir="ltr">{}/{}</span></div></li>"#,
            esc(str(room, "roomId")),
            esc(str(room, "name")),
            num(room, "playerCount"),
            num(room, "maxPlayers"),
        );
    }
    out + "</ul>"
}
