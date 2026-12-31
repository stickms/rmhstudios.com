//! The state of both pages, and what each message and each word from the host does to it.

use kit::cx::Device;
use kit::json;
use kit::{Cx, Game, Key, Live, Start, use_t};
use maud::{Html, html};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const POLL_MS: f64 = 1500.0;
const POLL_MAX_FAILURES: u32 = 12;
const SLOW_AFTER_MS: f64 = 60_000.0;
const HARD_CAP_MS: f64 = 18.0 * 60_000.0;

/// Key, name, hint and provider, as `VIBE_MODEL_META` (`lib/rmhvibe/vibe-types.ts`) has them.
pub const MODELS: [(&str, &str, &str, &str); 4] = [
    ("kimi-k2", "Kimi K2 Code", "Higher quality", "Kimi"),
    ("kimi-k2-turbo", "Kimi K2 Code Turbo", "Faster", "Kimi"),
    ("deepseek-flash", "DeepSeek Flash", "Faster", "DeepSeek"),
    ("deepseek-pro", "DeepSeek Pro", "Higher quality", "DeepSeek"),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Msg {
    Heard(String, String),
    Poll,
    Panel,
    History,
    Models,
    Model(String),
    Prompt(String),
    Submit,
    Fix,
    Pick,
    Unselect,
    Tweaks,
    Tweak(String, String),
    Save,
    Version(String),
    Latest,
    Share,
    Copied(bool),
    Uncopied,
    Post,
    PostText(String),
    Publish,
    Unpost,
    Tab(bool),
    File(String),
    Sheet,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Page {
    pub id: String,
    pub title: String,
    pub status: String,
    pub widget: bool,
    pub can_edit: bool,
    pub is_admin: bool,
    pub owner: String,
    pub parent_slug: String,
    pub parent_title: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Knob {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub value: String,
    pub shown: String,
    pub min: String,
    pub max: String,
    pub step: String,
    pub options: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct File {
    pub name: String,
    pub size: String,
    pub done: bool,
}

/// What the model is doing.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Build {
    pub thinking: String,
    pub started: bool,
    pub title: String,
    pub deps: Vec<String>,
    pub writing: String,
    pub files: Vec<File>,
    pub selected: String,
    pub source: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Version {
    pub id: String,
    pub number: u32,
    pub line: String,
    pub at: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Preview {
    pub done: u32,
    pub total: u32,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Picked {
    pub tag: String,
    pub text: String,
}

#[derive(Deserialize, Default)]
struct Customized {
    #[serde(default)]
    fix: bool,
}

#[derive(Serialize)]
struct Of<'a> {
    slug: &'a str,
}

/// Not found, or not yet answered.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Missing {
    No,
    Yes,
}

pub struct App {
    pub(crate) signed_in: bool,
    pub(crate) locale: String,
    /// None on `/v/new`.
    pub(crate) slug: Option<String>,
    pub(crate) page: Option<Page>,
    pub(crate) missing: Missing,
    /// When the build was first seen to be running, and how often in a row it could not be asked about.
    since: f64,
    failures: u32,
    pub(crate) slow: bool,
    /// `/v/new`: why it could not be built.
    pub(crate) failed: Option<String>,
    pub(crate) preview: Option<Preview>,
    pub(crate) build: Build,
    pub(crate) code_tab: bool,
    pub(crate) sheet: bool,
    pub(crate) panel: bool,
    pub(crate) models: bool,
    pub(crate) model: String,
    pub(crate) prompt: String,
    pub(crate) busy: bool,
    fixing: bool,
    pub(crate) error: String,
    pub(crate) picking: bool,
    pub(crate) picked: Option<Picked>,
    pub(crate) errors: bool,
    pub(crate) knobs: Vec<Knob>,
    pub(crate) tweaks: bool,
    pub(crate) saving: bool,
    pub(crate) note: String,
    pub(crate) history: bool,
    pub(crate) versions: Option<Vec<Version>>,
    pub(crate) loading_versions: bool,
    /// The version on screen; none is the latest.
    pub(crate) active: Option<String>,
    pub(crate) copied: bool,
    pub(crate) post: Option<String>,
    pub(crate) posting: bool,
}

fn command(cx: &mut Cx<Msg>, name: &str, data: &impl Serialize) {
    cx.command(name, data);
}

fn read<T: DeserializeOwned>(data: &str) -> Option<T> {
    json::read(data)
}

impl App {
    pub(crate) fn viewing_older(&self) -> bool {
        let latest = self.versions.as_ref().and_then(|list| list.last()).map(|v| v.id.as_str());
        self.active.as_deref().is_some_and(|id| Some(id) != latest)
    }

    pub(crate) fn can_edit(&self) -> bool {
        self.page.as_ref().is_some_and(|page| page.can_edit)
    }

    fn load(&self, cx: &mut Cx<Msg>) {
        if let Some(slug) = &self.slug {
            command(cx, "load", &Of { slug });
        }
    }

    fn versions(&mut self, cx: &mut Cx<Msg>) {
        self.loading_versions = true;
        command(cx, "versions", &Locale { locale: &self.locale });
    }

    fn customize(&mut self, fix: bool, cx: &mut Cx<Msg>) {
        if self.busy || (!fix && self.prompt.trim().is_empty()) {
            return;
        }
        (self.busy, self.fixing, self.panel) = (true, fix, true);
        self.error.clear();
        self.build = Build::default();
        let from = if self.viewing_older() { self.active.clone().unwrap_or_default() } else { String::new() };
        let how =
            How { prompt: &self.prompt, fix, model: &self.model, remix: !self.can_edit(), from_version_id: &from };
        command(cx, "customize", &how);
    }

    fn heard(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        let t = use_t("pages");
        match name {
            "view" => {
                let Some(page) = read::<Page>(data) else { return };
                self.failures = 0;
                if page.status == "generating" {
                    if cx.clock - self.since > HARD_CAP_MS {
                        self.page = Some(Page { status: "error".into(), ..page });
                        return;
                    }
                    self.slow = cx.clock - self.since > SLOW_AFTER_MS;
                    cx.later(POLL_MS, Msg::Poll);
                }
                self.page = Some(page);
            }
            "view-failed" => {
                let gone = read::<bool>(data).unwrap_or(false);
                match &mut self.page {
                    // A transient blip is fine, a sustained failure ends the wait.
                    Some(page) if page.status == "generating" => {
                        self.failures += 1;
                        if self.failures >= POLL_MAX_FAILURES {
                            page.status = "error".into();
                        } else {
                            cx.later(POLL_MS, Msg::Poll);
                        }
                    }
                    Some(_) => {}
                    None if gone => self.missing = Missing::Yes,
                    None => {
                        self.failures += 1;
                        if self.failures < POLL_MAX_FAILURES {
                            cx.later(POLL_MS, Msg::Poll);
                        } else {
                            self.missing = Missing::Yes;
                        }
                    }
                }
            }
            "knobs" => self.knobs = read(data).unwrap_or_default(),
            "picked" => {
                self.picked = read(data);
                (self.picking, self.panel) = (false, true);
                cx.focus("#vibe-prompt");
            }
            "pickoff" => self.picking = false,
            "errors" => self.errors = read(data).unwrap_or(false),
            "build" => self.build = read(data).unwrap_or_default(),
            "preview" => self.preview = read(data),
            "failed" => {
                let said: String = read(data).unwrap_or_default();
                self.failed = Some(if said.is_empty() {
                    t.s("generate-failed", "Something went wrong while generating. Give it another go.").into()
                } else {
                    said
                });
            }
            "customize-failed" => {
                self.busy = false;
                let said: String = read(data).unwrap_or_default();
                self.error = match said.as_str() {
                    "" => String::new(),
                    "lost" => t
                        .s("connection-lost", "Lost the connection before the update finished. Please try again.")
                        .into(),
                    "generic" => t.s("customize-error", "Something went wrong. Try again.").into(),
                    _ => said,
                };
            }
            "customized" => {
                // A Fix it run ignored the prompt and the chip, so they stay.
                if !read::<Customized>(data).unwrap_or_default().fix {
                    self.prompt.clear();
                    self.picked = None;
                }
                (self.busy, self.panel, self.active) = (false, false, None);
                self.build = Build::default();
                if self.history || self.versions.is_some() {
                    self.versions(cx);
                }
            }
            "versions" => {
                self.versions = read(data);
                self.loading_versions = false;
            }
            "version" => self.active = read(data),
            "version-failed" => {
                self.error = if read::<bool>(data).unwrap_or(false) {
                    t.s("version-unavailable", "That version is no longer available.").into()
                } else {
                    t.s("version-load-error", "Could not load that version.").into()
                };
                self.panel = true;
            }
            "saved" => {
                self.saving = false;
                self.note = match read::<u16>(data).unwrap_or(0) {
                    200 => t.s("tweak-saved", "Tweaks saved"),
                    403 => t.s("tweak-save-forbidden", "Only the page owner can save tweaks"),
                    404 => t.s("tweak-save-missing", "This page no longer exists"),
                    429 => t.s("tweak-save-rate", "Saving too fast. Wait a moment and try again"),
                    _ => t.s("tweak-save-error", "Could not save the tweaks"),
                }
                .into();
            }
            "posted" => {
                self.posting = false;
                let said: String = read(data).unwrap_or_default();
                if said.is_empty() {
                    self.post = None;
                    self.note = t.s("vibe-posted", "Posted to the feed").into();
                } else {
                    self.note = said;
                }
            }
            _ => {}
        }
    }
}

#[derive(Serialize)]
struct Locale<'a> {
    locale: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct How<'a> {
    prompt: &'a str,
    fix: bool,
    model: &'a str,
    remix: bool,
    from_version_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Post<'a> {
    content: &'a str,
    version_id: &'a str,
}

#[derive(Serialize)]
struct Set<'a> {
    key: &'a str,
    value: &'a str,
}

#[derive(Serialize)]
struct Id<'a> {
    id: &'a str,
}

#[cfg(target_arch = "wasm32")]
const HOST: Device = crate::device::open;
#[cfg(not(target_arch = "wasm32"))]
const HOST: Device = |_| Box::new(Deaf);
#[cfg(not(target_arch = "wasm32"))]
struct Deaf;
#[cfg(not(target_arch = "wasm32"))]
impl kit::cx::Line for Deaf {
    fn emit(&self, _: &str, _: &str) {}
    fn leave(&self) {}
}

impl Game for App {
    const ID: &'static str = "vibe";
    const NAME: &'static str = "Vibe";
    type Msg = Msg;

    fn cover() -> Html {
        html! { div.vibe-screen."fixed inset-0 z-50 flex flex-col items-center justify-center" { div.vibe-spinner aria-hidden="true" {} } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let path = start.path();
        let slug = path.strip_prefix("/v/").filter(|rest| *rest != "new" && !rest.is_empty()).map(str::to_owned);
        let app = Self {
            signed_in: start.user.is_some(),
            locale: kit::words::language().into(),
            slug,
            page: None,
            missing: Missing::No,
            since: cx.clock,
            failures: 0,
            slow: false,
            failed: None,
            preview: None,
            build: Build::default(),
            code_tab: false,
            sheet: false,
            panel: false,
            models: false,
            model: "kimi-k2-turbo".into(),
            prompt: String::new(),
            busy: false,
            fixing: false,
            error: String::new(),
            picking: false,
            picked: None,
            errors: false,
            knobs: Vec::new(),
            tweaks: false,
            saving: false,
            note: String::new(),
            history: false,
            versions: None,
            loading_versions: false,
            active: None,
            copied: false,
            post: None,
            posting: false,
        };
        cx.attach(HOST, |what| match what {
            Live::Event(name, data) => Msg::Heard(name, data),
            _ => Msg::Heard(String::new(), String::new()),
        });
        // React redirects a `/v/new` with no prompt to /create; the host does too (no hand-off).
        if app.slug.is_some() {
            app.load(cx);
        } else {
            command(cx, "generate", &());
        }
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Heard(name, data) => self.heard(&name, &data, cx),
            Msg::Poll => self.load(cx),
            Msg::Panel => {
                self.panel = !self.panel;
                if self.panel {
                    cx.focus("#vibe-prompt");
                } else {
                    (self.models, self.fixing) = (false, false);
                    command(cx, "focus", &());
                }
            }
            Msg::History => {
                self.history = !self.history;
                if self.history {
                    self.panel = false;
                    if self.versions.is_none() && !self.loading_versions {
                        self.versions(cx);
                    }
                }
            }
            Msg::Models => self.models = !self.models && !self.busy,
            Msg::Model(model) => (self.model, self.models) = (model, false),
            Msg::Prompt(text) => self.prompt = text,
            Msg::Submit => self.customize(false, cx),
            Msg::Fix => self.customize(true, cx),
            Msg::Pick => {
                self.picking = !self.picking;
                command(cx, "pick", &self.picking);
            }
            Msg::Unselect => {
                self.picked = None;
                command(cx, "unselect", &());
            }
            Msg::Tweaks => {
                self.tweaks = !self.tweaks;
                self.note.clear();
            }
            Msg::Tweak(key, value) => command(cx, "tweak", &Set { key: &key, value: &value }),
            Msg::Save => {
                if !self.saving {
                    self.saving = true;
                    self.note.clear();
                    command(cx, "save", &());
                }
            }
            Msg::Version(id) => {
                if !self.busy {
                    self.error.clear();
                    command(cx, "version", &Id { id: &id });
                }
            }
            Msg::Latest => {
                if !self.busy {
                    self.active = None;
                    command(cx, "latest", &());
                }
            }
            Msg::Share => {
                if let Some(slug) = &self.slug {
                    cx.copy(&Start::address_of(&["/v/", slug].concat()), Msg::Copied);
                }
            }
            Msg::Copied(done) => {
                self.copied = done;
                if done {
                    cx.later(1800.0, Msg::Uncopied);
                }
            }
            Msg::Uncopied => self.copied = false,
            Msg::Post => {
                self.post = Some(String::new());
                self.note.clear();
            }
            Msg::PostText(text) => {
                if self.post.is_some() {
                    self.post = Some(text);
                }
            }
            Msg::Publish => {
                if let (Some(content), false) = (&self.post, self.posting) {
                    command(cx, "post", &Post { content, version_id: self.active.as_deref().unwrap_or_default() });
                    self.posting = true;
                }
            }
            Msg::Unpost => self.post = None,
            Msg::Tab(code) => self.code_tab = code,
            Msg::File(name) => {
                // Returning to the newest file hands the view back to the writer.
                let newest = self.build.files.last().is_some_and(|file| file.name == name);
                command(cx, "pickFile", &if newest { String::new() } else { name });
            }
            Msg::Sheet => self.sheet = !self.sheet,
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.key != "Escape" {
            return None;
        }
        if self.picking {
            Some(Msg::Pick)
        } else if self.post.is_some() {
            Some(Msg::Unpost)
        } else if self.models {
            Some(Msg::Models)
        } else {
            None
        }
    }

    fn view(&self) -> Html {
        crate::view::screen(self)
    }
}
