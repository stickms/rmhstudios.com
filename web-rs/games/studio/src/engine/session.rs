//! `components/studio/useProjectSession.ts` and the dialogs' queries: which project is open, whether it has unsaved
//! changes, and every way to keep it, open another, or sync it with the member's account. Confirmations and name
//! prompts are state (`Session::ask`): the screen shows the dialog and answers with [`App::answer`] or
//! [`App::answer_name`].

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::app::{App, Cmd, Event};
use super::history::Doc;
use super::project::*;
use super::time;
use super::types::*;
use super::words::Notice;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenTab {
    Device,
    Account,
}

/// A cloud save the account refused because its copy moved on.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub id: String,
    pub name: String,
    pub revision: u32,
    /// The refused save was a restore of this version: Overwrite repeats it.
    pub version_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictChoice {
    Overwrite,
    OpenNewer,
    Cancel,
}

/// What waits for a yes.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    New,
    OpenLocal(String),
    OpenCloud(String),
    Restore(String),
    VersionCopy(String, String),
    SharedCopy,
    DeleteLocal(String, String),
    DeleteCloud(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// "Discard unsaved changes?" (`discard-*` words), then `Act`; or a deletion (`delete-*` words).
    Confirm(Act),
    /// "Save a copy as" (`save-as-*`).
    SaveAs { initial: String },
    /// "Rename project" (`rename-*`).
    Rename { initial: String },
}

/// What follows a local save.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    Nothing,
    /// Save: the account copy too, if there is one.
    PushLinked,
    /// Save to account.
    Push,
    SavedAs(String),
    Shared,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CloudProjectSummary {
    pub id: String,
    pub name: String,
    pub size_bytes: f64,
    pub revision: u32,
    /// ISO time.
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VersionSummary {
    pub id: String,
    pub revision: u32,
    pub name: String,
    pub saved_at: String,
    pub size_bytes: f64,
    pub track_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShareSummary {
    pub token: String,
    pub name: String,
    pub track_count: u32,
    pub missing_samples: u32,
    pub open_count: u32,
    pub created_at: String,
    pub revoked: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SharedProject {
    pub name: String,
    pub sharer_name: Option<String>,
    pub track_count: u32,
    pub missing_samples: u32,
    pub data: Project,
}

/// A list or thing fetched for a dialog.
#[derive(Clone, Debug, Default)]
pub enum Loaded<T> {
    #[default]
    Not,
    Loading,
    Ready(T),
    /// The status: 404 for what is gone, 0 when nobody answered.
    Failed(u16),
}

#[derive(Debug, Default)]
pub struct Session {
    pub clock: ChangeClock,
    created_at: Option<f64>,
    pub saving: bool,
    pub failed: bool,
    pub open_dialog: Option<OpenTab>,
    pub conflict: Option<Conflict>,
    pub ask: Option<Ask>,
    pub cloud_links: CloudLinks,

    pub local_projects: Loaded<Vec<ProjectMeta>>,
    /// The projects and how many there may be.
    pub cloud_projects: Loaded<(Vec<CloudProjectSummary>, u32)>,
    pub versions: Loaded<Vec<VersionSummary>>,
    /// The shares and how many may be live.
    pub shares: Loaded<(Vec<ShareSummary>, u32)>,
    /// The share just made.
    pub new_share: Loaded<ShareSummary>,
    /// The share of `?share=`, and its token.
    pub shared: Loaded<SharedProject>,
    pub share_token: Option<String>,

    armed: bool,
    /// The content as last looked at (`contentChanged`).
    seen: Option<(String, Doc)>,
}

/// What an answer of the API is for.
#[derive(Clone, Debug)]
pub enum Tag {
    Push { id: String, name: String, base: Option<u32>, recreate: bool, toast: bool },
    CloudList,
    OpenCloud { id: String, restored: bool },
    DeleteCloud { id: String },
    Versions,
    Restore { id: String, version: String },
    Version { name: String },
    Shares,
    CreateShare,
    Revoke,
    Shared,
}

#[derive(Serialize, Debug, Clone)]
#[serde(untagged)]
pub enum Body {
    Create {
        id: String,
        name: String,
        data: Box<Project>,
    },
    Update {
        name: String,
        data: Box<Project>,
        #[serde(rename = "baseRevision")]
        base_revision: u32,
    },
    Restore {
        #[serde(rename = "baseRevision")]
        base_revision: u32,
    },
    Share {
        #[serde(rename = "projectId")]
        project_id: String,
    },
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Refused {
    code: Option<String>,
    revision: Option<u32>,
}

fn links_key(user: &str) -> String {
    format!("rmh-studio-cloud-links:{user}")
}

const PROJECTS: &str = "/api/studio/projects";
const SHARES: &str = "/api/studio/shares";

impl Session {
    pub(crate) fn created_at(&self) -> Option<f64> {
        self.created_at
    }
}

impl App {
    // ─── What the screen reads ──────────────────────────────────────────────

    pub fn signed_in(&self) -> bool {
        self.user_id.is_some()
    }
    pub fn save_state(&self) -> SaveState {
        let s = &self.session;
        derive_save_state(s.clock.is_dirty(), s.saving, s.failed)
    }
    /// The open project has a copy on the account.
    pub fn linked(&self) -> bool {
        self.store.project_id.as_ref().is_some_and(|id| self.session.cloud_links.contains_key(id))
    }
    fn link(&self) -> Option<u32> {
        self.session.cloud_links.get(self.store.project_id.as_ref()?).copied()
    }

    pub(crate) fn load_links(&mut self, raw: Option<&str>) {
        self.session.cloud_links = parse_cloud_links(raw);
    }
    pub(crate) fn links_key(&self) -> Option<String> {
        self.user_id.as_deref().map(links_key)
    }

    fn save_links(&mut self) {
        if let Some(key) = self.links_key() {
            let value = kit::json::write(&self.session.cloud_links).unwrap_or_default();
            self.queue.push(Cmd::Keep(key, value));
        }
    }
    fn set_link(&mut self, id: &str, revision: u32) {
        self.session.cloud_links.insert(id.into(), revision);
        self.save_links();
    }
    fn remove_link(&mut self, id: &str) {
        self.session.cloud_links.remove(id);
        self.save_links();
    }

    fn http(&mut self, method: &'static str, path: String, body: Option<Body>, tag: Tag) {
        self.queue.push(Cmd::Http { method, path, body, tag });
    }

    // ─── Change tracking and autosave ───────────────────────────────────────

    /// After every update: did anything a project file holds change?
    pub(crate) fn watch_content(&mut self) {
        let now = (self.store.project_name.clone(), self.store.doc());
        if let Some(seen) = &self.session.seen
            && (seen.0 != now.0 || !seen.1.same(&now.1))
        {
            self.session.clock.record_change(time::now());
            self.arm();
        }
        self.session.seen = Some(now);
    }

    fn arm(&mut self) {
        if self.session.armed {
            return;
        }
        match autosave_decision(&self.session.clock, time::now()) {
            Autosave::Wait(ms) => {
                self.session.armed = true;
                self.queue.push(Cmd::Later(ms, Event::Autosave));
            }
            Autosave::Save => self.write_local(After::Nothing),
            Autosave::Idle => {}
        }
    }

    pub(crate) fn autosave(&mut self) {
        self.session.armed = false;
        self.arm();
    }

    /// Loads something into the store without it counting as an edit.
    fn load_into_store(&mut self, created_at: Option<f64>, apply: impl FnOnce(&mut App)) {
        apply(self);
        self.session.seen = Some((self.store.project_name.clone(), self.store.doc()));
        self.session.created_at = created_at;
        self.session.clock.mark_pristine();
        self.session.failed = false;
    }

    /// The project file of the open project, ids and first-saved time made if need be.
    pub(crate) fn built_project(&mut self) -> Project {
        let id = self.store.project_id.clone().unwrap_or_else(|| {
            let id = time::new_id();
            self.store.project_id = Some(id.clone());
            id
        });
        let now = time::now();
        let created_at = *self.session.created_at.get_or_insert(now);
        let s = &self.store;
        Project {
            id,
            name: s.project_name.clone(),
            bpm: s.bpm,
            time_signature: *s.time_signature,
            tracks: s.tracks.to_vec(),
            clips: (*s.clips).clone(),
            patterns: s.patterns.to_vec(),
            master_volume: s.master_volume,
            created_at,
            updated_at: now,
        }
    }

    fn write_local(&mut self, after: After) {
        let project = Box::new(self.built_project());
        let covered = self.session.clock.change_count;
        self.session.saving = true;
        self.queue.push(Cmd::SaveLocal { project, covered, after });
    }

    /// Keeps the open project on this device without touching the session (before a jam is joined).
    pub(crate) fn backup_local(&mut self) {
        let mut project = Box::new(self.built_project());
        project.created_at = project.updated_at;
        let covered = 0;
        self.queue.push(Cmd::SaveLocal { project, covered, after: After::Nothing });
    }

    pub(crate) fn local_saved(&mut self, ok: bool, covered: u32, after: After) {
        self.session.saving = false;
        self.session.failed = !ok;
        if ok {
            self.session.clock.record_saved(covered);
        } else {
            if after != After::Nothing {
                self.notices.push(Notice::SaveFailed);
            }
            return;
        }
        let id = self.store.project_id.clone();
        match after {
            After::Nothing => {}
            After::PushLinked => {
                if self.user_id.is_some()
                    && let Some(base) = self.link()
                {
                    self.push_cloud(Some(base), true, false);
                }
            }
            After::Push => {
                if id.is_some() {
                    let base = self.link();
                    self.push_cloud(base, true, true);
                }
            }
            After::SavedAs(name) => self.notices.push(Notice::SavedAs(name)),
            After::Shared => self.notices.push(Notice::SharedOpened),
        }
    }

    // ─── Save, Save as, Rename, New, Open ───────────────────────────────────

    pub fn save(&mut self) {
        self.write_local(After::PushLinked);
    }

    pub fn save_as(&mut self) {
        self.session.ask = Some(Ask::SaveAs { initial: self.store.project_name.clone() });
    }

    pub fn rename(&mut self) {
        self.session.ask = Some(Ask::Rename { initial: self.store.project_name.clone() });
    }

    /// The name typed into the prompt, or None for Cancel. False for a name that will not do (the prompt stays).
    pub fn answer_name(&mut self, name: Option<&str>) -> bool {
        let Some(name) = name else {
            self.session.ask = None;
            return true;
        };
        let Some(name) = normalize_name(name) else { return false };
        match self.session.ask.take() {
            Some(Ask::SaveAs { .. }) => {
                self.session.created_at = Some(time::now());
                self.store.set_project_identity(Some(time::new_id()), &name);
                self.write_local(After::SavedAs(name));
            }
            Some(Ask::Rename { .. }) => {
                let id = self.store.project_id.clone();
                self.store.set_project_identity(id, &name);
                self.save();
            }
            other => self.session.ask = other,
        }
        true
    }

    /// Does `act`, after asking when unsaved changes would be lost.
    fn unless_dirty(&mut self, act: Act) {
        if self.session.clock.is_dirty() {
            self.session.ask = Some(Ask::Confirm(act));
        } else {
            self.act(act);
        }
    }

    /// The confirmation's answer.
    pub fn answer(&mut self, yes: bool) {
        if let Some(Ask::Confirm(act)) = self.session.ask.take()
            && yes
        {
            self.act(act);
        }
    }

    pub fn new_project(&mut self) {
        self.unless_dirty(Act::New);
    }
    pub fn open_local(&mut self, id: &str) {
        self.unless_dirty(Act::OpenLocal(id.into()));
    }
    pub fn open_cloud(&mut self, id: &str) {
        self.unless_dirty(Act::OpenCloud(id.into()));
    }
    pub fn delete_local(&mut self, id: &str, name: &str) {
        self.session.ask = Some(Ask::Confirm(Act::DeleteLocal(id.into(), name.into())));
    }
    pub fn delete_cloud(&mut self, id: &str, name: &str) {
        self.session.ask = Some(Ask::Confirm(Act::DeleteCloud(id.into(), name.into())));
    }
    pub fn delete_current(&mut self) {
        if let Some(id) = self.store.project_id.clone() {
            let name = self.store.project_name.clone();
            self.delete_local(&id, &name);
        }
    }
    pub fn delete_current_from_account(&mut self) {
        if let Some(id) = self.store.project_id.clone() {
            let name = self.store.project_name.clone();
            self.delete_cloud(&id, &name);
        }
    }
    pub fn save_to_account(&mut self) {
        if self.user_id.is_some() {
            self.write_local(After::Push);
        }
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::New => self.load_into_store(None, |app| app.store.new_project()),
            Act::OpenLocal(id) => self.queue.push(Cmd::LoadLocal(id)),
            Act::OpenCloud(id) => self.load_cloud(&id, false),
            Act::Restore(version) => {
                if let (Some(id), Some(base)) = (self.store.project_id.clone(), self.link()) {
                    self.restore(&id, version, base);
                }
            }
            Act::VersionCopy(version, name) => {
                if let Some(id) = self.store.project_id.clone() {
                    let path = format!("{PROJECTS}/{id}/versions/{version}");
                    self.http("GET", path, None, Tag::Version { name });
                }
            }
            Act::SharedCopy => self.open_shared_now(),
            Act::DeleteLocal(id, _) => self.queue.push(Cmd::DeleteLocal(id)),
            Act::DeleteCloud(id, _) => {
                self.http("DELETE", format!("{PROJECTS}/{id}"), None, Tag::DeleteCloud { id });
            }
        }
    }

    fn apply_project(&mut self, project: &Project, name: &str) {
        let created = Some(project.created_at);
        self.load_into_store(created, |app| app.store.set_project(project, name));
    }

    pub(crate) fn local_loaded(&mut self, found: Result<Option<Box<Project>>, ()>) {
        match found {
            Ok(Some(project)) => {
                self.apply_project(&project, &project.name);
                self.session.open_dialog = None;
                self.queue.push(Cmd::CheckSamples);
            }
            Ok(None) => self.notices.push(Notice::OpenMissing),
            Err(()) => self.notices.push(Notice::OpenFailed),
        }
    }

    pub(crate) fn samples_checked(&mut self, available: &[String]) {
        let missing = count_missing_samples(&self.store.clips, available);
        if missing > 0 {
            self.notices.push(Notice::MissingSamples(missing));
        }
    }

    pub(crate) fn local_deleted(&mut self, id: &str, ok: bool) {
        if !ok {
            self.notices.push(Notice::DeleteFailed);
            return;
        }
        if self.store.project_id.as_deref() == Some(id) {
            self.load_into_store(None, |app| app.store.new_project());
        }
        self.load_local_list();
    }

    // ─── The account ────────────────────────────────────────────────────────

    fn push_cloud(&mut self, base: Option<u32>, recreate: bool, toast: bool) {
        let Some(id) = self.store.project_id.clone() else { return };
        let name = cut(self.store.project_name.trim(), MAX_PROJECT_NAME);
        let name = if name.is_empty() { "Untitled Project".to_owned() } else { name };
        let mut data = Box::new(self.built_project());
        data.name = name.clone();
        self.session.saving = true;
        let tag = Tag::Push { id: id.clone(), name: name.clone(), base, recreate, toast };
        match base {
            None => self.http("POST", PROJECTS.into(), Some(Body::Create { id, name, data }), tag),
            Some(base_revision) => {
                let path = format!("{PROJECTS}/{id}");
                self.http("PUT", path, Some(Body::Update { name, data, base_revision }), tag);
            }
        }
    }

    fn load_cloud(&mut self, id: &str, restored: bool) {
        self.http("GET", format!("{PROJECTS}/{id}"), None, Tag::OpenCloud { id: id.into(), restored });
    }

    fn restore(&mut self, id: &str, version: String, base: u32) {
        self.session.saving = true;
        let path = format!("{PROJECTS}/{id}/versions/{version}/restore");
        let tag = Tag::Restore { id: id.into(), version };
        self.http("POST", path, Some(Body::Restore { base_revision: base }), tag);
    }

    /// Writes an earlier version of the open account project back as a new save, then opens it.
    pub fn restore_version(&mut self, version_id: &str) {
        if self.link().is_some() {
            self.unless_dirty(Act::Restore(version_id.into()));
        }
    }

    /// Opens an earlier version as a new local project.
    pub fn open_version_as_copy(&mut self, version_id: &str, copy_name: &str) {
        if self.store.project_id.is_some() {
            self.unless_dirty(Act::VersionCopy(version_id.into(), copy_name.into()));
        }
    }

    pub fn resolve_conflict(&mut self, choice: ConflictChoice) {
        let Some(pending) = self.session.conflict.take() else { return };
        match (choice, pending.version_id) {
            (ConflictChoice::Cancel, _) => {}
            (ConflictChoice::Overwrite, Some(version)) => self.restore(&pending.id, version, pending.revision),
            (ConflictChoice::Overwrite, None) => self.push_cloud(Some(pending.revision), true, true),
            (ConflictChoice::OpenNewer, _) => self.load_cloud(&pending.id, false),
        }
    }

    // ─── Lists for the dialogs ──────────────────────────────────────────────

    pub fn open_dialog(&mut self, tab: Option<OpenTab>) {
        self.session.open_dialog = tab;
        if tab.is_some() {
            self.load_local_list();
            self.load_cloud_list();
        }
    }
    pub fn load_local_list(&mut self) {
        if matches!(self.session.local_projects, Loaded::Not | Loaded::Failed(_)) {
            self.session.local_projects = Loaded::Loading;
        }
        self.queue.push(Cmd::ListLocal);
    }
    pub fn load_cloud_list(&mut self) {
        if self.user_id.is_some() {
            if !matches!(self.session.cloud_projects, Loaded::Ready(_)) {
                self.session.cloud_projects = Loaded::Loading;
            }
            self.http("GET", PROJECTS.into(), None, Tag::CloudList);
        }
    }
    pub fn load_versions(&mut self) {
        if let Some(id) = self.store.project_id.clone() {
            self.session.versions = Loaded::Loading;
            self.http("GET", format!("{PROJECTS}/{id}/versions"), None, Tag::Versions);
        }
    }
    pub fn load_shares(&mut self) {
        if self.user_id.is_some() {
            if !matches!(self.session.shares, Loaded::Ready(_)) {
                self.session.shares = Loaded::Loading;
            }
            self.http("GET", SHARES.into(), None, Tag::Shares);
        }
    }
    /// Shares the server's copy of the open account project.
    pub fn create_share(&mut self) {
        if let Some(id) = self.store.project_id.clone() {
            self.session.new_share = Loaded::Loading;
            self.http("POST", SHARES.into(), Some(Body::Share { project_id: id }), Tag::CreateShare);
        }
    }
    pub fn revoke_share(&mut self, token: &str) {
        if is_share_token(token) {
            self.http("DELETE", format!("{SHARES}/{token}"), None, Tag::Revoke);
        }
    }
    /// Copies the address of a share; `Event::Copied` says whether the browser let it.
    pub fn copy_share_link(&mut self, token: &str) {
        self.queue.push(Cmd::CopyShareLink(token.into()));
    }

    // ─── A shared project ───────────────────────────────────────────────────

    pub(crate) fn read_shared(&mut self, token: String) {
        self.session.share_token = Some(token.clone());
        if is_share_token(&token) {
            self.session.shared = Loaded::Loading;
            self.http("GET", format!("{SHARES}/{token}"), None, Tag::Shared);
        } else {
            self.session.shared = Loaded::Failed(404);
        }
    }
    pub fn dismiss_shared(&mut self) {
        self.session.share_token = None;
        self.session.shared = Loaded::Not;
    }
    /// Opens the shared snapshot as a new project of the viewer's own.
    pub fn open_shared_copy(&mut self) {
        if matches!(self.session.shared, Loaded::Ready(_)) {
            self.unless_dirty(Act::SharedCopy);
        }
    }
    fn open_shared_now(&mut self) {
        let Loaded::Ready(shared) = &self.session.shared else { return };
        let name = cut(shared.name.trim(), MAX_PROJECT_NAME);
        let name = if name.is_empty() { "Untitled Project".to_owned() } else { name };
        let track = |n: u32| {
            kit::use_t("studio-projects").with("shared-audio-track", "Audio track {{n}}", &[("n", &n)]).into_owned()
        };
        let copy = copy_from_share(&shared.data, Some(&name), time::now(), time::new_id, track);
        self.apply_project(&copy, &name);
        self.dismiss_shared();
        self.write_local(After::Shared);
    }

    // ─── Answers ────────────────────────────────────────────────────────────

    pub(crate) fn answered(&mut self, tag: Tag, status: u16, text: &str) {
        let ok = (200..300).contains(&status);
        let refused: Refused = if ok { Refused::default() } else { kit::json::read(text).unwrap_or_default() };
        let code = refused.code.as_deref();
        let stale = status == 409 && matches!(code, Some("stale" | "exists"));
        match tag {
            Tag::Push { id, name, base, recreate, toast } => {
                self.session.saving = false;
                #[derive(Deserialize)]
                struct Saved {
                    project: CloudProjectSummary,
                }
                if let Some(saved) = ok.then(|| kit::json::read::<Saved>(text)).flatten() {
                    self.set_link(&id, saved.project.revision);
                    self.session.failed = false;
                    if toast {
                        self.notices.push(Notice::SavedAccount);
                    }
                    self.refresh_cloud();
                } else if stale {
                    if let Some(revision) = refused.revision {
                        self.session.conflict = Some(Conflict { id, name, revision, version_id: None });
                    }
                } else if code == Some("not-found") && base.is_some() && recreate {
                    // Deleted from the account on another device: this save puts it back.
                    self.remove_link(&id);
                    self.push_cloud(None, false, toast);
                } else {
                    self.session.failed = true;
                    self.notices.push(match code {
                        Some("limit") => Notice::LimitReached,
                        Some("too-large") => Notice::TooLarge,
                        Some("id-taken") => Notice::IdTaken,
                        _ => Notice::SaveAccountFailed,
                    });
                }
            }
            Tag::CloudList => {
                #[derive(Deserialize)]
                struct List {
                    projects: Vec<CloudProjectSummary>,
                    limit: u32,
                }
                self.session.cloud_projects = match ok.then(|| kit::json::read::<List>(text)).flatten() {
                    Some(l) => Loaded::Ready((l.projects, l.limit)),
                    None => Loaded::Failed(status),
                };
            }
            Tag::OpenCloud { id, restored } => {
                #[derive(Deserialize)]
                struct Cloud {
                    id: String,
                    name: String,
                    revision: u32,
                    data: Project,
                }
                #[derive(Deserialize)]
                struct Got {
                    project: Cloud,
                }
                if let Some(Got { project }) = ok.then(|| kit::json::read::<Got>(text)).flatten() {
                    let data = Project { id: project.id.clone(), ..project.data };
                    self.apply_project(&data, &project.name);
                    self.session.open_dialog = None;
                    self.set_link(&id, project.revision);
                    self.write_local(After::Nothing);
                    self.queue.push(Cmd::CheckSamples);
                    if restored {
                        self.notices.push(Notice::Restored);
                    }
                } else {
                    self.notices.push(Notice::OpenAccountFailed);
                }
            }
            Tag::DeleteCloud { id } => {
                // Already gone is the outcome asked for.
                if ok || status == 404 {
                    self.remove_link(&id);
                    self.refresh_cloud();
                } else {
                    self.notices.push(Notice::DeleteFailed);
                }
            }
            Tag::Versions => {
                #[derive(Deserialize)]
                struct List {
                    versions: Vec<VersionSummary>,
                }
                self.session.versions = match ok.then(|| kit::json::read::<List>(text)).flatten() {
                    Some(l) => Loaded::Ready(l.versions),
                    None => Loaded::Failed(status),
                };
            }
            Tag::Restore { id, version } => {
                self.session.saving = false;
                if ok {
                    self.refresh_cloud();
                    self.load_cloud(&id, true);
                } else if let Some(revision) = refused.revision.filter(|_| stale) {
                    let name = self.store.project_name.clone();
                    self.session.conflict = Some(Conflict { id, name, revision, version_id: Some(version) });
                } else {
                    self.notices.push(if status == 404 { Notice::RestoreMissing } else { Notice::RestoreFailed });
                }
            }
            Tag::Version { name } => {
                #[derive(Deserialize)]
                struct Version {
                    name: String,
                    data: Project,
                }
                #[derive(Deserialize)]
                struct Got {
                    version: Version,
                }
                if let Some(Got { version }) = ok.then(|| kit::json::read::<Got>(text)).flatten() {
                    let now = time::now();
                    let mut name = cut(name.trim(), MAX_PROJECT_NAME);
                    if name.is_empty() {
                        name = version.name;
                    }
                    let data = Project {
                        id: time::new_id(),
                        name: name.clone(),
                        created_at: now,
                        updated_at: now,
                        ..version.data
                    };
                    self.apply_project(&data, &name);
                    self.write_local(After::Nothing);
                    self.queue.push(Cmd::CheckSamples);
                } else {
                    self.notices.push(Notice::CopyFailed);
                }
            }
            Tag::Shares => {
                #[derive(Deserialize)]
                struct List {
                    shares: Vec<ShareSummary>,
                    limit: u32,
                }
                self.session.shares = match ok.then(|| kit::json::read::<List>(text)).flatten() {
                    Some(l) => Loaded::Ready((l.shares, l.limit)),
                    None => Loaded::Failed(status),
                };
            }
            Tag::CreateShare => {
                #[derive(Deserialize)]
                struct Got {
                    share: ShareSummary,
                }
                self.session.new_share = match ok.then(|| kit::json::read::<Got>(text)).flatten() {
                    Some(g) => Loaded::Ready(g.share),
                    None => Loaded::Failed(status),
                };
                if ok {
                    self.load_shares();
                }
            }
            Tag::Revoke => self.load_shares(),
            Tag::Shared => {
                #[derive(Deserialize)]
                struct Got {
                    share: SharedProject,
                }
                self.session.shared = match ok.then(|| kit::json::read::<Got>(text)).flatten() {
                    Some(g) => Loaded::Ready(g.share),
                    None => Loaded::Failed(status),
                };
            }
        }
    }

    fn refresh_cloud(&mut self) {
        if !matches!(self.session.cloud_projects, Loaded::Not) {
            self.load_cloud_list();
        }
        if !matches!(self.session.versions, Loaded::Not) {
            self.load_versions();
        }
    }

    /// The samples of the last check, shared for the pattern of the rest.
    pub(crate) fn samples_listed(&mut self, samples: Vec<SampleMeta>) {
        self.samples = Rc::new(samples);
    }
}
