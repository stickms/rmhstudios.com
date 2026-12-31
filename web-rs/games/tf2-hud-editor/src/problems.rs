//! What is wrong in the files that were changed, or in all of them (`ProblemsPanel.tsx`).

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::ai::problem_context;
use tf2_hud::project::paths::{ext, is_text};
use tf2_hud::validate::{Code, Issue, Severity, count};
use tf2_ui::{IconBtn, empty_note, icon, icons, panel_head, t, tick};

use crate::Msg as All;
use crate::core::{Core, Question};

/// Problems that are drawn at first, and as many more each time their end comes near.
const PART: usize = 100;

#[derive(Default)]
pub struct Problems {
    notes: bool,
    /// Parts that are drawn after the first.
    more: usize,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    AllFiles(bool),
    Notes(bool),
    More,
    /// Shows the place, in bytes from the file's start.
    Go(String, usize),
    /// Asks the assistant to mend a problem: its file, and its place among those of all files.
    Mend(String, usize),
}

fn on(msg: Msg) -> String {
    act(&All::Problems(msg))
}

/// As the assistant is told of it.
fn word(code: Code) -> &'static str {
    match code {
        Code::Syntax => "syntax",
        Code::MissingBase => "missing-base",
        Code::UnknownFont => "unknown-font",
        Code::UnknownColor => "unknown-color",
        Code::UnknownBorder => "unknown-border",
        Code::MissingTexture => "missing-texture",
        Code::Misplaced => "misplaced",
        Code::UppercasePath => "uppercase-path",
        Code::Oversized => "oversized",
    }
}

/// Files that are to be looked through and are not here. A material has little to go wrong, and there are thousands.
fn unread(core: &Core) -> Vec<std::rc::Rc<str>> {
    let is_here = |path: &str| core.project.overlay.get(path).is_some() || core.base.bytes(path).is_some();
    let is_wanted = |path: &str| is_text(path) && ext(path) != "vmt" && !is_here(path);
    core.paths().into_iter().filter(|path| is_wanted(path)).collect()
}

fn row(at: usize, issue: &Issue) -> Html {
    let t = t();
    let (shape, tone, kind) = match issue.severity {
        Severity::Error => (icons::CIRCLE_ALERT, "text-app-danger", "error"),
        Severity::Warning => (icons::ALERT_TRIANGLE, "text-app-warning", "warning"),
        Severity::Info => (icons::INFO, "text-app-info", "info"),
    };
    let is_panel = issue.path.to_ascii_lowercase().ends_with(".res");
    html! {
        li data-key=(at) class="flex items-start" {
            button type="button" data-do=(on(Msg::Go(issue.path.clone(), issue.at.unwrap_or(0))))
                class="flex min-w-0 flex-1 items-start gap-2 px-3 py-2 text-start hover:bg-app-surface-hover" {
                span title=(kind) class={ "mt-0.5 shrink-0 " (tone) } { (icon(shape, "size-4")) }
                span class="min-w-0" {
                    span class="block text-xs text-app-text" { (issue.message) }
                    span class="block truncate font-mono text-[11px] text-app-text-dim" {
                        (issue.path) @if let Some((line, _)) = issue.line { ":" (line) }
                    }
                }
            }
            @if is_panel && issue.severity != Severity::Info {
                (IconBtn {
                    icon: Some(icons::SPARKLES), small: true, class: "mt-1.5 me-1", label: t.s("fix-with-ai", "Fix this with the assistant"),
                    press: on(Msg::Mend(issue.path.clone(), at)), ..IconBtn::default()
                }.html())
            }
        }
    }
}

impl Problems {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::AllFiles(all) => {
                (core.all_files, self.more) = (all, 0);
                if all {
                    let missing = unread(core);
                    core.want_many(cx, missing.iter().map(|path| &**path));
                }
            }
            Msg::Notes(notes) => (self.notes, self.more) = (notes, 0),
            Msg::More => self.more += 1,
            Msg::Go(path, at) => core.jump(cx, &path, at),
            Msg::Mend(path, at) => {
                let issues = core.issues();
                let Some(issue) = issues.get(at).filter(|issue| issue.path == path) else { return };
                let message: String = issue.message.chars().take(200).collect();
                let about = problem_context(&path, word(issue.code), &issue.message, issue.line.map(|(line, _)| line));
                let prompt = t().with("fix-with-ai-prompt", "Fix this problem: {{problem}}", &[("problem", &message)]);
                core.question = Some(Question { prompt: prompt.into_owned(), send: true, about: Some(about) });
            }
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let issues = core.issues();
        let [errors, warnings, infos] = count(issues);
        let all = issues.iter().enumerate().filter(|(_, issue)| self.notes || issue.severity != Severity::Info);
        let there = if self.notes { issues.len() } else { errors + warnings };
        let shown = (self.more + 1) * PART;
        let unread = if core.all_files && !core.has_many_to_come() { self::unread(core).len() } else { 0 };
        let check = t.s("check-all", "Check every file");
        let notes = t.s("show-info", "Show texture notes");
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (panel_head(t.s("problems", "Problems"), html! {
                    span class="text-[11px] text-app-text-muted" { (errors) " · " (warnings) " · " (infos) }
                }))
                div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-app-border px-3 py-2 text-xs text-app-text-muted" {
                    label class="flex items-center gap-2 pointer-coarse:min-h-11" { (tick(check, core.all_files, &on(Msg::AllFiles(!core.all_files)))) (check) }
                    label class="flex items-center gap-2 pointer-coarse:min-h-11" { (tick(notes, self.notes, &on(Msg::Notes(!self.notes)))) (notes) }
                }
                div class="min-h-0 flex-1 overflow-y-auto" {
                    @if unread > 0 {
                        p role="status" class="border-b border-app-border px-3 py-2 text-xs text-app-warning" {
                            (t.count("files-unread", "{{count}} file could not be loaded and was not checked.", "{{count}} files could not be loaded and were not checked.", unread as i64))
                        }
                    }
                    @if there == 0 && core.all_files && core.has_many_to_come() {
                        (empty_note(t.s("loading", "Loading…")))
                    } @else if there == 0 && unread > 0 {
                    } @else if there == 0 {
                        (empty_note(if core.all_files { t.s("all-clear-all", "No problems found in any file.") } else { t.s("all-clear", "No problems in your changed files.") }))
                    } @else {
                        ul { @for (at, issue) in all.take(shown) { (row(at, issue)) } }
                        @if shown < there { div data-key=(shown) data-seen=(on(Msg::More)) class="h-px" {} }
                    }
                }
            }
        }
    }
}
