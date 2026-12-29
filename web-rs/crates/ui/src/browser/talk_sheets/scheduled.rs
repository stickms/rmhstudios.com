//! The words and the time of a message still waiting (`components/messages/ScheduledStrip.tsx`).

use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::Element;

use super::{Done, button, failed, local_input, pressed, sheet, value};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::i18n::use_t;
use crate::islands::toast;

pub fn open(id: String, content: String, at: String, done: Done) {
    let t = use_t("send-later");
    let n = use_t("notifications-inbox");
    let body = [
        "<label class=\"talk-form-field\"><span>",
        &esc(t.s("edit-text-label", "Message text")),
        "</span><textarea class=\"surface-field\" dir=\"auto\" rows=\"4\" maxlength=\"2000\">",
        &esc(&content),
        "</textarea></label><label class=\"talk-form-field\"><span>",
        &esc(n.s("talk-scheduled-when", "Send at")),
        "</span><input type=\"datetime-local\" class=\"surface-field\" value=\"",
        &local_input(&at),
        "\"></label><p class=\"text-sm text-site-text-muted\">",
        &esc(t.s("custom-range", "Between a minute and 30 days from now.")),
        "</p><div class=\"talk-sheet-foot\">",
        &button(true, "save", t.s("edit-save", "Save")),
        "</div>",
    ]
    .concat();
    let Some(dialog) = sheet(t.s("edit-title", "Edit scheduled message"), "", &body) else { return };
    let held = dialog.clone();
    dialog.on("click", move |element: &Element, event| {
        if pressed(&event).is_none_or(|(act, _)| act != "save") {
            return;
        }
        let when = js_sys::Date::new(&value(element, "input").into());
        if !when.get_time().is_finite() {
            if let Some(input) = dom::find::<Element>(element, "input") {
                dom::focus(&input);
            }
            return;
        }
        let body = json!({ "content": value(element, "textarea"), "sendAt": String::from(when.to_iso_string()) });
        let path = ["/api/messages/scheduled/", &segment(&id)].concat();
        let (held, done) = (held.clone(), done.clone());
        spawn_local(async move {
            match api::send::<Value>("PATCH", &path, &body).await {
                Ok(_) => {
                    toast::success(t.s("saved-toast", "Scheduled message updated"));
                    held.close();
                    done();
                }
                Err(error) => failed(error, t.s("save-failed", "Could not update the message")),
            }
        });
    });
}
