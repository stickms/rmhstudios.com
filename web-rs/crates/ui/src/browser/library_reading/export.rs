//! The notebook's export (`components/reading/ExportDialog.tsx`): a format, what of it, and the file the server writes.

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlInputElement, RequestInit, Response, Url};

use crate::browser::dom::{self, esc, find, set_attr};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, PRIMARY, html};

fn radio(name: &str, value: &str, checked: bool, label: &str, hint: &str) -> String {
    let checked = if checked { " checked" } else { "" };
    let hint =
        if hint.is_empty() { String::new() } else { ["<span class=\"t-meta block\">", &esc(hint), "</span>"].concat() };
    [
        "<label class=\"lbc-radio\"><input type=\"radio\" name=\"",
        name,
        "\" value=\"",
        value,
        "\"",
        checked,
        "><span><span class=\"t-body block\">",
        &esc(label),
        "</span>",
        &hint,
        "</span></label>",
    ]
    .concat()
}

pub fn open(filters: Vec<(&'static str, String)>, ids: Vec<String>, total: usize) {
    let t = use_t("highlights");
    let formats = [
        radio(
            "format",
            "markdown",
            true,
            t.s("format-markdown", "Markdown"),
            t.s("format-markdown-hint", "Grouped by document, quotes as blockquotes."),
        ),
        radio(
            "format",
            "csv",
            false,
            t.s("format-csv", "CSV"),
            t.s("format-csv-hint", "One row per highlight, for a spreadsheet."),
        ),
        radio(
            "format",
            "json",
            false,
            t.s("format-json", "JSON"),
            t.s("format-json-hint", "Every field, for your own tools."),
        ),
    ]
    .concat();
    let all = t.count("export-all", "The {{count}} matching highlight", "All {{count}} matching the filter", total);
    let scope = if ids.is_empty() {
        let note = t.count(
            "export-all-note",
            "The {{count}} matching highlight.",
            "All {{count}} matching the filter.",
            total,
        );
        ["<p class=\"t-body text-site-text-muted\">", &esc(&note), "</p>"].concat()
    } else {
        let chosen = t.count("export-selected", "The {{count}} selected", "The {{count}} selected", ids.len());
        [
            "<fieldset><legend class=\"t-label\">",
            &esc(t.s("export-scope", "What to export")),
            "</legend>",
            &radio("scope", "selected", true, &chosen, ""),
            &radio("scope", "all", false, &all, ""),
            "</fieldset>",
        ]
        .concat()
    };
    let cancel = html("default", "default", DEFAULT, "dismiss", t.s("cancel", "Cancel")).replacen(
        "<button ",
        "<button type=\"button\" ",
        1,
    );
    let body = [
        "<div class=\"",
        dialog::HEADER,
        "\"><h2 data-dialog-title class=\"t-heading\">",
        &esc(t.s("export-title", "Export highlights")),
        "</h2><p data-dialog-description class=\"text-sm text-site-text-muted\">",
        &esc(t.s("export-description", "Document titles and links are included in the file.")),
        "</p></div><div class=\"lbc-ask\"><fieldset><legend class=\"t-label\">",
        &esc(t.s("export-format", "Format")),
        "</legend>",
        &formats,
        "</fieldset>",
        &scope,
        "</div><div class=\"",
        dialog::FOOTER,
        "\">",
        &cancel,
        &html("primary", "default", PRIMARY, "download", t.s("export-download", "Download")),
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::SM_MD), &body, || {}) else { return };
    if ids.is_empty()
        && total == 0
        && let Some(button) = find::<Element>(open.content(), "[data-act=download]")
    {
        set_attr(&button, "disabled", Some(""));
    }
    let dialog = open.clone();
    open.on("click", move |content, event| {
        if dom::act(&event).as_deref() != Some("download") {
            return;
        }
        let checked = |name: &str| {
            find::<HtmlInputElement>(content, &["[name=", name, "]:checked"].concat()).map(|at| at.value())
        };
        let format = checked("format").unwrap_or_else(|| "markdown".into());
        let t = use_t("highlights");
        let mut filter = serde_json::Map::new();
        for (name, value) in &filters {
            let value: Value = if *name == "hasNote" { true.into() } else { value.clone().into() };
            filter.insert((*name).to_owned(), value);
        }
        let mut body = json!({
            "format": format,
            "filter": filter,
            "locale": super::lang(),
            "labels": {
                "heading": t.s("export-heading", "Reading highlights"),
                "note": t.s("export-note", "Note"),
                "added": t.s("export-added", "Highlighted"),
            },
        });
        if checked("scope").as_deref() == Some("selected") {
            body["ids"] = ids.clone().into();
        }
        let button = find::<Element>(content, "[data-act=download]");
        if let Some(button) = &button {
            set_attr(button, "disabled", Some(""));
        }
        let dialog = dialog.clone();
        leptos::task::spawn_local(async move {
            let done = download(body.to_string(), &format).await;
            let t = use_t("highlights");
            match done {
                Ok(()) => dialog.close(),
                Err(status) => {
                    toast::error(if status == 429 {
                        t.s("export-limited", "You can export a few times per hour. Try again later.")
                    } else {
                        t.s("export-failed", "Could not export your highlights. Try again.")
                    });
                    if let Some(button) = button {
                        set_attr(&button, "disabled", None);
                    }
                }
            }
        });
    });
}

/// Fetches the file and hands it to the browser to keep. The status of a refusal, or 0.
async fn download(body: String, format: &str) -> Result<(), u16> {
    let lost = |_: JsValue| 0u16;
    let request = RequestInit::new();
    request.set_method("POST");
    let headers = web_sys::Headers::new().map_err(lost)?;
    headers.set("content-type", "application/json").map_err(lost)?;
    request.set_headers(&headers);
    request.set_body(&body.into());
    let answer = JsFuture::from(window().fetch_with_str_and_init("/api/reading/highlights/export", &request))
        .await
        .map_err(lost)?;
    let answer: Response = answer.unchecked_into();
    if !answer.ok() {
        return Err(answer.status());
    }
    let named = answer.headers().get("content-disposition").ok().flatten();
    let named = named.as_deref().and_then(|said| said.split_once("filename=\"")?.1.split('"').next());
    let ext = if format == "markdown" { "md" } else { format };
    let name = named.map_or_else(
        || {
            let day = String::from(js_sys::Date::new_0().to_iso_string());
            ["rmhstudios-highlights-", day.get(..10).unwrap_or_default(), ".", ext].concat()
        },
        str::to_owned,
    );
    let blob = JsFuture::from(answer.blob().map_err(lost)?).await.map_err(lost)?;
    let url = Url::create_object_url_with_blob(&blob.unchecked_into()).map_err(lost)?;
    if let Some(link) = dom::build("<a data-rmh-stays></a>") {
        set_attr(&link, "href", Some(&url));
        set_attr(&link, "download", Some(&name));
        if let Some(body) = dom::body() {
            let _ = body.append_child(&link);
            link.unchecked_ref::<web_sys::HtmlElement>().click();
            link.remove();
        }
    }
    let _ = Url::revoke_object_url(&url);
    Ok(())
}
