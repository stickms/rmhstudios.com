//! The descriptions of pictures already sent, for a day after (`components/feed/MessageAltsDialog.tsx`).

use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::Element;

use super::{Done, button, pressed, sheet};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::i18n::use_t;
use crate::islands::toast;

pub fn open(chat: String, message: String, pictures: Vec<(String, String)>, done: Done) {
    let t = use_t("alt-text-editing");
    let total = pictures.len().to_string();
    let fields: String = pictures
        .iter()
        .enumerate()
        .map(|(at, (url, alt))| {
            let label = t
                .s("field-label", "Description of image {{n}} of {{total}}")
                .replace("{{n}}", &(at + 1).to_string())
                .replace("{{total}}", &total);
            [
                "<label class=\"talk-form-field\"><img src=\"",
                &esc(url),
                "\" alt=\"\" height=\"96\"><span>",
                &esc(&label),
                "</span><textarea class=\"surface-field\" dir=\"auto\" rows=\"2\" maxlength=\"1000\">",
                &esc(alt),
                "</textarea></label>",
            ]
            .concat()
        })
        .collect();
    let body = [
        &fields,
        "<p class=\"talk-form-error\" role=\"alert\" hidden></p><div class=\"talk-sheet-foot\">",
        &button(true, "save", t.s("save", "Save")),
        "</div>",
    ]
    .concat();
    let help = t.s("help", "A description lets people who use screen readers understand the image. Say what's in it.");
    let Some(dialog) = sheet(t.s("title", "Image descriptions"), help, &body) else { return };
    let held = dialog.clone();
    dialog.on("click", move |content, event| {
        if pressed(&event).is_none_or(|(act, _)| act != "save") {
            return;
        }
        let alts: Vec<String> = dom::all::<web_sys::HtmlTextAreaElement>(content, "textarea")
            .iter()
            .map(|a| a.value().trim().to_owned())
            .collect();
        let path = ["/api/messages/", &segment(&chat), "/alt"].concat();
        let body = json!({ "messageId": message, "imageAlts": alts });
        let (held, done, error) = (held.clone(), done.clone(), dom::find::<Element>(content, ".talk-form-error"));
        spawn_local(async move {
            match api::send::<Value>("PATCH", &path, &body).await {
                Ok(_) => {
                    toast::success(t.s("saved", "Descriptions saved"));
                    held.close();
                    done();
                }
                Err(_) => {
                    if let Some(error) = error {
                        let said = t.s("save-failed", "Could not save the descriptions. Try again.");
                        error.set_text_content(Some(said));
                        let _ = error.remove_attribute("hidden");
                    }
                }
            }
        });
    });
}
