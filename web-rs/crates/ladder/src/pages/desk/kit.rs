//! The ladder's kit as markup (`components/rmhladder/ui/`), and the dialogs the browser opens.

use leptos::prelude::*;
use site_ui::calc::html::esc;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

/// A native `<select>` on its plate. `data` names it for the browser.
pub fn select(
    id: &str,
    size: &'static str,
    label: Option<String>,
    data: &'static str,
    options: Vec<(String, String)>,
    selected: &str,
) -> AnyView {
    let id = (!id.is_empty()).then(|| id.to_owned());
    view! {
        <span class="lx-select" data-size=size>
            <select
                data-slot="lx-select"
                class="lx-field lx-select__control"
                id=id
                aria-label=label
                data-lx-field=data
                name=data
            >
                {options
                    .into_iter()
                    .map(|(value, text)| {
                        let on = value == selected;
                        view! { <option value=value selected=on>{text}</option> }
                    })
                    .collect_view()}
            </select>
            {icon(Icon::ChevronDown, "lx-select__chevron")}
        </span>
    }
    .into_any()
}

/// A multi-line entry. Its text is written as html so that nothing but it is inside.
pub fn textarea(id: &str, data: &'static str, rows: u8, max: Option<u32>, value: &str) -> AnyView {
    let id = (!id.is_empty()).then(|| id.to_owned());
    view! {
        <textarea
            data-slot="lx-textarea"
            dir="auto"
            class="lx-field lx-field--area"
            id=id
            name=data
            data-lx-field=data
            rows=rows
            maxlength=max
            inner_html=esc(value).to_string()
        ></textarea>
    }
    .into_any()
}

/// A button that shows a spinner while its work runs; the browser switches the two faces.
pub fn loading_button(
    kind: &'static str,
    variant: &'static str,
    size: &'static str,
    act: &'static str,
    label: String,
    loading: &'static str,
    disabled: bool,
) -> AnyView {
    view! {
        <button
            type=kind
            data-slot="lx-button"
            data-variant=variant
            data-size=size
            class="lx-btn"
            data-lx-act=(!act.is_empty()).then_some(act)
            disabled=disabled
        >
            <span class="lx-btn__stack">
                <span class="lx-btn__face">{label}</span>
                <span class="lx-btn__face is-invisible" aria-hidden="true">
                    {icon(Icon::LoaderCircle, "")}
                    {(!loading.is_empty()).then_some(loading)}
                </span>
            </span>
        </button>
    }
    .into_any()
}

/// The ladder's zero state: an arch, a heading and a line.
pub fn empty_state(title: String, description: String, action: Option<AnyView>) -> AnyView {
    view! {
        <div data-slot="lx-empty-state" class="lx-empty">
            <svg class="lx-empty__arch" viewBox="0 0 48 40" aria-hidden="true">
                <path d="M6 39V20a18 18 0 0 1 36 0v19"></path>
                <path d="M12 39V21a12 12 0 0 1 24 0v18"></path>
                <path d="M2 39h44M21 3h6v5h-6z"></path>
            </svg>
            <p class="lx-empty__title">{title}</p>
            <p class="lx-empty__text">{description}</p>
            {action.map(|action| view! { <div class="lx-empty__action">{action}</div> })}
        </div>
    }
    .into_any()
}

/// A dialog the browser clones and opens (`data-lx-open="<name>"`). `body` includes its header, whose title and
/// description are `<name>-title` and `<name>-description`.
pub fn dialog(name: String, full: bool, close: bool, body: AnyView) -> AnyView {
    let words = use_t("c-rmhladder");
    let class = if full { "lx-dialog lx-dialog--full" } else { "lx-dialog" };
    let title = format!("{name}-title");
    let description = format!("{name}-description");
    view! {
        <template data-lx-dialog=name>
            <dialog class=class aria-labelledby=title aria-describedby=description data-lx-kit="">
                <div class="lx-dialog__plate">
                    {body}
                    {close
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="lx-dialog__close"
                                    data-lx-close=""
                                    aria-label=words.s("kit.close", "Close")
                                >
                                    {icon(Icon::X, "")}
                                </button>
                            }
                        })}
                </div>
            </dialog>
        </template>
    }
    .into_any()
}

pub fn header(name: &str, title: String, description: String) -> AnyView {
    view! {
        <div class="lx-dialog__header">
            <h2 id=format!("{name}-title") class="lx-dialog__title">
                {title}
            </h2>
            <p id=format!("{name}-description") class="lx-dialog__description">
                {description}
            </p>
        </div>
    }
    .into_any()
}

#[allow(clippy::too_many_arguments)] // What `useConfirm` takes.
/// The ladder's confirmation: cancel, and a button that does `act` to `id`.
pub fn confirm(
    name: String,
    title: String,
    description: String,
    confirm: String,
    cancel: Option<String>,
    danger: bool,
    act: &'static str,
    id: String,
    // What is said when it is done and when it fails; either may be empty.
    said: [String; 2],
    go: Option<String>,
) -> AnyView {
    let words = use_t("c-rmhladder");
    let cancel = cancel.unwrap_or_else(|| words.s("kit.cancel", "Cancel").to_owned());
    let body = view! {
        {header(&name, title, description)}
        <div class="lx-dialog__footer">
            <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-lx-close="">
                {cancel}
            </button>
            <button
                type="button"
                data-slot="lx-button"
                data-variant=if danger { "danger" } else { "primary" }
                data-size="default"
                class="lx-btn"
                data-lx-act=act
                data-id=id
                data-say-done=said[0].clone()
                data-say-failed=said[1].clone()
                data-go=go
            >
                {confirm}
            </button>
        </div>
    }
    .into_any();
    dialog(name, false, false, body)
}
