//! The editor's own state: the project, what is picked and shown, and what follows from both (`lib/tf2-hud/store.ts` and
//! `use-scene.ts`). The panels read it and change it by its methods. What follows from it, the scene first of all, is
//! made anew by [`Core::follow`] after every message, and only when something it is made from is another.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use kit::{Cx, words};
use serde::{Deserialize, Serialize};
use tf2_hud::anim::{Controller, Looks, Panels, Rest, Script, TICK_MS, manifest_files, panels, style};
use tf2_hud::assets::fonts::Fonts;
use tf2_hud::blocks::Block;
use tf2_hud::blocks::actions::{Change, Desk};
use tf2_hud::drafts::{Draft, too_much};
use tf2_hud::language::{self, ENGLISH, Tokens, Words};
use tf2_hud::play::Tour;
use tf2_hud::project::base::Want;
use tf2_hud::project::{Base, Body, Index, Meta, Overlay, Project};
use tf2_hud::props::Reading;
use tf2_hud::scene::{Context, HUD_LAYOUT_FILE, Panel, Scene, base_closure, build};
use tf2_hud::scheme::Scheme;
use tf2_hud::state::State;
use tf2_hud::validate::{Issue, Severity};
use tf2_hud::view::{PREFS_KEY, Prefs, View};
use tf2_hud::{ai, anim, gate, pages, validate};
use tf2_ui::{Toasts, Tone};

use crate::Msg;

/// What every page is drawn with.
pub const SCHEME: &str = "resource/clientscheme.res";
const CORE_FILES: [&str; 3] = [SCHEME, "resource/sourcescheme.res", HUD_LAYOUT_FILE];

/// Beside the base's files, and in no list of them.
pub const LICENSE: &str = "LICENSE";

/// A file of so many bytes is long.
const LONG: usize = 24 * 1024;
const REST_MS: f64 = 140.0;
const KEEP_MS: f64 = 1200.0;
/// A file that could not be had is not asked for again so soon.
const LOST_MS: f64 = 15_000.0;
const CLOUD_MS: f64 = 4000.0;
pub const CLOUD_AGAIN_MS: f64 = 15_000.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ready {
    Loading,
    Yes,
    Failed,
}

/// How the HUD stands to the account's copy.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Saving {
    /// It is on this device alone.
    Local,
    Changed,
    Now,
    Saved,
    Failed,
}

/// One of the four numbers a panel stands by, as the preview shows what it is measured from.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Side {
    X,
    Y,
    Wide,
    Tall,
}

/// A question to the assistant from elsewhere in the editor.
#[derive(Clone)]
pub struct Question {
    /// What stands in its field, or is sent at once.
    pub prompt: String,
    pub send: bool,
    pub about: Option<ai::Context>,
}

/// All a scene is made from. Two that are equal make the same scene.
#[derive(Clone)]
struct Made {
    overlay: Overlay,
    base: u32,
    assets: u32,
    page: String,
    view: View,
    state: State,
    shown: Vec<String>,
    hidden: Vec<String>,
    looks: u32,
    language: String,
    armed: Option<String>,
}

impl Made {
    fn is(&self, other: &Self) -> bool {
        self.overlay.is(&other.overlay)
            && (self.base, self.assets, self.looks) == (other.base, other.assets, other.looks)
            && self.page == other.page
            && self.view == other.view
            && self.state == other.state
            && self.shown == other.shown
            && self.hidden == other.hidden
            && self.language == other.language
            && self.armed == other.armed
    }
}

pub struct Core {
    pub member: bool,
    pub project: Project,
    pub base: Base,
    pub ready: Ready,
    /// Files of the game the author gave, by path.
    pub assets: BTreeMap<String, Rc<[u8]>>,
    /// The faces the page has loaded from the HUD's own font files.
    pub fonts: Fonts,

    pub draft: String,
    /// The HUD of the account that it is.
    pub remote: Option<String>,
    pub slug: Option<String>,
    /// The HUD it was copied from, said with its first save.
    pub fork_of: Option<String>,
    pub saving: Saving,
    /// When it was last kept on this device.
    pub kept_at: Option<f64>,

    pub prefs: Prefs,
    pub view: View,
    pub state: State,
    pub tour: Tour,

    /// The panels that are picked, by id. The inspector has the last.
    pub picked: Vec<String>,
    /// The block that is worked on.
    pub block: Option<String>,
    pub hover: Option<String>,
    /// Panels shown and hidden by hand.
    pub shown: Vec<String>,
    pub hidden: Vec<String>,
    /// The number that is being edited, and its panel.
    pub measured: Option<(String, Side)>,
    /// In Play mode, the button under the pointer.
    pub armed: Option<String>,

    /// The files with a tab in the code pane, and the one that is shown.
    pub open: Vec<String>,
    pub active: Option<String>,
    /// A place in the shown file to go to. The number is another for each request.
    pub jump: Option<(String, usize, u32)>,

    /// Zip files' warnings, for the problems panel.
    pub warnings: Vec<String>,
    /// The problems of every file are asked for, and not only of those that changed.
    pub all_files: bool,
    pub question: Option<Question>,
    /// Something wants the HUD's animations.
    pub animate: bool,

    /// The menu that is open, by its id: one at a time in the whole editor.
    pub menu: Option<String>,
    pub toasts: Toasts,

    scheme: Rc<Scheme>,
    scheme_of: Option<(Rc<str>, &'static str)>,
    scene: Option<Rc<Scene>>,
    made: Option<Made>,
    loading: bool,
    tokens: Rc<Tokens>,
    tokens_of: Option<(Overlay, u32, u32, String)>,
    words: BTreeMap<String, (Rc<[u8]>, Rc<Words>)>,
    issues: Rc<Vec<Issue>>,
    issues_of: Option<(Overlay, u32, &'static str, bool)>,

    controller: Controller,
    script_of: Option<(Overlay, u32)>,
    rest: Panels,
    looks: u32,
    before: Option<State>,

    base_turn: u32,
    pictures_turn: u32,
    assets_turn: u32,
    jumps: u32,
    /// Counts edits: a wait for an older one is over.
    pub edits: u32,
    /// What follows from the edit of this number has not been done.
    held: Option<u32>,
    asked: BTreeMap<String, Want>,
    /// Files that could not be had, and when that was: every message asks for what is not there.
    lost: BTreeMap<String, f64>,
    /// Asked for together, and what waits for files.
    many: BTreeMap<String, (u32, Want)>,
    batches: u32,
    waiting: Vec<(Vec<String>, Msg)>,
}

impl Core {
    pub fn new(member: bool, prefs: Prefs) -> Self {
        Self {
            member,
            project: Project::default(),
            base: Base::default(),
            ready: Ready::Loading,
            assets: BTreeMap::new(),
            fonts: Fonts::default(),
            draft: String::new(),
            remote: None,
            slug: None,
            fork_of: None,
            saving: Saving::Local,
            kept_at: None,
            prefs,
            view: View::default(),
            state: State::default(),
            tour: Tour::new(pages::FIRST),
            picked: Vec::new(),
            block: None,
            hover: None,
            shown: Vec::new(),
            hidden: Vec::new(),
            measured: None,
            armed: None,
            open: Vec::new(),
            active: None,
            jump: None,
            warnings: Vec::new(),
            all_files: false,
            question: None,
            animate: false,
            menu: None,
            toasts: Toasts::default(),
            scheme: Rc::default(),
            scheme_of: None,
            scene: None,
            made: None,
            loading: true,
            tokens: Rc::default(),
            tokens_of: None,
            words: BTreeMap::new(),
            issues: Rc::default(),
            issues_of: None,
            controller: Controller::default(),
            script_of: None,
            rest: Panels::new(),
            looks: 0,
            before: None,
            base_turn: 0,
            pictures_turn: 0,
            assets_turn: 0,
            jumps: 0,
            edits: 0,
            held: None,
            asked: BTreeMap::new(),
            lost: BTreeMap::new(),
            many: BTreeMap::new(),
            batches: 0,
            waiting: Vec::new(),
        }
    }

    // What there is.

    pub fn index(&self) -> Option<&Index> {
        self.base.index()
    }
    /// A file's text as it is now. None while it is on its way, for one that is deleted, and for one that is no text.
    pub fn text(&self, path: &str) -> Option<Rc<str>> {
        self.project.text(&self.base, path)
    }
    pub fn bytes(&self, path: &str) -> Option<Rc<[u8]>> {
        match self.project.overlay.get(path) {
            Some(file) => file.map(|file| match &file.body {
                Body::Text(text) => text.as_bytes().into(),
                Body::Bytes(bytes) => Rc::clone(bytes),
            }),
            None => self.base.bytes(path).or_else(|| self.assets.get(path)).cloned(),
        }
    }
    pub fn has(&self, path: &str) -> bool {
        match self.project.overlay.get(path) {
            Some(file) => file.is_some(),
            None => self.index().is_some_and(|index| index.has(path)) || self.assets.contains_key(path),
        }
    }
    pub fn paths(&self) -> Vec<Rc<str>> {
        self.project.overlay.paths(self.index())
    }
    pub fn page(&self) -> Option<pages::Shown> {
        pages::shown(&self.tour.page)
    }
    pub fn scheme(&self) -> &Rc<Scheme> {
        &self.scheme
    }
    /// None until the page's files are there.
    pub fn scene(&self) -> Option<&Rc<Scene>> {
        self.scene.as_ref()
    }
    pub fn is_loading(&self) -> bool {
        self.loading
    }
    pub fn issues(&self) -> &Rc<Vec<Issue>> {
        &self.issues
    }
    pub fn tokens(&self) -> &Rc<Tokens> {
        &self.tokens
    }
    /// The worst of what is wrong in a file, but for what is only good to know.
    pub fn worst(&self, path: &str) -> Option<Severity> {
        let here = self.issues.iter().filter(|issue| issue.path == path).map(|issue| issue.severity);
        here.filter(|severity| *severity != Severity::Info).min_by_key(|severity| *severity == Severity::Warning)
    }
    pub fn panel(&self, id: &str) -> Option<&Panel> {
        self.scene.as_ref()?.nodes.iter().find(|panel| panel.id == id)
    }
    /// The panel the inspector is about.
    pub fn picked(&self) -> Option<&Panel> {
        self.panel(self.picked.last()?)
    }
    pub fn all_picked(&self) -> Vec<&Panel> {
        let Some(scene) = &self.scene else { return Vec::new() };
        scene.nodes.iter().filter(|panel| self.picked.contains(&panel.id)).collect()
    }
    pub fn reading(&self) -> Reading {
        self.view.reading()
    }
    /// For the changes of `tf2_hud::blocks` and `panel_edit`: `core.desk(|desk| blocks::rename(desk, id, name))`.
    pub fn desk<T>(&self, with: impl FnOnce(Desk) -> T) -> T {
        with(Desk { read: &|path| self.text(path), reading: self.reading() })
    }
    pub fn blocks(&self) -> Vec<Block> {
        self.desk(|desk| desk.blocks())
    }
    /// The language the HUD's words are in: the one that was picked, or the site's when the game has it.
    pub fn language(&self) -> String {
        if self.prefs.language.is_empty() {
            language::for_site(words::language(), |path| self.has(path)).to_owned()
        } else {
            self.prefs.language.clone()
        }
    }
    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    // Files.

    /// Asks for files of the base that are not here yet.
    pub fn want<'a>(&mut self, cx: &mut Cx<Msg>, paths: impl IntoIterator<Item = &'a str>) {
        let lost = &self.lost;
        let paths = paths.into_iter().filter(|path| lost.get(*path).is_none_or(|at| cx.now - at > LOST_MS));
        for want in self.base.wants(paths) {
            cx.command("base", &(&want.path, want.url(false), want.url(true)));
            self.asked.insert(want.path.clone(), want);
        }
    }
    /// Sends `msg` once none of these files is on its way any more: each is here, or cannot be had.
    pub fn once<'a>(&mut self, cx: &mut Cx<Msg>, paths: impl IntoIterator<Item = &'a str>, msg: Msg) {
        let paths: Vec<String> = paths.into_iter().map(str::to_owned).collect();
        self.want(cx, paths.iter().map(String::as_str));
        self.waiting.push((paths, msg));
    }
    /// Asks for hundreds of files in one go, which come together ([`Core::once`] waits for them too). One by one each
    /// would draw the HUD anew. The [`LICENSE`] of them all comes too.
    pub fn want_many<'a>(&mut self, cx: &mut Cx<Msg>, paths: impl IntoIterator<Item = &'a str>) {
        let mut wants = self.base.wants(paths);
        if self.base.bytes(LICENSE).is_none() {
            wants.push(Want { path: LICENSE.into(), sha1: None, bundled: true });
        }
        self.batches += 1;
        let files: Vec<_> = wants.iter().map(|want| (&want.path, want.url(false), want.url(true))).collect();
        cx.command("many", &(self.batches, files));
        self.many.extend(wants.into_iter().map(|want| (want.path.clone(), (self.batches, want))));
    }
    pub fn has_many_to_come(&self) -> bool {
        !self.many.is_empty()
    }
    /// All of one batch that could be had is here (`io::take`).
    pub fn came_many(&mut self, batch: u32) {
        let (came, others) = std::mem::take(&mut self.many).into_iter().partition(|(_, (of, _))| *of == batch);
        self.many = others;
        let came: BTreeMap<String, (u32, Want)> = came;
        for (path, (_, want)) in came {
            match crate::io::take(&path) {
                Some(bytes) => self.base.came(&path, bytes),
                None => self.base.failed(&want),
            }
        }
        self.base_turn += 1;
    }
    /// A file of the base is here, or could not be had.
    pub fn came(&mut self, path: &str, bytes: Option<Vec<u8>>, now: f64) {
        let Some(want) = self.asked.remove(path) else { return };
        match bytes {
            Some(bytes) => {
                self.base.came(path, bytes);
                // A page has hundreds of pictures, and none of them is in what is laid out.
                if path.starts_with("materials/") {
                    self.pictures_turn += 1;
                } else {
                    self.base_turn += 1;
                }
            }
            None => {
                self.lost.insert(path.to_owned(), now);
                self.base.failed(&want);
            }
        }
    }
    /// Whether a file of the base that was asked for may still come.
    pub fn is_coming(&self, path: &str) -> bool {
        self.asked.contains_key(path)
    }
    /// Whether a file that is not here can be had: it is on its way, or nobody asked for it yet.
    pub fn may_come(&self, path: &str) -> bool {
        self.is_coming(path) || self.index().is_some_and(|index| index.has(path)) || self.base.may_have(path)
    }
    pub fn give_assets(&mut self, files: impl IntoIterator<Item = (String, Vec<u8>)>) {
        self.assets = files.into_iter().map(|(path, bytes)| (path, bytes.into())).collect();
        self.assets_turn += 1;
    }
    /// Another number when files of the game have come: what was made of them is old.
    pub fn assets_turn(&self) -> (u32, u32) {
        (self.base_turn + self.pictures_turn, self.assets_turn)
    }

    /// After every change of the files or of what the project is called.
    pub fn changed(&mut self, cx: &mut Cx<Msg>) {
        self.edits += 1;
        self.saving = if self.remote.is_some() { Saving::Changed } else { Saving::Local };
        cx.later(KEEP_MS, Msg::Keep(self.edits));
        self.save_later(cx);
    }
    /// The account's copy follows once the author pauses.
    pub fn save_later(&self, cx: &mut Cx<Msg>) {
        let ms = match self.saving {
            Saving::Changed => CLOUD_MS,
            Saving::Failed => CLOUD_AGAIN_MS,
            _ => return,
        };
        if self.member && self.remote.is_some() && self.prefs.cloud_autosave {
            cx.later(ms, Msg::SaveBy(self.edits));
        }
    }
    /// Edits with one `key` that follow each other soon are one step of the history.
    pub fn write(&mut self, cx: &mut Cx<Msg>, path: &str, text: &str, key: Option<&str>) {
        if self.text(path).as_deref() != Some(text) {
            self.project.write_text(self.base.index.as_deref(), path, text, key, cx.clock);
            self.changed(cx);
        }
    }
    /// Does what `tf2_hud` worked out. False for none.
    pub fn apply(&mut self, cx: &mut Cx<Msg>, change: Option<Change>) -> bool {
        let Some(Change { label, files, key, focus }) = change else { return false };
        if let Some(block) = focus {
            self.block = block;
        }
        if !files.0.is_empty() {
            let files = files.0.iter().map(|(path, text)| (&**path, text.as_str()));
            self.project.write_all(self.base.index.as_deref(), &label, files, key.as_deref(), cx.clock);
            self.changed(cx);
        }
        true
    }
    /// Files as they are to be, in one step.
    pub fn put(&mut self, cx: &mut Cx<Msg>, label: &str, next: Overlay) {
        self.project.commit(label, next, None, cx.clock);
        self.changed(cx);
    }
    pub fn create(&mut self, cx: &mut Cx<Msg>, path: &str, text: &str) -> Option<String> {
        let path = self.project.create(self.base.index.as_deref(), path, text, cx.clock)?;
        self.changed(cx);
        self.open(cx, &path);
        Some(path)
    }
    /// A file, or with a `/` at its end a folder.
    pub fn delete(&mut self, cx: &mut Cx<Msg>, path: &str) {
        let gone = self.project.delete(self.base.index.as_deref(), path, cx.clock);
        let is_gone = |path: &String| gone.iter().any(|gone| **gone == **path);
        self.open.retain(|path| !is_gone(path));
        self.active = self.active.take().filter(|path| !is_gone(path));
        self.changed(cx);
    }
    /// False when the name cannot be, or a file that moves is not here yet: it is asked for then.
    pub fn rename(&mut self, cx: &mut Cx<Msg>, from: &str, to: &str) -> bool {
        let moves: Vec<_> = self
            .paths()
            .into_iter()
            .filter(|path| **path == *from || from.ends_with('/') && path.starts_with(from))
            .collect();
        let missing: Vec<_> =
            moves.iter().filter(|path| self.project.file(&self.base, path).is_none()).map(|path| &**path).collect();
        if !missing.is_empty() {
            self.want(cx, missing);
            return false;
        }
        let Some(to) = self.project.rename(&self.base, from, to, cx.clock) else { return false };
        for path in self.open.iter_mut().chain(self.active.as_mut()) {
            if let Some(rest) = path.strip_prefix(from) {
                *path = [&*to, rest].concat();
            }
        }
        self.changed(cx);
        true
    }
    pub fn revert(&mut self, cx: &mut Cx<Msg>, path: &str) {
        self.project.revert(path, cx.clock);
        self.changed(cx);
    }
    pub fn revert_all(&mut self, cx: &mut Cx<Msg>) {
        if !self.project.overlay.is_empty() {
            self.project.revert_all(cx.clock);
            self.changed(cx);
        }
    }
    /// Back, less than 0, or forth in the history.
    pub fn travel(&mut self, cx: &mut Cx<Msg>, steps: isize) {
        if self.project.travel(steps) {
            self.changed(cx);
        }
    }
    pub fn describe(&mut self, cx: &mut Cx<Msg>, with: impl FnOnce(&mut Meta)) {
        with(&mut self.project.meta);
        self.changed(cx);
    }

    // Projects.

    /// Something is typed in a file. What follows from it waits: until the letter is on the screen, and in a long file
    /// until the keys rest, where it takes longer than there is between two of them.
    pub fn typed(&mut self, cx: &mut Cx<Msg>, length: usize) {
        self.held = Some(self.edits);
        cx.later(if length > LONG { REST_MS } else { 0.0 }, Msg::Rested(self.edits));
    }
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }
    /// The keys rest, or something else than typing is done. False when nothing waited, or a key came since `edits`.
    pub fn rested(&mut self, edits: u32) -> bool {
        self.held.take_if(|held| *held == edits).is_some()
    }

    /// Another project takes the place of this one.
    pub fn load(&mut self, draft: String, meta: Meta, overlay: Overlay) {
        self.project = Project::new(meta, overlay);
        self.draft = draft;
        (self.remote, self.slug, self.fork_of) = (None, None, None);
        self.saving = Saving::Local;
        self.kept_at = None;
        (self.open, self.active, self.jump) = (Vec::new(), None, None);
        (self.picked, self.block, self.hover) = (Vec::new(), None, None);
        (self.shown, self.hidden) = (Vec::new(), Vec::new());
        self.warnings = Vec::new();
        self.edits += 1;
    }
    /// It is a HUD of the account now.
    pub fn saved_as(&mut self, id: &str, slug: Option<&str>) {
        self.remote = Some(id.to_owned());
        if let Some(slug) = slug {
            self.slug = Some(slug.to_owned());
        }
        self.saving = Saving::Saved;
    }
    /// What this device keeps. None for the game's own HUD, untouched.
    pub fn as_draft(&self, now: f64) -> Option<Draft> {
        let draft = Draft {
            id: self.draft.clone(),
            meta: self.project.meta.clone(),
            updated_at: now,
            overlay: self.project.overlay.clone(),
            remote_id: self.remote.clone(),
        };
        draft.is_worth_keeping().then_some(draft)
    }
    /// Why the account would not take it.
    pub fn too_much(&self) -> Option<String> {
        too_much(&self.project.overlay)
    }

    // What is looked at.

    pub fn show_page(&mut self, id: &str) {
        let Some(patch) = pages::shown(id).map(|_| pages::page(id).and_then(|page| page.state.as_ref())) else {
            return;
        };
        if let Some(patch) = patch {
            self.state = std::mem::take(&mut self.state).with(patch);
        }
        id.clone_into(&mut self.tour.page);
        self.another_page();
    }
    /// Nothing that was picked is on another page.
    pub fn another_page(&mut self) {
        (self.picked, self.hover, self.armed) = (Vec::new(), None, None);
        (self.shown, self.hidden) = (Vec::new(), Vec::new());
    }
    pub fn pick(&mut self, id: Option<&str>) {
        self.picked = id.map(str::to_owned).into_iter().collect();
    }
    /// Adds a panel to those that are picked, or takes it away.
    pub fn pick_too(&mut self, id: &str) {
        let had = self.picked.iter().any(|one| one == id);
        self.picked.retain(|one| one != id);
        if !had {
            self.picked.push(id.to_owned());
        }
    }
    pub fn pick_all(&mut self, ids: impl IntoIterator<Item = String>) {
        self.picked.clear();
        for id in ids {
            if !self.picked.contains(&id) {
                self.picked.push(id);
            }
        }
    }
    /// Shows or hides a panel, whatever its file says.
    pub fn force(&mut self, id: &str, shown: bool) {
        self.shown.retain(|one| one != id);
        self.hidden.retain(|one| one != id);
        if shown { &mut self.shown } else { &mut self.hidden }.push(id.to_owned());
    }
    pub fn play(&mut self, on: bool) {
        self.view.play = on;
        self.tour.back.clear();
        self.armed = None;
        if on {
            self.picked.clear();
        } else {
            self.tour.forget();
        }
    }
    pub fn open(&mut self, cx: &mut Cx<Msg>, path: &str) {
        if !self.open.iter().any(|had| had == path) {
            self.open.push(path.to_owned());
        }
        self.active = Some(path.to_owned());
        self.want(cx, [path]);
    }
    pub fn close(&mut self, path: &str) {
        self.open.retain(|had| had != path);
        if self.active.as_deref() == Some(path) {
            self.active = self.open.last().cloned();
        }
    }
    /// Shows a place in a file, in bytes from its start.
    pub fn jump(&mut self, cx: &mut Cx<Msg>, path: &str, at: usize) {
        self.open(cx, path);
        self.jumps += 1;
        self.jump = Some((path.to_owned(), at, self.jumps));
    }
    pub fn prefer(&mut self, cx: &mut Cx<Msg>, with: impl FnOnce(&mut Prefs)) {
        with(&mut self.prefs);
        cx.store(PREFS_KEY, &self.prefs.write());
    }

    pub fn say(&mut self, cx: &mut Cx<Msg>, tone: Tone, text: impl Into<String>) {
        self.toasts.say(cx, tone, text, Msg::ToastGone);
    }

    // What follows.

    /// Makes anew what is made from something that is another now, and asks for the files it lacks.
    pub fn follow(&mut self, cx: &mut Cx<Msg>) {
        for (paths, msg) in std::mem::take(&mut self.waiting) {
            let on_its_way = |path: &String| self.asked.contains_key(path) || self.many.contains_key(path);
            if paths.iter().any(on_its_way) {
                self.waiting.push((paths, msg));
            } else {
                cx.later(0.0, msg);
            }
        }
        if self.ready != Ready::Yes {
            return;
        }
        let page = self.page();
        let mut files: Vec<Cow<str>> = CORE_FILES.map(Cow::Borrowed).to_vec();
        files.extend(page.iter().flat_map(|page| page.files.iter().cloned()));
        let language = self.language();
        files.extend([language::language_file(ENGLISH).into(), language::language_file(&language).into()]);
        let names: Vec<&str> = page.iter().flat_map(|page| page.files.iter().map(|file| &**file)).collect();
        files.extend(
            base_closure(&names, &|path| self.text(path).map(|text| Cow::Owned(text.to_string())))
                .into_iter()
                .map(Cow::Owned),
        );
        let playing = self.animate || self.view.play;
        if playing {
            files.push(anim::MANIFEST.into());
            files.extend(self.text(anim::MANIFEST).iter().flat_map(|text| manifest_files(text)).map(Cow::Owned));
        }
        self.want(cx, files.iter().map(|file| &**file));
        self.loading = names.iter().any(|name| self.has(name) && self.text(name).is_none());

        let env = self.view.env;
        let text = self.text(SCHEME);
        let same = match (&self.scheme_of, &text) {
            (Some((had, of)), Some(text)) => *of == env && (Rc::ptr_eq(had, text) || had == text),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.scheme = text.as_ref().map(|text| Rc::new(Scheme::read(text, self.reading().env))).unwrap_or_default();
            self.scheme_of = text.map(|text| (text, env));
            self.made = None;
        }
        self.translate(&language);
        self.move_on(&names, playing, cx.now);
        self.draw(&names, language);
        self.look_over();
    }

    fn translate(&mut self, language: &str) {
        if self.tokens_of.as_ref().is_some_and(|(overlay, base, assets, of)| {
            overlay.is(&self.project.overlay)
                && (*base, *assets) == (self.base_turn, self.assets_turn)
                && of == language
        }) {
            return;
        }
        let paths: Vec<Rc<str>> =
            self.project.overlay.iter().filter(|(_, file)| file.is_some()).map(|(path, _)| Rc::clone(path)).collect();
        let mut wanted: Vec<String> = language::game_files(ENGLISH).into();
        wanted.extend(language::game_files(language));
        wanted.extend(language::hud_files(paths.iter().map(|path| &**path), language).into_iter().map(str::to_owned));
        // A language file is megabytes, and is read once.
        let mut read = BTreeMap::new();
        for path in wanted {
            let own = self.project.overlay.file(&path).is_some();
            let bytes = if own {
                self.bytes(&path)
            } else {
                self.base.bytes(&path).or_else(|| self.assets.get(&path)).cloned()
            };
            let Some(bytes) = bytes else { continue };
            let words = match self.words.get(&path) {
                Some((had, words)) if Rc::ptr_eq(had, &bytes) || *had == bytes => Rc::clone(words),
                _ => Rc::new(Words::read(&bytes)),
            };
            read.insert(path, (bytes, words));
        }
        self.words = read;
        let find = |path: &str| self.words.get(path).map(|(_, words)| Rc::clone(words));
        let made = language::tokens(language, find, find, paths.iter().map(|path| &**path), Tokens::default());
        self.tokens = Rc::new(made);
        self.tokens_of = Some((self.project.overlay.clone(), self.base_turn, self.assets_turn, language.to_owned()));
        self.made = None;
    }

    /// The animations, and what in the match begins them.
    fn move_on(&mut self, names: &[&str], playing: bool, now: f64) {
        if !playing {
            if !self.controller.looks().is_empty() || self.controller.busy() {
                self.controller.reset();
                self.looks += 1;
            }
            self.before = None;
            return;
        }
        let same = self
            .script_of
            .as_ref()
            .is_some_and(|(overlay, base)| overlay.is(&self.project.overlay) && *base == self.base_turn);
        let page_changed = self.made.as_ref().is_none_or(|made| made.page != self.tour.page || made.view != self.view);
        if !same || page_changed {
            let read = |path: &str| self.text(path).map(|text| Cow::Owned(text.to_string()));
            let rest = panels(names, &read, self.reading());
            let script = Script::of(&read);
            self.rest = rest;
            if let Some(script) = script {
                self.controller.follow(Rc::new(script));
            }
            self.script_of = Some((self.project.overlay.clone(), self.base_turn));
        }
        if self.view.play && self.before.as_ref() != Some(&self.state) {
            let events = tf2_hud::play::animations(self.before.as_ref(), &self.state);
            for name in events {
                self.controller.start(name, now / 1000.0, Rest { panels: &self.rest, scheme: &self.scheme });
            }
            self.looks += 1;
            self.before = Some(self.state.clone());
        } else if !self.view.play {
            self.before = None;
        }
    }

    /// Other faces are there than when lines were measured.
    pub fn measure_again(&mut self) {
        self.made = None;
    }

    /// Whether something in the HUD moves.
    pub fn moving(&self) -> bool {
        self.controller.busy()
    }
    /// A frame: the animations go on, as often as the game's do.
    pub fn tick(&mut self, now: f64, last: &mut f64) {
        if now - *last >= TICK_MS {
            *last = now;
            if self.controller.advance(now / 1000.0, Rest { panels: &self.rest, scheme: &self.scheme }) {
                self.looks += 1;
            }
        }
    }
    /// Starts one of the HUD's animation events. False when it has none of that name.
    pub fn animate(&mut self, name: &str, now: f64) -> bool {
        let there = self.controller.start(name, now / 1000.0, Rest { panels: &self.rest, scheme: &self.scheme });
        self.looks += u32::from(there);
        there
    }
    pub fn stop_animation(&mut self, name: Option<&str>) {
        match name {
            Some(name) => self.controller.stop(name),
            None => self.controller.reset(),
        }
        self.looks += 1;
    }

    fn draw(&mut self, names: &[&str], language: String) {
        let now = Made {
            overlay: self.project.overlay.clone(),
            base: self.base_turn,
            assets: self.assets_turn,
            page: self.tour.page.clone(),
            view: self.view.clone(),
            state: self.state.clone(),
            shown: self.shown.clone(),
            hidden: self.hidden.clone(),
            looks: self.looks,
            language,
            armed: self.armed.clone(),
        };
        if self.scene.is_some() && self.made.as_ref().is_some_and(|made| made.is(&now)) {
            return;
        }
        let read = |path: &str| self.text(path).map(|text| Cow::Owned(text.to_string()));
        let (state, looks): (&State, &Looks) = (&self.state, self.controller.looks());
        let vars = gate::vars(state);
        let moved = style(looks);
        let gate = |file: &str, name: &str| gate::gate(state, file, name);
        let progress = |file: &str, name: &str| gate::progress(state, file, name);
        let scene = build(
            &Context {
                env: self.reading().env,
                minmode: self.view.minmode,
                show_hidden: self.view.show_hidden,
                force_shown: &self.shown,
                force_hidden: &self.hidden,
                vars: &vars,
                strings: Some(&self.tokens),
                progress: state.progress / 100.0,
                progress_for: Some(&progress),
                gate: Some(&gate),
                player: Some((state.player_class, state.team)),
                style: moved.as_ref().map(|moved| moved as _),
                armed: self.armed.as_deref(),
                measure: &|text, face| crate::preview::width(text, face, &self.fonts),
                ..Context::new(&read, &self.scheme, self.view.screen())
            },
            names,
        );
        self.scene = Some(Rc::new(scene));
        self.made = Some(now);
    }

    fn look_over(&mut self) {
        let env = self.view.env;
        if self.issues_of.as_ref().is_some_and(|(overlay, base, of, all)| {
            overlay.is(&self.project.overlay) && (*base, *of, *all) == (self.base_turn, env, self.all_files)
        }) {
            return;
        }
        let mut paths: BTreeSet<Rc<str>> = BTreeSet::new();
        if self.all_files {
            paths.extend(self.paths().into_iter().filter(|path| tf2_hud::project::paths::is_text(path)));
        } else {
            paths.extend(
                self.project.overlay.iter().filter(|(_, file)| file.is_some()).map(|(path, _)| Rc::clone(path)),
            );
        }
        let paths: Vec<Rc<str>> = paths.into_iter().collect();
        let found = validate::validate(
            &paths,
            validate::Project {
                read: &|path| self.text(path).map(|text| Cow::Owned(text.to_string())),
                size: &|path| self.project.overlay.file(path).map(|file| file.bytes().len() as f64),
                exists: &|path| self.has(path),
                scheme: &self.scheme,
                env: self.reading().env,
            },
        );
        self.issues = Rc::new(found);
        self.issues_of = Some((self.project.overlay.clone(), self.base_turn, env, self.all_files));
    }
}
