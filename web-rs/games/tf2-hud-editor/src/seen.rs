//! A HUD's own page, and that of a link to one (`Tf2HudDetail.tsx`, `WorkshopReport.tsx`): what it is, how it looks on
//! every page, which files it changes, and what can be done with it.

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};
use tf2_hud::drafts::{Draft, Hud, Visibility};
use tf2_ui::report::{self, Report};
use tf2_ui::{Btn, Header, Hue, Kind, Tone, encode, header, icon, icons, pill, t};

use crate::Msg as All;
use crate::chips::Chips;
use crate::core::Core;
use crate::export::{self, Export};
use crate::io;
use crate::picker::Picker;
use crate::preview::Preview;
use crate::toolbar::Toolbar;

const HUDS: &str = "/api/tf2-hud/huds/";
const EDITOR: &str = "/tf2/hud-editor/editor?";
/// Of a HUD's name.
const LONGEST: usize = 80;

#[derive(Default)]
pub struct Seen {
    pub hud: Option<Box<Hud>>,
    /// Its files are here.
    pub ready: bool,
    report: Option<Report>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Like,
    #[serde(skip)]
    Liked(Answer),
    /// Opens a copy in the editor.
    Copy,
    Download,
    /// Opens the report dialog, or closes it.
    Reporting(bool),
    Report(report::Msg),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Likes {
    liked: bool,
    like_count: u32,
}

fn on(msg: Msg) -> String {
    act(&All::Seen(msg))
}

impl Seen {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        let t = t();
        let Some(hud) = &mut self.hud else { return };
        match msg {
            Msg::Like if !core.member => core.say(cx, Tone::Info, t.s("sign-in-like", "Sign in to like HUDs.")),
            Msg::Like => {
                let path = [HUDS, &encode(&hud.id), "/like"].concat();
                cx.send("POST", &path, None::<&()>, |answer| All::Seen(Msg::Liked(answer)));
            }
            Msg::Liked(answer) => match answer.found::<Likes>() {
                Some(now) => (hud.liked, hud.like_count) = (now.liked, now.like_count),
                None => core.say(cx, Tone::Error, t.s("like-failed", "Could not update your like.")),
            },
            Msg::Copy if !self.ready || hud.removed => {}
            // The editor may read it by itself, and then its first save says what it was copied from.
            Msg::Copy if !hud.via_share || hud.visibility != Visibility::Private => {
                cx.go(&[EDITOR, "fork=", &encode(&hud.id)].concat());
            }
            // Only the link shows it. The copy is kept on this device, where the editor finds it.
            Msg::Copy => {
                let mut meta = hud.meta();
                let name = [&hud.title, " ", t.s("copy-suffix", "(copy)")].concat();
                meta.name = name.chars().take(LONGEST).collect();
                meta.author.clear();
                let (id, overlay) = (io::new_id(cx), core.project.overlay.clone());
                let to = [EDITOR, "draft=", &encode(&id)].concat();
                io::DRAFT.set(Some(Draft { id, meta, updated_at: cx.clock, overlay, remote_id: None }));
                cx.command("preview:copy", &to);
            }
            Msg::Download => {
                cx.later(0.0, All::Export(export::Msg::Go));
                if !hud.via_share {
                    cx.tell("POST", &[HUDS, &encode(&hud.id), "/download"].concat(), None::<&()>);
                }
            }
            Msg::Reporting(open) => self.report = open.then(|| Report::new("tf2-hud", &hud.id)),
            Msg::Report(msg) => {
                let wrong =
                    self.report.as_mut().and_then(|report| report.update(msg, cx, |msg| All::Seen(Msg::Report(msg))));
                if let Some(wrong) = wrong {
                    core.say(cx, Tone::Error, wrong);
                }
            }
        }
    }

    /// `broken` says why there is nothing to see. `link` is a HUD that was shared by a link.
    pub fn view(
        &self,
        core: &Core,
        preview: &Preview,
        toolbar: &Toolbar,
        export: &Export,
        broken: Option<&'static str>,
        progress: Option<(u32, u32)>,
        link: bool,
    ) -> Html {
        let t = t();
        if let Some(broken) = broken {
            return html! {
                div class="arrive app-page flex min-h-dvh flex-col items-center justify-center gap-4 bg-app-bg p-6 text-center text-app-text" {
                    p role="alert" class="max-w-md text-sm text-app-text-muted" { (broken) }
                    a href="/tf2/workshop?type=huds" class="rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg pointer-coarse:py-3" { (t.s("browse-workshop", "Browse the workshop")) }
                }
            };
        }
        let hud = self.hud.as_deref();
        let title = hud.map_or("TF2 HUD Editor", |hud| hud.title.as_str());
        html! {
            div class="app-page min-h-dvh bg-app-bg text-app-text" {
                (header(Header { title, back: ("/tf2/workshop", t.s("workshop", "HUD Workshop")), actions: html! {}, heading: false }))
                main class="mx-auto w-full max-w-6xl px-4 pb-16" {
                    div class="flex flex-wrap items-start justify-between gap-4 py-6" {
                        div class="min-w-0" {
                            h1 dir="auto" class="tf2hud-title text-4xl break-words sm:text-5xl" { (hud.map_or("…", |hud| hud.title.as_str())) }
                            @if let Some(hud) = hud { (about(hud, link)) }
                        }
                        (self.actions(core, export, link))
                    }
                    @if let Some((done, total)) = progress.filter(|(_, total)| *total > 0) {
                        p role="status" class="mb-3 text-xs text-app-text-muted" { (t.with("loading-hud", "Downloading files {{done}}/{{total}}…", &[("done", &done), ("total", &total)])) }
                    }
                    div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_16rem]" {
                        section aria-label=(t.s("preview", "Preview")) class="flex h-[min(70dvh,40rem)] min-h-96 min-w-0 flex-col overflow-hidden rounded-app border border-app-border" {
                            @if self.ready {
                                (toolbar.view(core))
                                (preview.view(core, &Chips::default(), &Picker::default(), true))
                            } @else {
                                div data-key="loading" class="flex flex-1 items-center justify-center text-sm text-app-text-dim" { (t.s("loading", "Loading…")) }
                            }
                        }
                        aside aria-label=(t.s("details", "Details")) class="min-w-0 space-y-4" {
                            (numbers(hud))
                            (files(hud))
                            p class="text-[11px] text-app-text-dim" {
                                (t.s("license-note", "Downloads include the LICENSE that comes with the TF2 Default base HUD; see it for the terms that apply."))
                            }
                        }
                    }
                }
                @if let Some(report) = &self.report { (report.view(&on(Msg::Reporting(false)), |msg| on(Msg::Report(msg)))) }
            }
        }
    }

    fn actions(&self, core: &Core, export: &Export, link: bool) -> Html {
        let t = t();
        let hud = self.hud.as_deref();
        let removed = hud.is_some_and(|hud| hud.removed);
        let (liked, likes) = hud.map_or((false, 0), |hud| (hud.liked, hud.like_count));
        let count = likes.to_string();
        let name = [t.s("likes", "Likes"), ": ", &count].concat();
        let busy = export.is_busy();
        html! {
            div class="flex flex-wrap items-center gap-2" {
                @if !link {
                    (Btn {
                        kind: if liked { Kind::Primary } else { Kind::Secondary }, icon: Some(icons::HEART), text: &count, label: Some(&name),
                        press: on(Msg::Like), off: hud.is_none() || removed, pressed: Some(liked),
                        class: if liked { "[&_svg]:fill-current" } else { "" }, ..Btn::default()
                    }.html())
                }
                @if let Some(hud) = hud {
                    @if hud.is_owner && !link {
                        a href={ (EDITOR) "hud=" (encode(&hud.id)) } class="inline-flex h-8 items-center gap-1.5 rounded-app-sm border border-app-border-bright bg-app-bg-subtle px-3 text-xs font-semibold hover:bg-app-surface-hover pointer-coarse:h-11" {
                            (icon(icons::PENCIL, "size-4"))
                            (t.s("open-editor", "Open in editor"))
                        }
                    }
                    @if core.member && !hud.is_owner && hud.visibility != Visibility::Private {
                        (Btn { icon: Some(icons::FLAG), text: use_t("workshop-reports").s("report-hud", "Report this HUD"), press: on(Msg::Reporting(true)), ..Btn::default() }.html())
                    }
                }
                (Btn { icon: Some(icons::GIT_FORK), text: t.s("edit-copy", "Edit a copy"), press: on(Msg::Copy), off: !self.ready || removed, ..Btn::default() }.html())
                (Btn {
                    kind: Kind::Primary, icon: Some(icons::DOWNLOAD), text: if busy { t.s("building", "Building…") } else { t.s("download", "Download") },
                    press: on(Msg::Download), off: !self.ready || busy, ..Btn::default()
                }.html())
            }
        }
    }
}

/// Whose it is, and what they say of it.
fn about(hud: &Hud, link: bool) -> Html {
    let t = t();
    html! {
        @if hud.removed && hud.is_owner {
            p role="status" class="arrive mt-2 text-sm font-semibold text-app-danger" {
                (use_t("workshop-reports").s("removed-hud", "Removed by a moderator. This HUD is private and cannot be published, renamed or copied."))
            }
        }
        p class="arrive mt-1 text-sm text-app-text-muted" {
            @if let Some(author) = &hud.author { (t.with("by", "by {{name}}", &[("name", &author.name)])) }
            @if let Some(of) = &hud.fork_of {
                " · "
                (t.with("fork-of", "fork of {{title}}", &[("title", &"")]))
                a href={ "/tf2/hud-editor/h/" (encode(&of.slug)) } class="underline" { (of.title) }
            }
            @if link { span class="ms-2" { (pill(Hue::Info, t.s("shared-link", "Shared link"))) } }
        }
        @if !hud.description.is_empty() {
            p dir="auto" class="arrive mt-3 max-w-2xl text-sm break-words whitespace-pre-line text-app-text" { (hud.description) }
        }
        @if !hud.tags.is_empty() {
            ul class="arrive mt-3 flex flex-wrap gap-1" { @for tag in &hud.tags { li { (pill(Hue::Neutral, tag)) } } }
        }
    }
}

fn numbers(hud: Option<&Hud>) -> Html {
    let t = t();
    let count = |of: fn(&Hud) -> u32| hud.map_or(0, of).to_string();
    let version = hud.map_or("–".into(), |hud| hud.latest_version.to_string());
    let rows = [
        (t.s("versions", "Version"), ["v", &version].concat()),
        (t.s("changed-files", "Changed files"), count(|hud| hud.manifest.len() as u32)),
        (t.s("forks", "Forks"), count(|hud| hud.fork_count)),
        (t.s("downloads", "Downloads"), count(|hud| hud.download_count)),
        (t.s("updated", "Updated"), hud.map_or("–".into(), |hud| tf2_ui::dates::day_of(&hud.updated_at))),
    ];
    html! {
        div class="rounded-app border border-app-border bg-app-bg-subtle p-3 text-xs text-app-text-muted" {
            dl class="space-y-1" {
                @for (name, value) in &rows { div class="flex justify-between" { dt { (name) } dd { (value) } } }
            }
        }
    }
}

fn files(hud: Option<&Hud>) -> Html {
    let t = t();
    let changed = hud.map(|hud| hud.manifest.as_slice()).unwrap_or_default();
    html! {
        div class="rounded-app border border-app-border bg-app-bg-subtle" {
            h2 class="tf2hud-panel-head border-b border-app-border px-3 py-2" { (t.s("files-changed", "Files changed from default")) }
            ul class="max-h-64 overflow-y-auto py-1" tabindex="0" aria-label=(t.s("files-changed", "Files changed from default")) {
                @if changed.is_empty() {
                    li class="px-3 py-3 text-xs text-app-text-dim" { (t.s("no-changes-yet", "No changes from the TF2 Default HUD yet.")) }
                }
                @for entry in changed {
                    li class="flex items-center gap-2 px-3 py-0.5 font-mono text-[11px]" {
                        span class=(if entry.deleted { "tf2hud-badge-deleted" } else { "tf2hud-badge-modified" }) { (if entry.deleted { "D" } else { "•" }) }
                        span class="truncate text-app-text-muted" { (entry.path) }
                    }
                }
            }
        }
    }
}
