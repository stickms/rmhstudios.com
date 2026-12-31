//! Saving to an account, and sharing from there (`SaveShareDialog.tsx`, `use-cloud-save.ts`, `lib/tf2-hud/cloud.ts`).
//!
//! A save is a [`Job`]: it asks which files the account lacks, sends those, and then the list of all of them. It holds
//! the project as it was when it began and the HUD it belongs to, so whatever is edited or opened meanwhile, nothing of
//! one HUD is sent under another. There is one at a time, and only an answer that names the HUD ends it well.

use std::collections::{BTreeMap, BTreeSet};

use kit::json::read;
use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::drafts::{self, Hud, MOST_ASKED, MOST_TAGS, Version, Visibility, contents, too_much};
use tf2_hud::project::{File, Meta, Overlay, Sha1};
use tf2_ui::{Btn, Choice, FIELD, Kind, Modal, Select, Size, Tone, icon, icons, t, tick};

use crate::core::{CLOUD_AGAIN_MS, Core, Saving};
use crate::{Msg as All, io};

#[cfg(target_arch = "wasm32")]
pub(crate) mod web;

/// Files that are sent at once.
const LINES: usize = 4;
const HUDS: &str = "/api/tf2-hud/huds";

#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// Which files the account lacks.
    Asking,
    Sending,
    Saving,
    /// It is saved, and who can see it is still to be said.
    Showing,
}

struct Job {
    /// The project it is of, by its draft, and that project's HUD in the account. None makes a new one.
    draft: String,
    remote: Option<String>,
    overlay: Overlay,
    /// Of the editor when it began: another number at its end is an edit that is not in it.
    edits: u32,
    body: drafts::Save,
    /// The author asked for it, and is told how it went.
    loud: bool,
    /// From the dialog, which stays open for it.
    dialog: bool,
    /// Who shall see a HUD that is there already.
    visibility: Option<Visibility>,
    step: Step,
    hashes: Vec<Sha1>,
    asked: usize,
    missing: Vec<File>,
    begun: usize,
    sent: usize,
}

/// What the account says of a HUD, for the dialog.
#[derive(Default)]
struct Known {
    id: String,
    visibility: Option<Visibility>,
    link: Option<String>,
    versions: Vec<Version>,
}

#[derive(Default)]
pub struct Save {
    /// As it is chosen. None until the author or the account has said.
    visibility: Option<Visibility>,
    message: String,
    tags: String,
    /// The address of the site, for links to be copied.
    site: String,
    known: Known,
    job: Option<Job>,
    /// The number of the last job: what an earlier one asked for is not listened to.
    turn: u32,
    /// Ctrl+S while a save was under way.
    again: bool,
    /// When the last one failed. The wait of the edit before it may still end soon after.
    failed_at: f64,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Link {
    Public,
    Private,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Description(String),
    Tags(String),
    Message(String),
    Visibility(Visibility),
    Autosave,
    Save,
    Copy(Link),
    Share,
    Revoke,
    Restore(u32),
    // Answers, with the job or the HUD that they are for.
    #[serde(skip)]
    Lacks(u32, Answer),
    #[serde(skip)]
    Saved(u32, Answer),
    #[serde(skip)]
    Known(String, Answer),
    #[serde(skip)]
    Versions(String, Answer),
    #[serde(skip)]
    Shared(String, Answer),
    #[serde(skip)]
    Revoked(String, Answer),
    #[serde(skip)]
    Restored(String, u32, Answer),
}

fn on(msg: Msg) -> String {
    act(&All::Save(msg))
}

fn hud_path(id: &str, rest: &str) -> String {
    [HUDS, "/", &tf2_ui::encode(id), rest].concat()
}

/// This page, for one who comes back from signing in: with the draft, which is kept as the page is left.
pub(crate) fn way_back(core: &Core) -> String {
    let editor = "/tf2/hud-editor/editor";
    match core.as_draft(0.0) {
        Some(draft) => tf2_ui::asking(editor, &[("draft", &draft.id)]),
        None => editor.to_owned(),
    }
}

/// Asks for an account, and goes away for Escape too.
pub(crate) fn sign_in(feature: &str, core: &Core, close: &str) -> Html {
    html! { div data-escape=(close) { (tf2_ui::sign_in(feature, &way_back(core), close)) } }
}

#[cfg(target_arch = "wasm32")]
fn site() -> String {
    kit::browser::window().location().origin().unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn site() -> String {
    "https://site.test".to_owned()
}

/// Why the site would not: in its words, or in ours when it had none.
fn refusal(text: &str) -> String {
    #[derive(Deserialize)]
    struct Refused {
        error: String,
    }
    let said = read::<Refused>(text).map(|refused| refused.error).filter(|error| !error.is_empty());
    said.unwrap_or_else(|| t().s("save-failed", "Could not save. Try again.").to_owned())
}

/// The HUD in an answer. One without a name is none.
fn hud_in(answer: Answer) -> Result<Hud, String> {
    if !answer.ok() {
        return Err(refusal(&answer.text));
    }
    read::<Hud>(&answer.text).filter(|hud| !hud.id.is_empty()).ok_or_else(|| refusal(""))
}

impl Save {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Description(text) => core.describe(cx, |meta| meta.description = text),
            Msg::Tags(text) => self.tags = text,
            Msg::Message(text) => self.message = text,
            Msg::Visibility(visibility) => (self.visibility, core.menu) = (Some(visibility), None),
            Msg::Autosave => {
                core.prefer(cx, |prefs| prefs.cloud_autosave = !prefs.cloud_autosave);
                core.save_later(cx);
            }
            Msg::Save => self.save(core, cx),
            Msg::Copy(link) => {
                if let Some(link) = self.link(link, core) {
                    cx.command("copy", &link);
                }
            }
            Msg::Share => self.about(core, cx, "POST", "/share", Msg::Shared),
            Msg::Revoke => self.about(core, cx, "DELETE", "/share", Msg::Revoked),
            Msg::Restore(number) => {
                let path = ["/versions/", &number.to_string()].concat();
                self.about(core, cx, "POST", &path, move |id, answer| Msg::Restored(id, number, answer));
            }
            Msg::Lacks(turn, answer) => self.lacks(turn, answer, core, cx),
            Msg::Saved(turn, answer) => self.saved(turn, answer, core, cx),
            Msg::Known(id, answer) => {
                if let Some(hud) = hud_in(answer).ok().filter(|_| self.known.id == id) {
                    self.learn(&hud);
                }
            }
            Msg::Versions(id, answer) => {
                if let Some(versions) = answer.found().filter(|_| self.known.id == id) {
                    self.known.versions = versions;
                }
            }
            Msg::Shared(id, answer) => {
                #[derive(Deserialize)]
                struct Token {
                    token: String,
                }
                let why = refusal(&answer.text);
                match answer.found::<Token>() {
                    Some(Token { token }) if self.known.id == id => self.known.link = Some(token),
                    Some(_) => {}
                    None => core.say(cx, Tone::Error, why),
                }
            }
            Msg::Revoked(id, answer) => {
                if !answer.ok() {
                    return core.say(cx, Tone::Error, refusal(&answer.text));
                }
                if self.known.id == id {
                    self.known.link = None;
                }
                core.say(cx, Tone::Success, t().s("link-revoked", "Link revoked"));
            }
            Msg::Restored(id, number, answer) => match hud_in(answer) {
                Ok(_) => {
                    let said = t().with(
                        "restored",
                        "Restored v{{n}} as a new version — reopen the HUD to load it.",
                        &[("n", &number)],
                    );
                    core.say(cx, Tone::Success, said);
                    self.ask_versions(&id, cx);
                }
                Err(why) => core.say(cx, Tone::Error, why),
            },
        }
    }

    /// Does something with the HUD the dialog is about.
    fn about(
        &self,
        core: &Core,
        cx: &mut Cx<All>,
        method: &'static str,
        path: &str,
        then: impl FnOnce(String, Answer) -> Msg + 'static,
    ) {
        if let Some(id) = core.remote.clone() {
            cx.send(method, &hud_path(&id, path), None::<&()>, move |answer| All::Save(then(id, answer)));
        }
    }

    fn ask_versions(&self, id: &str, cx: &mut Cx<All>) {
        let of = id.to_owned();
        cx.get(&hud_path(id, "/versions"), move |answer| All::Save(Msg::Versions(of, answer)));
    }

    fn learn(&mut self, hud: &Hud) {
        self.known.visibility = Some(hud.visibility);
        self.known.link.clone_from(&hud.share_token);
        // What was chosen meanwhile stays.
        self.visibility = self.visibility.or(Some(hud.visibility));
    }

    /// The dialog has just opened.
    pub fn opened(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        self.tags = core.project.meta.tags.join(", ");
        self.site = site();
        self.visibility = None;
        let id = core.remote.clone().unwrap_or_default();
        if self.known.id != id {
            self.known = Known { id: id.clone(), ..Known::default() };
        }
        if core.member && !id.is_empty() {
            let of = id.clone();
            cx.get(&hud_path(&id, ""), move |answer| All::Save(Msg::Known(of, answer)));
            self.ask_versions(&id, cx);
        }
    }

    /// Saves a HUD that is in the account already. `quiet` is by itself, while the author works.
    pub fn quick(&mut self, quiet: bool, core: &mut Core, cx: &mut Cx<All>) {
        if !core.member || core.remote.is_none() || quiet && !core.prefs.cloud_autosave {
            return;
        }
        if quiet && core.saving == Saving::Failed && cx.now - self.failed_at < CLOUD_AGAIN_MS {
            return;
        }
        if let Some(job) = &mut self.job {
            // The one under way tells how it went, and what it lacks follows it.
            if !quiet && job.draft == core.draft {
                (job.loud, self.again) = (true, true);
            }
            return;
        }
        let body =
            drafts::Save { autosave: Some(quiet), ..drafts::Save::of(&core.project.meta, &core.project.overlay) };
        self.begin(body, None, !quiet, false, core, cx);
    }

    /// From the dialog: a new version, or the first.
    fn save(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        // Without a draft's name nobody could tell whose answer it was.
        if self.job.is_some() || !core.member || core.draft.is_empty() {
            return;
        }
        let tags = self.tags.split(',').map(|tag| tag.trim().to_lowercase()).filter(|tag| !tag.is_empty());
        let tags: Vec<String> = tags.take(MOST_TAGS).collect();
        if core.too_much().is_none() && tags != core.project.meta.tags {
            core.describe(cx, |meta| meta.tags = tags);
        }
        let message = (!self.message.is_empty()).then(|| self.message.clone());
        let mut body = drafts::Save { message, ..drafts::Save::of(&core.project.meta, &core.project.overlay) };
        if core.remote.is_none() {
            body.visibility = Some(self.visibility.unwrap_or_default());
            body.base_commit = Some(core.index().map(|index| index.source.commit.clone()).unwrap_or_default());
            body.fork_of_id.clone_from(&core.fork_of);
        }
        self.begin(body, self.visibility, true, true, core, cx);
    }

    fn begin(
        &mut self,
        body: drafts::Save,
        visibility: Option<Visibility>,
        loud: bool,
        dialog: bool,
        core: &mut Core,
        cx: &mut Cx<All>,
    ) {
        if let Some(why) = too_much(&core.project.overlay) {
            // Trying again would not help: the next edit does.
            if !dialog {
                core.saving = Saving::Failed;
            }
            if loud {
                core.say(cx, Tone::Error, why);
            }
            return;
        }
        self.turn += 1;
        let overlay = core.project.overlay.clone();
        self.job = Some(Job {
            draft: core.draft.clone(),
            remote: core.remote.clone(),
            hashes: contents(&overlay).into_keys().collect(),
            overlay,
            edits: core.edits,
            body,
            loud,
            dialog,
            visibility,
            step: Step::Asking,
            asked: 0,
            missing: Vec::new(),
            begun: 0,
            sent: 0,
        });
        core.saving = Saving::Now;
        self.go_on(cx);
    }

    /// The next thing the job has to do.
    fn go_on(&mut self, cx: &mut Cx<All>) {
        let turn = self.turn;
        let Some(job) = &mut self.job else { return };
        if let Some(some) = job.hashes.chunks(MOST_ASKED).nth(job.asked) {
            job.asked += 1;
            let ask = BTreeMap::from([("hashes", some)]);
            return cx.send("POST", "/api/tf2-hud/blobs/check", Some(&ask), move |answer| {
                All::Save(Msg::Lacks(turn, answer))
            });
        }
        if job.sent < job.missing.len() {
            job.step = Step::Sending;
            while job.begun < job.missing.len() && job.begun - job.sent < LINES {
                let file = &job.missing[job.begun];
                job.begun += 1;
                let name = file.sha1.hex();
                io::put(&name, file.bytes().to_vec());
                cx.command("upload", &(turn, name));
            }
            return;
        }
        job.step = Step::Saving;
        let then = move |answer| All::Save(Msg::Saved(turn, answer));
        match &job.remote {
            Some(id) => cx.send("PUT", &hud_path(id, ""), Some(&job.body), then),
            None => cx.send("POST", HUDS, Some(&job.body), then),
        }
    }

    fn lacks(&mut self, turn: u32, answer: Answer, core: &mut Core, cx: &mut Cx<All>) {
        #[derive(Deserialize)]
        struct Lacks {
            missing: BTreeSet<Sha1>,
        }
        let Some(job) = self.job.as_mut().filter(|job| turn == self.turn && job.step == Step::Asking) else { return };
        let why = refusal(&answer.text);
        let Some(Lacks { missing }) = answer.found() else { return self.failed(why, core, cx) };
        let files = contents(&job.overlay);
        job.missing.extend(missing.iter().filter_map(|sha1| files.get(sha1).map(|file| (*file).clone())));
        self.go_on(cx);
    }

    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        if name != "sent" {
            return;
        }
        let Some((turn, status, text)) = read::<(u32, u16, String)>(data) else { return };
        let Some(job) = self.job.as_mut().filter(|job| turn == self.turn && job.step == Step::Sending) else { return };
        if !(200..300).contains(&status) {
            return self.failed(refusal(&text), core, cx);
        }
        job.sent += 1;
        self.go_on(cx);
    }

    fn saved(&mut self, turn: u32, answer: Answer, core: &mut Core, cx: &mut Cx<All>) {
        let Some(job) = self.job.as_mut().filter(|_| turn == self.turn) else { return };
        let hud = hud_in(answer).and_then(|hud| match &job.remote {
            Some(id) if *id != hud.id => Err(refusal("")),
            _ => Ok(hud),
        });
        let showing = job.step == Step::Showing;
        let own = core.draft == job.draft;
        let hud = match hud {
            Ok(hud) => hud,
            Err(why) if showing => {
                // The files are saved all the same.
                core.say(cx, Tone::Error, why);
                self.job = None;
                return self.over(core, cx);
            }
            Err(why) => return self.failed(why, core, cx),
        };
        if own && !showing {
            core.saved_as(&hud.id, Some(&hud.slug).filter(|slug| !slug.is_empty()).map(String::as_str));
            if core.edits != job.edits {
                core.saving = Saving::Changed;
            }
            // The draft on this device is to know which HUD it is.
            cx.later(0.0, All::Keep(core.edits));
        }
        if let Some(visibility) = job.visibility.filter(|visibility| *visibility != hud.visibility && !showing) {
            job.step = Step::Showing;
            job.remote = Some(hud.id.clone());
            let ask = BTreeMap::from([("visibility", visibility)]);
            return cx
                .send("PUT", &hud_path(&hud.id, ""), Some(&ask), move |answer| All::Save(Msg::Saved(turn, answer)));
        }
        let (loud, dialog) = (job.loud, job.dialog);
        self.job = None;
        if own && dialog {
            if self.known.id != hud.id {
                self.known = Known { id: hud.id.clone(), ..Known::default() };
            }
            self.learn(&hud);
            self.ask_versions(&hud.id, cx);
        }
        if dialog {
            self.message.clear();
        }
        self.again &= own;
        let more = self.again && core.saving == Saving::Changed;
        if loud && !more {
            core.say(cx, Tone::Success, t().s("saved-account", "Saved to your account"));
        }
        self.over(core, cx);
    }

    fn failed(&mut self, why: String, core: &mut Core, cx: &mut Cx<All>) {
        let Some(job) = self.job.take() else { return };
        (self.again, self.failed_at) = (false, cx.now);
        if core.draft == job.draft {
            core.saving = Saving::Failed;
        }
        if job.loud {
            core.say(cx, Tone::Error, why);
        }
        self.over(core, cx);
    }

    /// A job has ended. What was edited meanwhile, or belongs to a HUD that was opened meanwhile, has its turn.
    fn over(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        // Uploads that still run are heard no more.
        self.turn += 1;
        if std::mem::take(&mut self.again) && core.saving == Saving::Changed {
            self.quick(false, core, cx);
        } else {
            core.save_later(cx);
        }
    }

    pub fn copied(&mut self, done: bool, core: &mut Core, cx: &mut Cx<All>) {
        if done {
            core.say(cx, Tone::Success, t().s("copied", "Copied"));
        } else {
            core.say(cx, Tone::Error, t().s("copy-failed", "Could not copy. Select the text and copy it yourself."));
        }
    }

    fn link(&self, link: Link, core: &Core) -> Option<String> {
        let (path, name) = match link {
            Link::Private => ("/tf2/hud-editor/s/", self.known.link.as_ref()?),
            Link::Public => {
                self.known.visibility.filter(|visibility| *visibility != Visibility::Private)?;
                ("/tf2/hud-editor/h/", core.slug.as_ref()?)
            }
        };
        Some([&self.site, path, name].concat())
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let away = act(&All::Away);
        if !core.member {
            return sign_in(t.s("feature-save", "Save HUDs to your account"), core, &away);
        }
        let meta = &core.project.meta;
        let busy = self.job.as_ref();
        // The dialog stays for the save that it began.
        let held = busy.is_some_and(|job| job.dialog);
        let close = if held { "" } else { &away };
        let save = match busy {
            Some(job) if job.step == Step::Sending => t.with(
                "uploading",
                "Uploading {{done}}/{{total}}…",
                &[("done", &job.sent), ("total", &job.missing.len())],
            ),
            Some(_) => t.s("saving", "Saving…").into(),
            None if core.remote.is_some() => t.s("save-version", "Save new version").into(),
            None => t.s("save-to-account", "Save to account").into(),
        };
        let foot = html! {
            (Btn { kind: Kind::Ghost, text: t.s("close", "Close"), press: away.clone(), off: held, ..Btn::default() }.html())
            (Btn { kind: Kind::Primary, text: &save, press: on(Msg::Save), off: busy.is_some(), ..Btn::default() }.html())
        };
        Modal { title: t.s("save-share", "Save & share"), close, wide: true, ..Modal::default() }.html(
            html! {
                div class="grid gap-4 sm:grid-cols-2" {
                    (self.words(meta))
                    div class="space-y-3" {
                        (self.who(core))
                        (labelled(t.s("version-note", "Version note (optional)"), html! {
                            input value=(self.message) maxlength="200" placeholder=(t.s("version-note-ph", "What changed?"))
                                data-input=(r#"{"Save":{"Message":"$value"}}"#) class={ (FIELD) "h-8 w-full" };
                        }))
                        label class="flex items-center justify-between gap-3 text-xs text-app-text-muted pointer-coarse:min-h-11" {
                            @let name = t.s("cloud-autosave", "Autosave changes to my account");
                            (name)
                            (tick(name, core.prefs.cloud_autosave, &on(Msg::Autosave)))
                        }
                        @if core.remote.is_some() { (self.share(core)) } @else {
                            p class="text-xs text-app-text-dim" { (t.s("save-first", "Save once to get share links.")) }
                        }
                    }
                }
                @if core.remote.is_some() && !self.known.versions.is_empty() { (self.history()) }
            },
            Some(foot),
        )
    }

    fn words(&self, meta: &Meta) -> Html {
        let t = t();
        html! {
            div class="space-y-3" {
                (labelled(t.s("hud-name", "HUD name"), html! {
                    input value=(meta.name) maxlength="80" data-input=(r#"{"Name":"$value"}"#)
                        class="h-10 w-full min-w-0 rounded-app-sm border border-app-border-bright bg-app-bg px-2 text-sm text-app-text placeholder:text-app-text-dim focus-visible:border-app-accent pointer-coarse:h-11 pointer-coarse:text-base";
                }))
                (labelled(t.s("description", "Description"), html! {
                    textarea maxlength="2000" rows="4" data-input=(r#"{"Save":{"Description":"$value"}}"#)
                        class="w-full resize-y rounded-app-sm border border-app-border-bright bg-app-bg p-2 text-xs text-app-text pointer-coarse:text-base" { (meta.description) }
                }))
                (labelled(t.s("tags", "Tags (comma separated)"), html! {
                    input value=(self.tags) placeholder="minimal, dark, competitive" data-input=(r#"{"Save":{"Tags":"$value"}}"#)
                        class={ (FIELD) "h-8 w-full" };
                }))
            }
        }
    }

    fn who(&self, core: &Core) -> Html {
        let t = t();
        let name = t.s("visibility", "Visibility");
        // What it is in the account is not known yet, and is not to be guessed.
        let unknown = core.remote.is_some() && self.visibility.is_none();
        let now = self.visibility.or((!unknown).then_some(Visibility::Private));
        let choice = |visibility, label| Choice {
            label,
            pick: on(Msg::Visibility(visibility)),
            on: now == Some(visibility),
            group: "",
        };
        html! {
            div class="flex flex-col gap-1 text-xs text-app-text-muted" {
                span aria-hidden="true" { (name) }
                (Select {
                    id: "visibility",
                    label: name,
                    open: core.menu.as_deref() == Some("visibility"),
                    toggle: act(&All::Menu("visibility".into())),
                    close: act(&All::Close),
                    choices: vec![
                        choice(Visibility::Private, t.s("vis-private", "Private — only you")),
                        choice(Visibility::Unlisted, t.s("vis-unlisted", "Unlisted — anyone with the link")),
                        choice(Visibility::Public, t.s("vis-public", "Public — shown in the workshop")),
                    ],
                    class: "h-8 w-full",
                    off: false,
                }.html())
            }
        }
    }

    fn share(&self, core: &Core) -> Html {
        let t = t();
        let line = |link: Link, name: &str| {
            let Some(to) = self.link(link, core) else { return html! {} };
            html! {
                div class="flex items-center gap-1" {
                    input readonly value=(to) aria-label=(name) class={ (FIELD) "h-8 w-full" };
                    (Btn { icon: Some(icons::COPY), text: t.s("copy", "Copy"), press: on(Msg::Copy(link)), ..Btn::default() }.html())
                    @if link == Link::Public {
                        a href=(to) target="_blank" rel="noreferrer" aria-label=(t.s("open", "Open"))
                            class="inline-flex size-8 shrink-0 items-center justify-center rounded-app-sm text-app-text-muted hover:bg-app-surface-hover pointer-coarse:size-11" {
                            (icon(icons::EXTERNAL_LINK, "size-4"))
                        }
                    }
                }
            }
        };
        html! {
            div class="space-y-2 rounded-app-sm border border-app-border p-3" {
                h3 class="tf2hud-panel-head" { (t.s("share", "Share")) }
                (line(Link::Public, t.s("public-link", "Public link")))
                @if self.known.link.is_some() {
                    div class="space-y-1" {
                        (line(Link::Private, t.s("share-link", "Private share link")))
                        (Btn { size: Size::Xs, kind: Kind::Ghost, icon: Some(icons::LINK_2_OFF), text: t.s("revoke-link", "Revoke link"), press: on(Msg::Revoke), ..Btn::default() }.html())
                    }
                } @else {
                    (Btn { icon: Some(icons::LINK_2), text: t.s("create-link", "Create share link"), press: on(Msg::Share), ..Btn::default() }.html())
                }
                p class="text-[11px] text-app-text-dim" {
                    (t.s("share-hint", "A share link opens the latest saved version read-only, even for a private HUD."))
                }
            }
        }
    }

    fn history(&self) -> Html {
        let t = t();
        html! {
            div class="mt-4" {
                h3 class="tf2hud-panel-head mb-1" { (t.s("version-history", "Version history")) }
                ul class="max-h-40 divide-y divide-app-border overflow-y-auto rounded-app-sm border border-app-border" {
                    @for version in &self.known.versions {
                        li data-key=(version.number) class="flex items-center justify-between gap-2 px-3 py-1.5 text-xs" {
                            span class="min-w-0 truncate text-app-text" {
                                "v" (version.number) " · "
                                @if version.message.is_empty() { (t.s("no-note", "no note")) } @else { (version.message) }
                            }
                            span class="shrink-0 text-app-text-dim" { (moment(&version.created_at)) }
                            (Btn {
                                size: Size::Xs,
                                kind: Kind::Ghost,
                                text: t.s("restore", "Restore"),
                                label: Some(&[t.s("restore", "Restore"), " v", &version.number.to_string()].concat()),
                                press: on(Msg::Restore(version.number)),
                                ..Btn::default()
                            }.html())
                        }
                    }
                }
            }
        }
    }
}

fn labelled(name: &str, field: Html) -> Html {
    html! { label class="flex flex-col gap-1 text-xs text-app-text-muted" { (name) (field) } }
}

/// The day and the hour of an ISO date.
fn moment(iso: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    return tf2_ui::dates::moment(js_sys::Date::parse(iso));
    #[cfg(not(target_arch = "wasm32"))]
    iso.to_owned()
}
