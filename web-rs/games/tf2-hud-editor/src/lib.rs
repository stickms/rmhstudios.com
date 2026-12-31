//! The TF2 HUD editor (`/tf2/hud-editor/editor`) and a HUD's own page. The React version is `components/tf2-hud/`, on
//! `lib/tf2-hud/`; both keep their drafts in one place, and either opens what the other wrote.
//!
//! [`core::Core`] is the editor's state, which every panel reads and changes. A panel is a module with a struct of what
//! only it knows (what is typed in its search, what is folded), its messages, `update` and `view`:
//!
//! ```ignore
//! impl Panel {
//!     pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<crate::Msg>);
//!     pub fn view(&self, core: &Core) -> Html;
//! }
//! ```
//!
//! What a view writes into `data-do` is the whole message, `act(&crate::Msg::Files(Msg::Open(path)))`; a small function
//! `on(msg)` in each panel does it.

pub mod core;
mod frame;
pub mod io;

pub mod assets;
pub mod assistant;
pub mod blocks;
pub mod chips;
pub mod code;
pub mod diff;
pub mod export;
pub mod files;
pub mod history;
pub mod inspector;
pub mod outline;
pub mod palette;
pub mod picker;
pub mod preview;
pub mod problems;
pub mod save;
pub mod scheme;
pub mod seen;
pub mod test;
pub mod toolbar;

use kit::{Cx, Game, Html, Key, Live, Start, html};
use serde::{Deserialize, Serialize};
use tf2_hud::drafts::Hud;
use tf2_hud::project::Meta;
use tf2_hud::view::{PREFS_KEY, Prefs};
use tf2_ui::page::said;
use tf2_ui::{Tone, t};

use crate::core::{Core, Ready, Saving};

/// What is over the page.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Over {
    Export,
    Save,
    Palette,
    Shortcuts,
    /// The assistant as a sheet, where there is no room beside the preview.
    Assistant,
    /// A zip was picked, and there is work that it would take the place of.
    Import,
    Revert,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Hand {
    Files,
    Preview,
    Edit,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    // The panels'.
    Files(files::Msg),
    Outline(outline::Msg),
    Toolbar(toolbar::Msg),
    Preview(preview::Msg),
    Chips(chips::Msg),
    Inspector(inspector::Msg),
    Blocks(blocks::Msg),
    Code(code::Msg),
    Assistant(assistant::Msg),
    Scheme(scheme::Msg),
    Picker(picker::Msg),
    Test(test::Msg),
    Diff(diff::Msg),
    Problems(problems::Msg),
    Assets(assets::Msg),
    Save(save::Msg),
    Export(export::Msg),
    Palette(palette::Msg),
    Seen(seen::Msg),

    // The frame's.
    /// A menu of this id opens, or closes.
    Menu(String),
    Close,
    Tab(tf2_hud::view::Tab),
    Outlined(bool),
    Hand(Hand),
    Over(Over),
    Away,
    Name(String),
    Undo,
    Redo,
    Travel(isize),
    RevertAll,
    /// Ctrl+S: saves at once what is in the account already.
    QuickSave,
    TryOut,
    /// A zip was picked, and then what was asked about it.
    Zip,
    ZipYes,
    ToastGone(u32),
    #[serde(skip)]
    Keep(u32),
    /// The keys rest since the edit of this number.
    #[serde(skip)]
    Rested(u32),
    #[serde(skip)]
    SaveBy(u32),
    #[serde(skip)]
    Hud(Option<Box<Hud>>, u16),
    #[serde(skip)]
    Heard(Live),
}

impl Msg {
    /// Comes while a file is typed in, and needs nothing that follows from its text.
    fn is_typing(&self) -> bool {
        match self {
            Self::Code(_) | Self::Keep(_) | Self::Rested(_) | Self::ToastGone(_) => true,
            Self::Heard(Live::Event(name, _)) => name.starts_with("code:") || name == "kept",
            _ => false,
        }
    }
}

pub(crate) enum Place {
    Editor,
    /// A HUD to look at: by its name, or by a link that was shared.
    Seen {
        link: bool,
    },
}

pub struct Editor {
    pub core: Core,
    place: Place,
    /// None until the browser has said.
    wide: Option<bool>,
    outlined: bool,
    hand: Hand,
    over: Option<Over>,
    /// The whole page is this error.
    broken: Option<&'static str>,
    /// Files of a HUD on their way, of how many.
    progress: Option<(u32, u32)>,
    /// The HUD that was asked for is to be edited, or copied.
    copy: bool,
    asked: Option<Box<Hud>>,
    waiting: Option<String>,
    ticked: f64,

    files: files::Files,
    outline: outline::Outline,
    toolbar: toolbar::Toolbar,
    pub preview: preview::Preview,
    chips: chips::Chips,
    inspector: inspector::Inspector,
    blocks: blocks::Blocks,
    code: code::Code,
    assistant: assistant::Assistant,
    scheme: scheme::SchemePanel,
    picker: picker::Picker,
    test: test::Test,
    diff: diff::Diff,
    problems: problems::Problems,
    assets: assets::Assets,
    save: save::Save,
    export: export::Export,
    palette: palette::Palette,
    seen: seen::Seen,
}

kit::page!(Editor);

/// The part of the address after `before`.
fn rest_of(path: &str, before: &str) -> Option<String> {
    let name = path.strip_prefix(before)?.trim_end_matches('/');
    tf2_ui::decode(name).filter(|name| !name.is_empty())
}

impl Editor {
    /// Asks for a HUD of the account, or of a link.
    fn ask_hud(&mut self, cx: &mut Cx<Msg>, path: &str) {
        self.progress = Some((0, 0));
        cx.get(path, |answer| {
            let status = answer.status;
            Msg::Hud(answer.found().map(Box::new), status)
        });
    }

    fn hud_came(&mut self, hud: Option<Box<Hud>>, status: u16, cx: &mut Cx<Msg>) {
        let t = t();
        let Some(hud) = hud else {
            self.broken = Some(if status == 404 {
                t.s("hud-not-found", "That HUD could not be found, or you do not have access to it.")
            } else {
                t.s("load-failed", "Could not load the HUD. Check your connection and try again.")
            });
            self.progress = None;
            return;
        };
        let link = match &self.place {
            Place::Seen { link: true } => self.waiting.clone(),
            _ => None,
        };
        cx.command(
            "hud",
            &io::Wanted { id: hud.id.clone(), link, version: hud.latest_version, files: hud.manifest.clone() },
        );
        self.seen.hud = Some(hud.clone());
        self.asked = Some(hud);
    }

    /// Its files are here (`io::take`).
    fn files_came(&mut self, cx: &mut Cx<Msg>) {
        self.progress = None;
        let (Some(hud), Some(overlay)) = (self.asked.take(), io::OVERLAY.take()) else { return };
        let t = t();
        let own = hud.is_owner && !self.copy;
        let mut meta = hud.meta();
        if matches!(self.place, Place::Seen { .. }) {
            self.core.load(String::new(), meta, overlay);
            self.seen.ready = true;
            return;
        }
        if !own {
            meta.name = [&meta.name, " ", t.s("copy-suffix", "(copy)")].concat().chars().take(80).collect();
        }
        self.core.load(io::new_id(cx), meta, overlay);
        if own {
            self.core.saved_as(&hud.id, Some(&hud.slug));
        } else {
            self.core.fork_of = Some(hud.id.clone());
            if !self.copy {
                self.core.say(
                    cx,
                    Tone::Info,
                    t.s("opened-as-copy", "Opened as your own copy — the original is untouched."),
                );
            }
        }
    }

    fn import(&mut self, cx: &mut Cx<Msg>) {
        self.over = None;
        cx.command("zip", &());
    }

    fn heard(&mut self, what: Live, cx: &mut Cx<Msg>) {
        if let Some(msg) = said::<Msg>(&what) {
            return self.act(msg, cx);
        }
        let Live::Event(name, data) = what else { return };
        let read = |data: &str| kit::json::read::<String>(data).unwrap_or_default();
        match name.as_str() {
            "media" => self.wide = Some(data == "true"),
            // The list of the game's own files.
            "index" => match io::INDEX.take() {
                Some(index) => {
                    self.core.base.index = Some(index.into());
                    self.core.ready = Ready::Yes;
                    if self.core.draft.is_empty() {
                        self.core.draft = io::new_id(cx);
                    }
                }
                None => self.core.ready = Ready::Failed,
            },
            "base" => {
                let path = read(&data);
                let bytes = io::take(&path);
                self.core.came(&path, bytes, cx.now);
            }
            "many" => self.core.came_many(kit::json::read(&data).unwrap_or_default()),
            "assets" => {
                if let Some(files) = io::ASSETS.take() {
                    self.core.give_assets(files);
                }
            }
            "progress" => self.progress = kit::json::read(&data),
            "hud" if data == "true" => self.files_came(cx),
            "hud" => self.hud_came(None, 0, cx),
            "draft" => match io::DRAFT.take() {
                Some(draft) => {
                    self.core.load(draft.id, draft.meta, draft.overlay);
                    if let Some(remote) = draft.remote_id {
                        self.core.saved_as(&remote, None);
                    }
                }
                None => {
                    self.core.say(cx, Tone::Error, t().s("draft-missing", "That draft is no longer on this device."))
                }
            },
            "kept" => self.core.kept_at = kit::json::read(&data),
            "zip" => self.zip_came(cx),
            "copied" | "clipboard" => {
                self.save.copied(data == "true", &mut self.core, cx);
            }
            _ => {
                // Those of one panel.
                if let Some(rest) = name.strip_prefix("preview:") {
                    self.preview.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("code:") {
                    self.code.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("save:") {
                    self.save.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("assistant:") {
                    self.assistant.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("assets:") {
                    self.assets.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("files:") {
                    self.files.heard(rest, &data);
                } else if let Some(rest) = name.strip_prefix("test:") {
                    self.test.heard(rest, &data, &mut self.core, cx);
                } else if let Some(rest) = name.strip_prefix("export:") {
                    self.export.heard(rest, &data);
                } else if let Some(rest) = name.strip_prefix("picker:") {
                    self.picker.heard(rest, &data, &mut self.core, cx);
                }
            }
        }
    }

    fn zip_came(&mut self, cx: &mut Cx<Msg>) {
        let Some((name, found)) = io::ZIP.take() else { return };
        let t = t();
        match found {
            Ok(found) => {
                let meta = Meta { name: if name.is_empty() { Meta::default().name } else { name }, ..Meta::default() };
                let (changed, same) = (found.overlay.len(), found.unchanged);
                self.core.load(io::new_id(cx), meta, found.overlay);
                self.core.changed(cx);
                self.core.say(
                    cx,
                    Tone::Success,
                    t.with(
                        "imported",
                        "Imported {{changed}} changed files ({{same}} matched the default)",
                        &[("changed", &changed), ("same", &same)],
                    ),
                );
                for warning in &found.warnings {
                    self.core.say(cx, Tone::Warning, warning.clone());
                }
                self.core.warnings = found.warnings;
            }
            Err(why) => {
                let why = why.unwrap_or_else(|| t.s("import-failed", "Could not read that zip.").into());
                self.core.say(cx, Tone::Error, why);
            }
        }
    }

    /// The draft is written now, and the game opened with it in a new tab: this one keeps the editor.
    fn try_out(&mut self, cx: &mut Cx<Msg>) {
        let draft = self.core.as_draft(cx.clock);
        let which = draft.as_ref().map_or("default".to_owned(), |draft| ["draft:", &draft.id].concat());
        io::DRAFT.set(draft);
        cx.command("try", &["/tf2/play?hud=", &tf2_ui::encode(&which)].concat());
    }

    fn act(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let core = &mut self.core;
        match msg {
            Msg::Files(msg) => self.files.update(msg, core, cx),
            Msg::Outline(msg) => self.outline.update(msg, core, cx),
            Msg::Toolbar(msg) => self.toolbar.update(msg, core, cx),
            Msg::Preview(msg) => self.preview.update(msg, core, cx),
            Msg::Chips(msg) => self.chips.update(msg, core, cx),
            Msg::Inspector(msg) => self.inspector.update(msg, core, cx),
            Msg::Blocks(msg) => self.blocks.update(msg, core, cx),
            Msg::Code(msg) => self.code.update(msg, core, cx),
            Msg::Assistant(msg) => self.assistant.update(msg, core, cx),
            Msg::Scheme(msg) => self.scheme.update(msg, core, cx),
            Msg::Picker(msg) => self.picker.update(msg, core, cx),
            Msg::Test(msg) => self.test.update(msg, core, cx),
            Msg::Diff(msg) => self.diff.update(msg, core, cx),
            Msg::Problems(msg) => self.problems.update(msg, core, cx),
            Msg::Assets(msg) => self.assets.update(msg, core, cx),
            Msg::Save(msg) => self.save.update(msg, core, cx),
            Msg::Export(msg) => self.export.update(msg, core, cx),
            Msg::Palette(msg) => {
                if !matches!(msg, palette::Msg::Typed(_)) {
                    self.over = None;
                }
                self.palette.update(msg, core, cx);
            }
            Msg::Seen(msg) => self.seen.update(msg, core, cx),

            Msg::Menu(id) => core.menu = if core.menu.as_ref() == Some(&id) { None } else { Some(id) },
            Msg::Close => core.menu = None,
            Msg::Tab(tab) => {
                core.menu = None;
                core.prefer(cx, |prefs| (prefs.right_tab, prefs.right_open) = (tab, true));
                if self.wide == Some(false) {
                    self.hand = Hand::Edit;
                }
                self.over = None;
            }
            Msg::Outlined(on) => (self.outlined, core.menu) = (on, None),
            Msg::Hand(hand) => (self.hand, core.menu) = (hand, None),
            Msg::Over(over) => {
                core.menu = None;
                match over {
                    // Beside the preview an applied change is seen as it lands.
                    Over::Assistant if self.wide == Some(true) => {
                        core.prefer(cx, |prefs| {
                            (prefs.right_tab, prefs.right_open) = (tf2_hud::view::Tab::Assistant, true)
                        });
                        self.over = None;
                    }
                    _ => {
                        match over {
                            Over::Save => self.save.opened(core, cx),
                            Over::Export => self.export.opened(core, cx),
                            Over::Palette => self.palette = palette::Palette::default(),
                            _ => {}
                        }
                        self.over = Some(over);
                    }
                }
            }
            Msg::Away => self.over = None,
            Msg::Name(name) => core.describe(cx, |meta| meta.name = name),
            Msg::Undo => core.travel(cx, -1),
            Msg::Redo => core.travel(cx, 1),
            Msg::Travel(steps) => core.travel(cx, steps),
            Msg::RevertAll => {
                self.over = None;
                core.revert_all(cx);
            }
            Msg::QuickSave => {
                if core.member && core.remote.is_some() {
                    self.save.quick(false, core, cx);
                } else {
                    self.act(Msg::Over(Over::Save), cx);
                }
            }
            Msg::TryOut => self.try_out(cx),
            Msg::Zip => {
                if core.project.overlay.is_empty() {
                    self.import(cx);
                } else {
                    self.over = Some(Over::Import);
                }
            }
            Msg::ZipYes => self.import(cx),
            Msg::ToastGone(id) => core.toasts.end(id),
            Msg::Rested(edits) => _ = core.rested(edits),
            Msg::Keep(edits) => {
                if edits == core.edits && matches!(self.place, Place::Editor) {
                    self.keep(cx);
                }
            }
            Msg::SaveBy(edits) => {
                if edits == core.edits && matches!(core.saving, Saving::Changed | Saving::Failed) {
                    self.save.quick(true, core, cx);
                }
            }
            Msg::Hud(hud, status) => self.hud_came(hud, status, cx),
            Msg::Heard(what) => self.heard(what, cx),
        }
    }

    /// What is made from the files is made anew where they are others now.
    fn follow(&mut self, cx: &mut Cx<Msg>) {
        self.core.follow(cx);
        self.inspector.follow(&mut self.core, cx);
        self.preview.follow(&mut self.core, cx);
    }

    /// Writes the draft to this device, and the address says which it is.
    fn keep(&mut self, cx: &mut Cx<Msg>) {
        let Some(draft) = self.core.as_draft(cx.clock) else { return };
        if self.core.remote.is_none() {
            cx.command("address", &["/tf2/hud-editor/editor?draft=", &tf2_ui::encode(&draft.id)].concat());
        }
        io::DRAFT.set(Some(draft));
        cx.command("keep", &());
    }
}

impl Game for Editor {
    const ID: &'static str = "tf2-hud-editor";
    const NAME: &'static str = "TF2 HUD Editor";
    type Msg = Msg;
    const CANVAS: bool = true;

    fn cover() -> Html {
        tf2_ui::shell(html! { div class="app-viewport flex h-dvh min-h-0 flex-col bg-app-bg text-app-text" {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let path = start.path();
        let slug = rest_of(path, "/tf2/hud-editor/h/");
        let link = rest_of(path, "/tf2/hud-editor/s/");
        let place = match (&slug, &link) {
            (None, None) => Place::Editor,
            _ => Place::Seen { link: link.is_some() },
        };
        let prefs = start.read(PREFS_KEY).map(|text| Prefs::read(&text)).unwrap_or_default();
        let mut editor = Self {
            core: Core::new(start.user.is_some(), prefs),
            place,
            wide: None,
            outlined: false,
            hand: Hand::Preview,
            over: None,
            broken: None,
            progress: None,
            copy: false,
            asked: None,
            waiting: link.clone(),
            ticked: 0.0,
            files: files::Files::default(),
            outline: outline::Outline::default(),
            toolbar: toolbar::Toolbar::default(),
            preview: preview::Preview::new(slug.is_some() || link.is_some()),
            chips: chips::Chips::default(),
            inspector: inspector::Inspector::default(),
            blocks: blocks::Blocks::default(),
            code: code::Code::default(),
            assistant: assistant::Assistant::default(),
            scheme: scheme::SchemePanel::default(),
            picker: picker::Picker::default(),
            test: test::Test::default(),
            diff: diff::Diff::default(),
            problems: problems::Problems::default(),
            assets: assets::Assets::default(),
            save: save::Save::default(),
            export: export::Export::default(),
            palette: palette::Palette::default(),
            seen: seen::Seen::default(),
        };
        cx.attach(io::open, Msg::Heard);
        cx.command("media", &"(min-width: 1024px)");
        cx.command("picker", &());
        cx.command("index", &());
        let asks =
            |name: &str| start.query(name).and_then(tf2_ui::decode).filter(|id| !id.is_empty() && id.len() <= 128);
        if let Some(link) = &link {
            editor.ask_hud(cx, &["/api/tf2-hud/share/", &tf2_ui::encode(link)].concat());
        } else if let Some(slug) = &slug {
            editor.ask_hud(cx, &["/api/tf2-hud/huds/", &tf2_ui::encode(slug)].concat());
        } else if let Some(draft) = asks("draft") {
            cx.command("draft", &draft);
        } else if let Some(id) = asks("hud").or_else(|| asks("fork")) {
            editor.copy = asks("hud").is_none();
            editor.ask_hud(cx, &["/api/tf2-hud/huds/", &tf2_ui::encode(&id)].concat());
        }
        editor
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        // Anything but typing finds all as it is now.
        if self.core.is_held() && !msg.is_typing() {
            self.core.rested(self.core.edits);
            self.follow(cx);
        }
        self.act(msg, cx);
        // Something asked the assistant.
        if self.core.question.is_some() {
            if self.wide == Some(true) || self.over != Some(Over::Assistant) {
                self.act(Msg::Over(Over::Assistant), cx);
            }
            self.assistant.asked(&mut self.core, cx);
        }
        if !self.core.is_held() {
            self.follow(cx);
        }
        self.code.follow(&self.core, cx);
    }

    fn view(&self) -> Html {
        tf2_ui::shell(html! {
            (self.core.toasts.view(Msg::ToastGone))
            @match self.place {
                Place::Editor => { (self.page()) }
                Place::Seen { link } => { (self.seen.view(&self.core, &self.preview, &self.toolbar, &self.export, self.broken, self.progress, link)) }
            }
        })
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if let Some(msg) = self.preview.key(key, &self.core) {
            return Some(Msg::Preview(msg));
        }
        (key.key == "?" && !key.dialog && matches!(self.place, Place::Editor)).then_some(Msg::Over(Over::Shortcuts))
    }

    fn sharpness(&self) -> f64 {
        self.preview.sharpness(&self.core)
    }

    fn moving(&self) -> bool {
        self.core.moving() || self.preview.moving(&self.core)
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.core.tick(cx.now, &mut self.ticked);
        if !self.core.is_held() {
            self.core.follow(cx);
        }
        self.preview.frame(&mut self.core, cx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.preview.draw(&self.core, on);
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Keep(self.core.edits))
    }
}
