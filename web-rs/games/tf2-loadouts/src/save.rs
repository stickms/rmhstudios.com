//! The dialog that names a loadout and says who sees it.

use kit::{Html, act, html};
use tf2_loadout::api::{MAX_DESCRIPTION, MAX_TITLE, Visibility};
use tf2_loadout::catalog::TfClass;
use tf2_ui::{Btn, Choice, FIELD, Kind, Modal, Select, icon, icons, t};

use crate::bench::Remote;
use crate::{Msg, Shared, customize::field};

pub struct Form {
    pub title: String,
    pub about: String,
    pub seen: Visibility,
}

impl Form {
    pub fn new(remote: Option<&Remote>, class: TfClass) -> Self {
        let name = class.word();
        // `Scout loadout`, in English as React has it: it is the loadout's own name.
        let title = || [&name[..1].to_uppercase(), &name[1..], " loadout"].concat();
        Self {
            title: remote.map_or_else(title, |remote| remote.title.clone()),
            about: remote.map_or_else(String::new, |remote| remote.description.clone()),
            seen: remote.map_or(Visibility::Private, |remote| remote.visibility),
        }
    }

    /// None when it is put away.
    pub fn with(mut self, msg: Msg) -> Option<Self> {
        match msg {
            Msg::Title(title) => self.title = title,
            Msg::About(about) => self.about = about,
            Msg::Seen(seen) => self.seen = seen,
            Msg::SaveShut => return None,
            _ => {}
        }
        Some(self)
    }

    pub fn view(&self, again: bool, saving: bool, shared: &Shared) -> Html {
        let t = t();
        let close = act(&Msg::SaveShut);
        let words = |seen| match seen {
            Visibility::Private => t.s("private", "Private"),
            Visibility::Unlisted => t.s("unlisted", "Unlisted"),
            Visibility::Public => t.s("public-workshop", "Public (workshop)"),
        };
        let choice =
            |seen| Choice { label: words(seen), pick: act(&Msg::Seen(seen)), on: self.seen == seen, group: "" };
        let title = t.s("title", "Title");
        let about = t.s("description", "Description");
        let visibility = t.s("visibility", "Visibility");
        let foot = html! {
            (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.clone(), ..Btn::default() }.html())
            (Btn {
                kind: Kind::Primary, text: if saving { t.s("saving", "Saving…") } else { t.s("save", "Save") }, press: act(&Msg::Saves),
                off: saving || self.title.trim().is_empty(), ..Btn::default()
            }.html())
        };
        Modal {
            title: if again { t.s("save-changes", "Save changes") } else { t.s("save-loadout", "Save loadout") },
            about: t.s("save-loadout-desc", "Name it, then choose who can see it. Public loadouts appear in the workshop."),
            close: &close,
            ..Modal::default()
        }
        .html(
            html! {
                div class="flex flex-col gap-3" {
                    (field(title, html! {
                        input value=(self.title) maxlength=(MAX_TITLE) aria-label=(title) data-input=(r#"{"Title":"$value"}"#) data-enter=(act(&Msg::Saves))
                            class={ (FIELD) "h-8 w-full" };
                    }))
                    (field(about, html! {
                        textarea rows="3" maxlength=(MAX_DESCRIPTION) aria-label=(about) data-input=(r#"{"About":"$value"}"#)
                            class={ (FIELD) "block w-full py-2 pointer-coarse:h-auto" } { (self.about) }
                    }))
                    (field(visibility, html! {
                        (Select {
                            id: "visibility", label: visibility, open: shared.is_open("visibility"), toggle: act(&Msg::Menu("visibility".into())),
                            close: act(&Msg::Close), choices: [Visibility::Private, Visibility::Unlisted, Visibility::Public].map(choice).into(), class: "h-8 w-full", off: false,
                        }.html())
                        p class="mt-1 text-[11px] text-app-text-dim pointer-coarse:text-xs" {
                            (t.s("visibility-hint", "Unlisted loadouts are reachable by link but not listed in the workshop."))
                        }
                    }))
                    @if self.seen == Visibility::Public {
                        p class="flex items-center gap-1.5 text-xs text-app-text-muted" {
                            (icon(icons::GLOBE, "size-3.5"))
                            (t.s("public-note", "Anyone can find, like and copy this loadout."))
                        }
                    }
                }
            },
            Some(foot),
        )
    }
}
