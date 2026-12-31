//! The card form (`CardForm`) as markup, drawn by the server for the add form and by the browser for an edit.

use super::deck::{self, CardError, Note, Picture};
use super::deck_masks;
use super::deck_sound::{self, Sound};
use super::html::esc;
use super::review::ClozeError;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};

/// A button as `ui/button` draws it, with an icon or none.
pub fn button(variant: Variant, size: Size, act: &str, inside: &str, more: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-act=""#,
        act,
        r#"" class=""#,
        variant.class(size),
        r#"""#,
        more,
        ">",
        inside,
        "</button>",
    ]
    .concat()
}

/// Why a card cannot be saved, in the reader's words.
pub fn error_text(error: CardError) -> String {
    let t = use_t("flashcard-types");
    let max = |words: std::borrow::Cow<'static, str>, max: usize| words.replace("{{max}}", &max.to_string());
    match error {
        CardError::FrontRequired => t.s("error-front-required", "Add the front of the card").into(),
        CardError::BackRequired => t.s("error-back-required", "Add the back of the card").into(),
        CardError::FrontTooLong => max(
            t.count(
                "error-front-too-long",
                "The front is over {{max}} character",
                "The front is over {{max}} characters",
                deck::SIDE_MAX,
            ),
            deck::SIDE_MAX,
        ),
        CardError::BackTooLong => max(
            t.count(
                "error-back-too-long",
                "The back is over {{max}} character",
                "The back is over {{max}} characters",
                deck::SIDE_MAX,
            ),
            deck::SIDE_MAX,
        ),
        CardError::ClozeTooLong => max(
            t.count(
                "error-cloze-too-long",
                "The text is over {{max}} character",
                "The text is over {{max}} characters",
                deck::CLOZE_MAX,
            ),
            deck::CLOZE_MAX,
        ),
        CardError::NoMasks => {
            use_t("occlusion-cards").s("error-occlusion-no-masks", "Add at least one mask to the picture").into()
        }
        CardError::TooManyMasks => {
            use_t("occlusion-cards").s("error-occlusion-too-many-masks", "A picture can have at most 20 masks").into()
        }
        CardError::MaskLabel => use_t("occlusion-cards")
            .s("error-occlusion-bad-label", "Give every mask a label of up to 200 characters")
            .into(),
        CardError::MaskOutside => {
            use_t("occlusion-cards").s("error-occlusion-out-of-bounds", "A mask is outside the picture").into()
        }
        CardError::MaskSmall => use_t("occlusion-cards")
            .s("error-occlusion-too-small", "A mask is too small: make it at least 2 % of the picture each way")
            .into(),
        CardError::Cloze(ClozeError::NoDeletions) => {
            t.s("error-cloze-no-deletions", "Add at least one deletion: select a word and press Add deletion").into()
        }
        CardError::Cloze(ClozeError::Unterminated) => {
            t.s("error-cloze-unterminated", "A deletion is missing its closing braces").into()
        }
        CardError::Cloze(ClozeError::Nested) => {
            t.s("error-cloze-nested", "A deletion cannot contain another deletion").into()
        }
        CardError::Cloze(ClozeError::Empty) => t.s("error-cloze-empty", "A deletion has no answer in it").into(),
        CardError::Cloze(ClozeError::BadIndex) => {
            t.s("error-cloze-bad-index", "Deletion numbers run from 1 to 999").into()
        }
        CardError::Cloze(ClozeError::TooMany) => {
            t.s("error-cloze-too-many-indices", "A cloze card can use at most 20 different deletion numbers").into()
        }
    }
}

/// The cards a cloze text will make, one row for each deletion number (`ClozePreview`).
pub fn cloze_preview(text: &str) -> String {
    let numbers = deck::indices(text);
    if numbers.is_empty() {
        return String::new();
    }
    let t = use_t("flashcard-types");
    let title = t.count("preview", "Preview: {{count}} card", "Preview: {{count}} cards", numbers.len());
    let rows: String = numbers
        .iter()
        .map(|&index| {
            let head = t.with("preview-card", "Card {{index}}", &[("index", &index)]);
            [
                r#"<li><span class="dk-meta">"#,
                &esc(&head),
                r#"</span><span>"#,
                &super::review::cloze_html(text, index, false),
                r#"</span><span class="dk-meta">"#,
                &esc(&deck::answers(text, index).join(", ")),
                "</span></li>",
            ]
            .concat()
        })
        .collect();
    [r#"<p class="dk-label">"#, &esc(&title), r#"</p><ul class="dk-rows">"#, &rows, "</ul>"].concat()
}

/// One side's picture: what is there, and the ways to add, replace, describe and take it away (`CardImageField`).
pub fn picture_field(back: bool, picture: Option<&Picture>) -> String {
    let t = use_t("card-images");
    let (side, add, replace, remove, file) = if back {
        (
            "back",
            t.s("add-back-picture", "Add a picture to the back"),
            t.s("replace-back-picture", "Replace the back picture"),
            t.s("remove-back-picture", "Remove the back picture"),
            t.s("back-picture-file", "Back picture file"),
        )
    } else {
        (
            "front",
            t.s("add-front-picture", "Add a picture to the front"),
            t.s("replace-front-picture", "Replace the front picture"),
            t.s("remove-front-picture", "Remove the front picture"),
            t.s("front-picture-file", "Front picture file"),
        )
    };
    let shown = picture.map(|p| {
        let alt =
            if p.alt.trim().is_empty() { t.s("no-description", "Picture without a description") } else { p.alt.trim() };
        [
            r#"<button type="button" class="rv-picture" data-act="zoom" aria-haspopup="dialog"><img src=""#,
            &esc(&p.url),
            r#"" alt=""#,
            &esc(alt),
            r#""></button>"#,
        ]
        .concat()
    });
    let label = if picture.is_some() { replace } else { add };
    let mut acts = button(
        Variant::Default,
        Size::Default,
        "pick-picture",
        &[&markup(Icon::ImagePlus, "h-4 w-4"), " ", &esc(label)].concat(),
        "",
    );
    let mut below = String::new();
    match picture {
        Some(p) => {
            acts += &button(
                Variant::Ghost,
                Size::Default,
                "drop-picture",
                &[&markup(Icon::Trash2, "h-4 w-4"), " ", &esc(remove)].concat(),
                "",
            );
            below = [
                r#"<label class="dk-field"><span>"#,
                &esc(t.s("description", "Picture description")),
                r#"</span><input dir="auto" data-alt maxlength="1000" required value=""#,
                &esc(&p.alt),
                r#""><small>"#,
                &esc(t.s(
                    "description-hint",
                    "Required. A screen reader reads this in place of the picture, so say what it shows.",
                )),
                r#"</small></label><p class="dk-error" role="alert" data-alt-error hidden>"#,
                &esc(t.s("description-required", "Describe the picture before you save the card")),
                "</p>",
            ]
            .concat();
        }
        None => {
            acts +=
                &[r#"<span class="dk-meta">"#, &esc(t.s("upload-limit", "JPEG, PNG or WebP, up to 5 MB.")), "</span>"]
                    .concat();
        }
    }
    [
        r#"<div class="dk-picture" data-picture=""#,
        side,
        r#"" data-url=""#,
        &esc(picture.map_or("", |p| &p.url)),
        r#""><input type="file" accept="image/png,image/jpeg,image/webp" class="sr-only" tabindex="-1" data-file aria-label=""#,
        &esc(file),
        r#"">"#,
        &shown.unwrap_or_default(),
        r#"<div class="dk-acts">"#,
        &acts,
        "</div>",
        &below,
        "</div>",
    ]
    .concat()
}

/// What stands around one form: where it saves and what else it offers.
pub struct Form<'a> {
    /// Unique on the page.
    pub uid: &'a str,
    /// The card being edited; none for the add form.
    pub note: Option<&'a Note>,
    pub submit: &'a str,
    /// The kind an empty form opens on; a card's own kind goes over it.
    pub kind: &'a str,
    pub front_sound: Option<&'a Sound>,
    pub back_sound: Option<&'a Sound>,
    /// The owner adds sounds.
    pub sounds: bool,
}

pub fn form(form: &Form) -> String {
    let t = use_t("flashcard-types");
    let empty = Note::default();
    let note = form.note.unwrap_or(&empty);
    let kind = match note.kind.as_str() {
        "" if form.kind.is_empty() => "basic",
        "" => form.kind,
        kind => kind,
    };
    let uid = esc(form.uid);
    let kinds: String = [
        ("basic", t.s("type-basic", "Basic")),
        ("reversible", t.s("type-reversible", "Reversible")),
        ("cloze", t.s("type-cloze", "Cloze")),
        ("occlusion", use_t("occlusion-cards").s("type-occlusion", "Picture occlusion")),
    ]
    .iter()
    .map(|(id, label)| {
        [
            r#"<button type="button" data-act="kind" data-kind=""#,
            id,
            r#"" aria-pressed=""#,
            if *id == kind { "true" } else { "false" },
            r#"">"#,
            &esc(label),
            "</button>",
        ]
        .concat()
    })
    .collect();
    let o = use_t("occlusion-cards");
    let (mode, masks) = deck_masks::read(note.occlusion.as_ref());
    let editor = deck_masks::editor(&deck_masks::Editor {
        uid: form.uid,
        picture: note.front_image.as_ref().map(|p| (p.url.as_str(), p.alt.as_str())),
        mode: &mode,
        masks: &masks,
        selected: None,
        errors: false,
    });
    let sound = |back: bool| {
        if form.sounds {
            deck_sound::field(form.uid, back, if back { form.back_sound } else { form.front_sound })
        } else {
            String::new()
        }
    };
    let hint =
        t.s("cloze-hint", "Select the words to hide and press Add deletion. Written out, a deletion is {{syntax}}.");
    let hint = hint.replace("{{syntax}}", "{{c1::answer::hint}}");
    let front_name = t.s("front", "Front");
    let text_name = t.s("cloze-text", "Text");
    let prompt_hint = esc(o.s("prompt-placeholder", "Name the covered part"));
    let prompt_name = o.s("prompt", "Prompt (optional)");
    let back_name = t.s("back", "Back");
    let note_name = o.s("note", "Note (optional)");
    let shown_front = match kind {
        "cloze" => text_name,
        "occlusion" => prompt_name,
        _ => front_name,
    };
    [
        r#"<form class="dk-form" data-kind=""#,
        kind,
        r#"" data-card=""#,
        &esc(&note.id),
        r#"" novalidate><div class="dk-kinds" role="group" aria-label=""#,
        &esc(t.s("card-type", "Card type")),
        r#"">"#,
        &kinds,
        r#"</div><div class="dk-sides"><div class="dk-side"><label class="dk-field" for=""#,
        &uid,
        r#"-front"><span data-front-name data-front=""#,
        &esc(front_name),
        r#"" data-text=""#,
        &esc(text_name),
        r#"" data-prompt=""#,
        &esc(prompt_name),
        r#"">"#,
        &esc(shown_front),
        r#"</span></label><textarea id=""#,
        &uid,
        r#"-front" name="front" dir="auto" placeholder=""#,
        if kind == "occlusion" { &prompt_hint } else { "" },
        r#"" data-prompt=""#,
        &prompt_hint,
        r#"" rows=""#,
        if kind == "cloze" { "4" } else { "1" },
        r#"" maxlength=""#,
        if kind == "cloze" { "1000" } else { "500" },
        r#"">"#,
        // A first line break in a textarea is dropped by the parser.
        "\n",
        &esc(&note.front),
        r#"</textarea><p class="dk-meta dk-cloze">"#,
        &esc(&hint),
        r#"</p><div class="dk-cloze">"#,
        &button(Variant::Default, Size::Default, "deletion", &esc(t.s("add-deletion", "Add deletion")), " disabled"),
        r#"</div><div class="dk-cloze" data-preview>"#,
        &if kind == "cloze" { cloze_preview(&note.front) } else { String::new() },
        r#"</div><div class="dk-basic">"#,
        &picture_field(false, note.front_image.as_ref()),
        &sound(false),
        r#"</div></div><div class="dk-occlusion" data-occlusion data-uid=""#,
        &uid,
        r#"" data-mode=""#,
        &esc(&mode),
        r#"" data-masks=""#,
        &esc(&serde_json::to_string(&masks).unwrap_or_default()),
        r#"">"#,
        &editor,
        r#"</div><div class="dk-side"><div class="dk-basic"><label class="dk-field" for=""#,
        &uid,
        r#"-back"><span data-back-name data-back=""#,
        &esc(back_name),
        r#"" data-note=""#,
        &esc(note_name),
        r#"">"#,
        &esc(if kind == "occlusion" { note_name } else { back_name }),
        r#"</span></label><textarea id=""#,
        &uid,
        r#"-back" name="back" dir="auto" rows="1" maxlength="500">"#,
        "\n",
        &esc(&note.back),
        r#"</textarea><p class="dk-meta dk-note-hint">"#,
        &esc(o.s("note-hint", "Shown after the answer is revealed. One card is made for each mask.")),
        "</p></div>",
        &picture_field(true, note.back_image.as_ref()),
        &sound(true),
        r#"<p class="dk-meta dk-reversible">"#,
        &esc(t.s("reversible-hint", "A second card is added with the sides swapped, so you study it both ways.")),
        "</p></div></div>",
        r#"<p class="dk-error" role="alert" data-error hidden></p><div class="dk-acts"><button type="submit" data-slot="button" class=""#,
        Variant::Primary.class(Size::Default),
        r#"">"#,
        &esc(form.submit),
        "</button>",
        &if form.note.is_some() {
            button(Variant::Ghost, Size::Default, "cancel", &esc(t.s("cancel", "Cancel")), "")
        } else {
            String::new()
        },
        "</div></form>",
    ]
    .concat()
}
