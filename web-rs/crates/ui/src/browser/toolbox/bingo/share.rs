//! Who can open a set and what they may do (`BingoShareDialog`): its people, its visibility and its links. An editor
//! reads it; the owner sets it.
//! Its words are those of `use_t("toolbox")`, through `Ctx`: the build reads this line to carry them.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement};

use super::acts;
use crate::address::segment;
use crate::browser::dom::{self, all, esc, find, set_attr};
use crate::browser::toolbox::kit;
use crate::browser::{api, lazy};
use crate::calc::tool::bingo::sync::Owner;
use crate::calc::tool::bingo::view::{self, Ctx};
use crate::calc::tool::bingo::{self as cards};
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Look};
use crate::islands::toast;

pub struct Of {
    pub id: String,
    pub title: String,
    pub visibility: String,
    /// An editor may look, and copy a link.
    pub owner: bool,
    /// How many cards there are to link to, and the one on the page. None from the library.
    pub cards: usize,
    pub index: usize,
}

#[derive(Clone, Deserialize)]
struct Person {
    user: Owner,
    editor: bool,
}

#[derive(Default)]
struct State {
    level: String,
    people: Vec<Person>,
    found: Option<Vec<Owner>>,
    term: String,
    busy: bool,
    typing: Option<TimeoutHandle>,
}

#[derive(Clone)]
struct Share {
    c: Rc<Ctx>,
    id: Rc<str>,
    owner: bool,
    content: Element,
    state: Rc<RefCell<State>>,
    changed: Rc<dyn Fn()>,
}

pub fn copy(path: &str) {
    let origin = window().location().origin().unwrap_or_default();
    let link = [origin.as_str(), path].concat();
    let words = crate::i18n::use_t("c-ui").s("copied", "Copied");
    spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(window().navigator().clipboard().write_text(&link)).await.is_ok() {
            toast::success(words);
        }
    });
}

impl Share {
    fn part(&self, name: &str) -> Option<Element> {
        find(&self.content, &["[data-s='", name, "']"].concat())
    }

    fn roles(&self, editor: bool, label: &str, attrs: &str) -> String {
        let on = |yes: bool| if yes { " selected" } else { "" };
        format!(
            r#"<select aria-label="{}" {attrs}><option value="edit"{}>{}</option><option value="view"{}>{}</option></select>"#,
            esc(label),
            on(editor),
            self.c.s("bingo-can-edit", "Can edit"),
            on(!editor),
            self.c.s("bingo-can-view", "Can view")
        )
    }

    fn person(user: &Owner) -> String {
        let handle = user.handle.as_deref().filter(|h| !h.is_empty()).map_or(String::new(), |h| {
            format!(r#"<span class="text-sm text-site-text-muted truncate" dir="ltr">@{}</span>"#, esc(h))
        });
        format!(
            r#"{}<span class="flex min-w-0 flex-1 flex-col text-start"><bdi class="t-body truncate">{}</bdi>{handle}</span>"#,
            crate::avatar::html(user.image.as_deref(), "", 32, ""),
            esc(user.shown())
        )
    }

    fn fail(&self, words: Option<&str>) {
        let Some(place) = self.part("error") else { return };
        place.set_inner_html(&words.map(|w| view::alert(&esc(w))).unwrap_or_default());
    }

    fn draw_people(&self) {
        let state = self.state.borrow();
        let rows: String = state
            .people
            .iter()
            .map(|person| {
                let name = person.user.shown();
                let after = if self.owner {
                    let role = self.c.t.with("bingo-role-of", "What {{name}} can do", &[("name", &name)]);
                    let remove = self.c.t.with("bingo-remove-person", "Remove {{name}}", &[("name", &name)]);
                    let id = esc(&person.user.id);
                    let off = if state.busy { "disabled" } else { "" };
                    self.roles(person.editor, &role, &format!(r#"data-s="person-role" data-id="{id}" {off}"#))
                        + &view::icon_button("remove", Icon::UserMinus, &remove, &format!(r#"data-id="{id}" {off}"#))
                } else {
                    let words = if person.editor {
                        self.c.s("bingo-can-edit", "Can edit")
                    } else {
                        self.c.s("bingo-can-view", "Can view")
                    };
                    format!(r#"<span class="text-sm text-site-text-muted">{words}</span>"#)
                };
                format!(
                    r#"<li class="bg-person" data-person="{}">{}{after}</li>"#,
                    esc(&person.user.id),
                    Self::person(&person.user)
                )
            })
            .collect();
        if let Some(list) = self.part("people") {
            list.set_inner_html(&rows);
        }
        let Some(results) = self.part("results") else { return };
        let shown = state.found.as_ref().filter(|_| !cards::trim(&state.term).is_empty());
        set_attr(&results, "hidden", shown.is_none().then_some(""));
        let Some(found) = shown else { return results.set_inner_html("") };
        let new: Vec<&Owner> = found.iter().filter(|u| state.people.iter().all(|p| p.user.id != u.id)).collect();
        let mut html: String = new
            .iter()
            .map(|user| {
                format!(
                    r#"<li><button type="button" class="bg-person" data-act="invite" data-id="{}" {}>{}<span class="text-sm font-medium">{}</span></button></li>"#,
                    esc(&user.id),
                    if state.busy { "disabled" } else { "" },
                    Self::person(user),
                    self.c.s("bingo-invite-go", "Invite")
                )
            })
            .collect();
        if new.is_empty() {
            let words = if found.is_empty() {
                self.c.s("bingo-invite-none", "No member has that name.")
            } else {
                self.c.s("bingo-invite-already", "They are on this set already.")
            };
            html = format!(r#"<li class="text-sm text-site-text-muted py-2">{words}</li>"#);
        }
        results.set_inner_html(&html);
    }

    /// The radios: which level holds, and whether they may be pressed.
    fn draw_levels(&self) {
        let state = self.state.borrow();
        for radio in all::<HtmlInputElement>(&self.content, "input[type=radio]") {
            radio.set_checked(radio.value() == state.level);
            radio.set_disabled(!self.owner || state.busy);
        }
    }

    fn draw(&self) {
        self.draw_people();
        self.draw_levels();
    }

    /// One change at a time, and what went wrong with it.
    fn run(
        &self,
        method: &'static str,
        rest: &str,
        body: Value,
        then: impl FnOnce(&Share, Result<Value, u16>) + 'static,
    ) {
        {
            let mut state = self.state.borrow_mut();
            if state.busy {
                return;
            }
            state.busy = true;
        }
        self.fail(None);
        self.draw();
        let (this, path) = (self.clone(), [acts::set_path(&self.id).as_str(), rest].concat());
        spawn_local(async move {
            let answer = api::send::<Value>(method, &path, &body).await;
            this.state.borrow_mut().busy = false;
            let answer = answer.map_err(|e| e.status);
            let status = answer.as_ref().err().copied();
            then(&this, answer);
            this.draw();
            match status {
                Some(status) => this.fail(Some(match status {
                    403 => this.c.t.s("bingo-invite-refused", "This person cannot be invited."),
                    409 => this.c.t.s("bingo-invite-full", "This set is shared with as many people as it can be."),
                    _ => this.c.t.s("bingo-share-failed", "That did not go through. Try again shortly."),
                })),
                None => (this.changed)(),
            }
        });
    }

    fn invite(&self, user: String, editor: bool) {
        self.run("POST", "/people", json!({ "userId": user, "editor": editor }), move |this, answer| {
            let Ok(answer) = answer else { return };
            {
                let mut state = this.state.borrow_mut();
                state.people = serde_json::from_value(answer["people"].clone()).unwrap_or_default();
                // The server opens a private set to the viewer it was just given.
                if !editor && state.level == "PRIVATE" {
                    state.level = "INVITED".into();
                }
                state.term.clear();
                state.found = None;
            }
            if let Some(term) = this.part("term").and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                term.set_value("");
            }
        });
    }

    fn typed(&self, term: String) {
        self.fail(None);
        let query = cards::trim(&term);
        let query = query.strip_prefix('@').unwrap_or(query).to_owned();
        {
            let mut state = self.state.borrow_mut();
            state.term = term;
            if let Some(typing) = state.typing.take() {
                typing.clear();
            }
            if query.is_empty() {
                state.found = None;
            }
        }
        if query.is_empty() {
            return self.draw_people();
        }
        let this = self.clone();
        let ask = move || {
            spawn_local(async move {
                match api::get::<Value>(&["/api/users/search?q=", &segment(&query)].concat()).await {
                    Ok(answer) => {
                        this.state.borrow_mut().found = serde_json::from_value(answer["users"].clone()).ok();
                        this.draw_people();
                    }
                    Err(_) => this.fail(Some(
                        this.c.t.s("bingo-people-search-failed", "The search did not answer. Try again shortly."),
                    )),
                }
            })
        };
        self.state.borrow_mut().typing = set_timeout_with_handle(ask, Duration::from_millis(250)).ok();
    }

    fn heard(&self, event: &Event) {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let part = target.get_attribute("data-s").unwrap_or_default();
        match event.type_().as_str() {
            "input" if part == "term" => self.typed(kit::value_of(&target)),
            "change" if part == "person-role" => {
                let editor = target.unchecked_ref::<HtmlSelectElement>().value() == "edit";
                self.invite(target.get_attribute("data-id").unwrap_or_default(), editor);
            }
            "change" if target.get_attribute("type").as_deref() == Some("radio") => {
                let next = target.unchecked_ref::<HtmlInputElement>().value();
                let before = std::mem::replace(&mut self.state.borrow_mut().level, next.clone());
                self.run("PATCH", "", json!({ "visibility": next }), move |this, answer| {
                    if answer.is_err() {
                        this.state.borrow_mut().level = before;
                    }
                });
            }
            _ => {}
        }
    }
}

pub fn open(c: Rc<Ctx>, of: Of, changed: Rc<dyn Fn()>) {
    spawn_local(async move {
        let name = c.name(&of.title);
        let title = c.t.with("bingo-share-title", "Share \"{{name}}\"", &[("name", &name)]);
        let about = if of.owner {
            c.s("bingo-share-owner", "Invited people are told, and can open the set right away.")
        } else {
            c.s("bingo-share-editor", "Only its owner can change who has this set.")
        };
        let mut body = format!(
            r#"<div class="{}"><h2 data-dialog-title class="t-heading">{}</h2><p data-dialog-description class="text-sm text-site-text-muted">{about}</p></div><div class="bg-share"><section class="flex flex-col gap-3" aria-label="{}">"#,
            dialog::HEADER,
            esc(&title),
            c.s("bingo-people", "People")
        );
        if of.owner {
            let invite = c.s("bingo-invite", "Invite by name or handle");
            let on = |yes: &str| c.s(yes, if yes == "bingo-can-edit" { "Can edit" } else { "Can view" });
            body += &format!(
                r#"<div class="bg-row"><input type="search" class="{} flex-1" data-s="term" aria-label="{invite}" placeholder="{invite}" autocomplete="off"><select data-s="role" aria-label="{}"><option value="edit">{}</option><option value="view">{}</option></select></div><ul data-s="results" aria-live="polite" hidden></ul>"#,
                view::INPUT,
                c.s("bingo-invite-role", "What they can do"),
                on("bingo-can-edit"),
                on("bingo-can-view"),
            );
        }
        body += r#"<div data-s="error"></div><ul data-s="people"></ul></section>"#;
        body += &format!(
            r#"<section class="flex flex-col gap-1" role="radiogroup" aria-labelledby="bg-who"><h3 id="bg-who" class="text-sm font-semibold">{}</h3>"#,
            c.s("bingo-who", "Who can open it")
        );
        for level in view::visibilities() {
            let (icon, label, hint) = view::visibility(&c, level);
            body += &format!(
                r#"<label class="bg-who"><input type="radio" name="bg-visibility" value="{level}" class="accent-site-accent">{}<span class="flex min-w-0 flex-col"><span class="text-sm font-medium">{label}</span><span class="text-sm text-site-text-muted">{hint}</span></span></label>"#,
                markup(icon, "")
            );
        }
        body += r#"</section><div class="bg-row border-t border-site-border pt-4">"#;
        body += &view::button(
            view::Look::Primary,
            "copy-link",
            Some(Icon::Link2),
            &c.s("bingo-copy-link", "Copy link"),
            "",
        );
        if of.cards > 0 {
            let words = c.t.with("bingo-copy-card-link", "Copy link to card {{n}}", &[("n", &(of.index + 1))]);
            body += &view::button(view::Look::Default, "copy-card", Some(Icon::Link2), &esc(&words), "");
        }
        body += &view::button(
            view::Look::Ghost,
            "done",
            None,
            &c.s("bingo-done", "Done"),
            r#"style="margin-inline-start:auto""#,
        );
        body += "</div></div>";

        let Ok(Some(open)) = lazy::dialog(Look::new(dialog::MD), body, Box::new(|| {})).await else { return };
        let this = Share {
            c: c.clone(),
            id: of.id.as_str().into(),
            owner: of.owner,
            content: open.content().clone(),
            state: Rc::new(RefCell::new(State { level: of.visibility.clone(), ..State::default() })),
            changed,
        };
        this.draw();
        for kind in ["input", "change"] {
            let heard = this.clone();
            let _ = lazy::dialog_on(open.clone(), kind, Box::new(move |_, event| heard.heard(&event))).await;
        }
        let (heard, held, id, index) = (this.clone(), open.clone(), of.id.clone(), of.index);
        let _ = lazy::dialog_on(
            open.clone(),
            "click",
            Box::new(move |_, event| {
                let Some(act) = dom::act(&event) else { return };
                let at = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-act]").ok()?);
                let user = at.and_then(|a| a.get_attribute("data-id")).unwrap_or_default();
                match act.as_str() {
                    "invite" => {
                        let editor = heard
                            .part("role")
                            .and_then(|r| r.dyn_into::<HtmlSelectElement>().ok())
                            .is_none_or(|r| r.value() == "edit");
                        heard.invite(user, editor);
                    }
                    "remove" => {
                        heard.run("DELETE", "/people", json!({ "userId": user.clone() }), move |this, answer| {
                            if answer.is_ok() {
                                this.state.borrow_mut().people.retain(|p| p.user.id != user);
                            }
                        })
                    }
                    "copy-link" => copy(&cards::path(&id, None)),
                    "copy-card" => copy(&cards::path(&id, Some(index))),
                    "done" => {
                        let held = held.clone();
                        spawn_local(async move {
                            let _ = lazy::dialog_close(held).await;
                        });
                    }
                    _ => {}
                }
            }),
        )
        .await;
        match api::get::<Value>(&[acts::set_path(&of.id).as_str(), "/people"].concat()).await {
            Ok(answer) => {
                this.state.borrow_mut().people = serde_json::from_value(answer["people"].clone()).unwrap_or_default();
                this.draw_people();
            }
            Err(_) => this.fail(Some(c.t.s("bingo-people-failed", "The people could not be loaded."))),
        }
    });
}
