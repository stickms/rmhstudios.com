//! `creative/ChallengePanel.tsx`, `ExportForChallenge.tsx` and `creative/JamPanel.tsx`.

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::export::progress;
use super::icons::{self, icon};
use super::parts::{self, fill};
use super::{Msg, Studio, fmt};
use crate::engine::app::Purpose;
use crate::engine::export::{
    CHALLENGE_AUDIO_MAX_BYTES, ExportMode, MixState, RangeRefusal, challenge_fit, safe_file_name,
};
use crate::engine::jam::JamStatus;
use crate::engine::session::Loaded;
use crate::engine::types::TrackType;

const RATE: f64 = 44_100.0;
const LIST: &str = "/api/studio/challenges";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Challenge {
    pub id: String,
    pub title: String,
    pub brief: String,
    pub sample_name: String,
    pub sample_url: String,
    pub ends_at: String,
    pub voting_ends_at: String,
    pub phase: String,
    pub entry_count: u32,
    pub entries: Vec<Entry>,
    pub my_entry_id: Option<String>,
    pub my_vote_entry_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub link_url: Option<String>,
    pub audio_url: Option<String>,
    pub vote_count: u32,
    pub is_winner: bool,
    pub mine: bool,
    pub author: Author,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Author {
    pub name: Option<String>,
    pub handle: Option<String>,
}

/// Which audio goes with the entry: the file chosen last, or the mix attached last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audio {
    File,
    Mix,
}

#[derive(Debug, Default)]
pub struct ChallengeUi {
    pub list: Loaded<Vec<Challenge>>,
    pub open: Option<String>,
    pub detail: Option<Challenge>,
    pub title: String,
    pub link: String,
    pub audio: Option<Audio>,
    pub busy: bool,
    /// A mix is being rendered for the entry.
    pub rendering: bool,
    pub message: String,
    pub too_large: bool,
}

/// What the site refused with.
fn said(text: &str) -> String {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Refused {
        error: Option<String>,
    }
    let error = kit::json::read::<Refused>(text).and_then(|r| r.error);
    error.unwrap_or_else(|| use_t("f-creative").s("challenge-error", "Something went wrong").to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EntryBody<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audio_key: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VoteBody<'a> {
    entry_id: &'a str,
}

fn path_of(id: &str) -> Option<String> {
    let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    plain.then(|| [LIST, "/", id].concat())
}

impl Studio {
    pub(super) fn load_challenges(&mut self, cx: &mut Cx<Msg>) {
        if !matches!(self.ui.challenge.list, Loaded::Ready(_)) {
            self.ui.challenge.list = Loaded::Loading;
        }
        cx.get(LIST, |a| Msg::Listed(a.status, a.text));
    }

    pub(super) fn load_challenge(&mut self, cx: &mut Cx<Msg>) {
        if let Some(path) = self.ui.challenge.open.as_deref().and_then(path_of) {
            cx.get(&path, |a| Msg::Detailed(a.status, a.text));
        }
    }

    pub(super) fn challenges_listed(&mut self, status: u16, text: &str) {
        #[derive(Deserialize)]
        struct List {
            challenges: Vec<Challenge>,
        }
        let answer = Answer { status, text: text.to_owned() };
        self.ui.challenge.list = match answer.found::<List>() {
            Some(list) => Loaded::Ready(list.challenges),
            None => Loaded::Failed(status),
        };
    }

    pub(super) fn challenge_detailed(&mut self, status: u16, text: &str) {
        let answer = Answer { status, text: text.to_owned() };
        if let Some(found) = answer.found::<Challenge>()
            && self.ui.challenge.open.as_deref() == Some(found.id.as_str())
        {
            self.ui.challenge.detail = Some(found);
        }
    }

    /// Submit: the audio is uploaded first, if there is any.
    pub(super) fn submit_entry(&mut self, cx: &mut Cx<Msg>) {
        if self.ui.challenge.busy || self.ui.challenge.title.trim().is_empty() {
            return;
        }
        match self.ui.challenge.audio {
            Some(audio) => {
                self.ui.challenge.busy = true;
                self.app.upload_challenge_audio((audio == Audio::File).then_some("#studio-entry-file"));
            }
            None if !self.ui.challenge.link.trim().is_empty() => {
                self.ui.challenge.busy = true;
                self.send_entry(cx, None);
            }
            None => {}
        }
    }

    pub(super) fn send_entry(&mut self, cx: &mut Cx<Msg>, key: Option<&str>) {
        let Some(path) = self.ui.challenge.open.as_deref().and_then(path_of) else { return };
        let link = self.ui.challenge.link.trim();
        let body =
            EntryBody { title: &self.ui.challenge.title, link_url: (!link.is_empty()).then_some(link), audio_key: key };
        cx.send("POST", &[&path, "/entry"].concat(), Some(&body), |a| Msg::Entered(a.status, a.text));
    }

    pub(super) fn vote(&mut self, cx: &mut Cx<Msg>, entry: &str) {
        let Some(path) = self.ui.challenge.open.as_deref().and_then(path_of) else { return };
        self.ui.challenge.busy = true;
        cx.send("POST", &[&path, "/vote"].concat(), Some(&VoteBody { entry_id: entry }), |a| {
            Msg::Voted(a.status, a.text)
        });
    }

    /// An entry or a vote was answered.
    pub(super) fn challenge_done(&mut self, cx: &mut Cx<Msg>, status: u16, text: &str, entry: bool) {
        self.ui.challenge.busy = false;
        let f = use_t("f-creative");
        if (200..300).contains(&status) {
            let word = if entry { f.s("entry-sent", "Entry submitted") } else { f.s("vote-sent", "Vote cast") };
            self.toast(cx, "success", word.to_owned());
            self.load_challenge(cx);
        } else {
            self.toast(cx, "error", said(text));
        }
    }

    /// "Export for this challenge": refused before rendering when it would only be thrown away.
    pub(super) fn export_for_challenge(&mut self) {
        self.ui.challenge.message.clear();
        self.ui.challenge.too_large = false;
        if let Ok(range) = self.app.export_range(ExportMode::Song) {
            let (bytes, fits) = challenge_fit(range.duration_seconds, RATE);
            if !fits {
                self.ui.challenge.too_large = true;
                self.ui.challenge.message = fill(
                    use_t("studio-export").s(
                        "challenge-too-large",
                        "This mix would be {{size}} MB, over the {{max}} MB limit for an entry. Download it instead.",
                    ),
                    &[
                        ("size", &fmt::number(bytes / (1024.0 * 1024.0), 1)),
                        ("max", &fmt::number(CHALLENGE_AUDIO_MAX_BYTES / (1024.0 * 1024.0), 0)),
                    ],
                );
                return;
            }
        }
        self.ui.challenge.rendering = true;
        self.app.render_mix(ExportMode::Song, 16, Some(RATE), Purpose::Challenge);
    }

    /// What became of the challenge's render.
    pub(super) fn watch_challenge_mix(&mut self) {
        if !self.ui.challenge.rendering || matches!(self.app.mix, MixState::Rendering { .. }) {
            return;
        }
        self.ui.challenge.rendering = false;
        if self.app.mix != MixState::Done {
            return;
        }
        let t = use_t("studio-export");
        if self.app.challenge_mix.is_some_and(|bytes| bytes > CHALLENGE_AUDIO_MAX_BYTES) {
            self.ui.challenge.too_large = true;
            self.ui.challenge.message = t
                .s("challenge-too-large-after", "The mix is over the 8 MB limit for an entry. Download it instead.")
                .to_owned();
        } else {
            self.ui.challenge.audio = Some(Audio::Mix);
            self.ui.challenge.message = t.s("challenge-attached", "Mix attached to your entry.").to_owned();
        }
    }

    pub(super) fn challenge_panel(&self) -> Html {
        let f = use_t("f-creative");
        let title = html! { (icon(icons::TROPHY, "h-4 w-4")) (f.s("challenge-title", "Sample flip")) };
        let body = html! {
            div class="px-4 pb-4" {
                @if self.ui.challenge.open.is_some() { (self.challenge_detail()) } @else { (self.challenge_list()) }
            }
        };
        parts::dialog(title, Some(&Msg::ClosePanel), "max-w-lg", body)
    }

    fn challenge_list(&self) -> Html {
        let f = use_t("f-creative");
        let phase = |p: &str| match p {
            "upcoming" => f.s("phase-upcoming", "Starts soon"),
            "open" => f.s("phase-open", "Submissions open"),
            "voting" => f.s("phase-voting", "Voting"),
            _ => f.s("phase-finished", "Finished"),
        };
        let none = f.s("challenge-none", "No sample flip is running yet. Check back soon.");
        html! {
            @match &self.ui.challenge.list {
                Loaded::Ready(list) if !list.is_empty() => {
                    ul class="space-y-2" {
                        @for c in list {
                            li data-key=(c.id) {
                                button type="button" data-do=(act(&Msg::Challenge(c.id.clone())))
                                    class="flex min-h-11 w-full flex-col items-stretch py-2 text-start hover:bg-app-surface-hover" {
                                    div class="flex items-center justify-between gap-2" {
                                        span class="font-medium text-app-text" { (c.title) }
                                        span class="text-xs text-app-text-muted" { (phase(&c.phase)) }
                                    }
                                    p class="mt-1 text-xs text-app-text-dim" {
                                        (fill(&f.count("challenge-entries", "{{n}} entry", "{{n}} entries", c.entry_count.into()), &[("n", &c.entry_count.to_string())]))
                                    }
                                }
                            }
                        }
                    }
                }
                Loaded::Ready(_) | Loaded::Failed(_) => { p class="text-sm text-app-text-muted" { (none) } }
                _ => { div class="surface-card h-24 rounded-app" aria-hidden="true" {} }
            }
        }
    }

    fn challenge_detail(&self) -> Html {
        let f = use_t("f-creative");
        let ui = &self.ui.challenge;
        let Some(c) = &ui.detail else {
            return html! { div class="surface-card h-24 rounded-app" aria-hidden="true" {} };
        };
        let field =
            "h-10 w-full rounded-app-sm border border-app-border bg-app-bg px-3 text-base sm:text-sm text-app-text";
        html! {
            div class="space-y-3" {
                (parts::button(parts::GHOST, parts::XS, &Msg::ChallengeBack, false, html! { (icon(icons::ARROW_LEFT, "size-3")) (f.s("challenge-back", "All challenges")) }))
                div {
                    h3 class="font-semibold text-app-text" { (c.title) }
                    @if !c.brief.is_empty() { p class="mt-1 text-sm text-app-text-muted" { (c.brief) } }
                    p class="mt-2 text-xs text-app-text-dim" { (c.sample_name) }
                    audio controls preload="none" src=(c.sample_url) class="mt-1 w-full" {}
                    p class="mt-2 text-xs text-app-text-dim" {
                        (fill(f.s("challenge-dates", "Submissions close {{close}}. Voting ends {{vote}}."),
                            &[("close", &fmt::date(&c.ends_at, fmt::Date::Full)), ("vote", &fmt::date(&c.voting_ends_at, fmt::Date::Full))]))
                    }
                }
                @if c.phase == "open" {
                    div class="surface-panel space-y-2 rounded-app p-4" {
                        p class="text-sm font-medium text-app-text" {
                            @if c.my_entry_id.is_some() { (f.s("entry-replace", "Replace your entry")) } @else { (f.s("entry-new", "Submit your flip")) }
                        }
                        input aria-label=(f.s("field-entry-title", "Entry title")) class=(field) placeholder=(f.s("entry-title", "Title")) maxlength="120"
                            value=(ui.title) data-input=(act(&Msg::EntryTitle("$value".into())));
                        input aria-label=(f.s("field-entry-link", "Link to your project export")) class=(field)
                            placeholder=(f.s("entry-link", "Link to your project export (https)")) maxlength="500" value=(ui.link)
                            data-input=(act(&Msg::EntryLink("$value".into())));
                        label class="flex items-center gap-2 text-xs text-app-text-muted" {
                            (icon(icons::UPLOAD, "h-3.5 w-3.5"))
                            input id="studio-entry-file" type="file" accept="audio/*" aria-label=(f.s("entry-file", "Audio bounce (WAV or MP3, up to 8 MB)"))
                                data-change=(act(&Msg::EntryFile));
                        }
                        (self.challenge_export())
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::Submit,
                            ui.busy || ui.title.trim().is_empty() || (ui.link.trim().is_empty() && ui.audio.is_none()),
                            html! { (f.s("entry-submit", "Submit")) }))
                    }
                }
                @if c.phase == "voting" {
                    p class="text-sm text-app-text-muted" {
                        @if c.my_vote_entry_id.is_some() { (f.s("vote-done", "You voted. Results appear when voting ends.")) }
                        @else { (f.s("vote-hint", "Listen, then vote for your favourite. One vote each.")) }
                    }
                }
                ul class="space-y-2" {
                    @for e in &c.entries {
                        li class="surface-card rounded-app p-4" data-key=(e.id) {
                            div class="flex items-center justify-between gap-2" {
                                span class="flex items-center gap-1.5 font-medium text-app-text" {
                                    @if e.is_winner {
                                        span role="img" aria-label=(f.s("winner", "Winner")) { (icon(icons::TROPHY, "h-4 w-4 text-app-accent")) }
                                    }
                                    (e.title)
                                }
                                @if c.phase == "finished" {
                                    span class="text-xs text-app-text-muted" {
                                        (fill(&f.count("votes", "{{n}} vote", "{{n}} votes", e.vote_count.into()), &[("n", &e.vote_count.to_string())]))
                                    }
                                }
                            }
                            p class="text-xs text-app-text-dim" { (e.author.name.as_deref().or(e.author.handle.as_deref()).unwrap_or("")) }
                            @if let Some(url) = &e.audio_url { audio controls preload="none" src=(url) class="mt-1 w-full" {} }
                            @if let Some(url) = e.link_url.as_deref().filter(|u| u.starts_with("https://") || u.starts_with("HTTPS://")) {
                                a href=(url) target="_blank" rel="noopener noreferrer nofollow ugc" class="mt-1 block truncate text-xs text-app-accent underline" { (url) }
                            }
                            @if c.phase == "voting" && !e.mine && c.my_vote_entry_id.is_none() {
                                (parts::button(parts::DEFAULT, &parts::class(&[parts::XS, "mt-2"]), &Msg::Vote(e.id.clone()), ui.busy,
                                    html! { (icon(icons::VOTE, "size-3")) (f.s("vote-button", "Vote")) }))
                            }
                            @if c.my_vote_entry_id.as_deref() == Some(e.id.as_str()) { p class="mt-2 text-xs text-app-accent" { (f.s("vote-yours", "Your vote")) } }
                        }
                    }
                    @if c.entries.is_empty() { li class="text-sm text-app-text-muted" { (f.s("entries-none", "No entries yet.")) } }
                }
            }
        }
    }

    fn challenge_export(&self) -> Html {
        let t = use_t("studio-export");
        let ui = &self.ui.challenge;
        let small = "flex min-h-9 items-center gap-1.5 rounded-app-sm border border-app-border px-3 text-xs hover:bg-app-surface-hover pointer-coarse:min-h-11";
        let failed = match self.app.mix {
            MixState::Error(Some(RangeRefusal::Empty)) => {
                t.s("challenge-empty", "There is nothing to export: no clips on tracks that are playing.")
            }
            MixState::Error(Some(RangeRefusal::TooLong)) => {
                t.s("challenge-long", "This project is longer than an export can be.")
            }
            MixState::Error(_) => t.s("challenge-failed", "The export did not finish. Try again."),
            MixState::Cancelled => t.s("cancelled", "Export cancelled."),
            _ => "",
        };
        html! {
            div class="space-y-1" {
                div class="flex flex-wrap items-center gap-2" {
                    @if ui.rendering {
                        button type="button" class=(small) data-do=(act(&Msg::CancelMix)) { (t.s("cancel", "Cancel")) }
                    } @else {
                        button type="button" class=(small) data-do=(act(&Msg::ChallengeExport)) {
                            (icon(icons::AUDIO_LINES, "size-3.5"))
                            (t.s("challenge-export", "Export for this challenge"))
                        }
                    }
                    @if ui.too_large { button type="button" class=(small) data-do=(act(&Msg::OpenExport)) { (t.s("challenge-download", "Download instead")) } }
                }
                @if ui.rendering && let MixState::Rendering { fraction, .. } = self.app.mix { (progress(t.s("progress-label", "Rendering"), fraction, "h-1.5")) }
                p role="status" aria-live="polite" class={ "min-h-4 text-xs " (if failed.is_empty() { "text-app-text-muted" } else { "text-app-danger" }) } {
                    @if failed.is_empty() { (ui.message) } @else { (failed) }
                }
            }
        }
    }

    /// The name of the file a chosen or rendered mix is saved under.
    pub(super) fn mix_name(&self) -> String {
        let typed = self.ui.export.name.trim();
        let name = if typed.is_empty() { &self.app.store.project_name } else { typed };
        [safe_file_name(name).as_str(), ".wav"].concat()
    }

    pub(super) fn jam_panel(&self) -> Html {
        let f = use_t("f-creative");
        let jam = &self.app.store.jam;
        let host = jam.my_id.is_some() && jam.my_id == jam.host_user_id;
        let title = html! { (icon(icons::USERS, "h-4 w-4")) (f.s("jam-title", "Live jam")) };
        let code = &self.ui.jam_code;
        let busy = jam.status == JamStatus::Connecting;
        let name_of = |id: &str| jam.peers.iter().find(|p| p.user_id == id).map_or("", |p| p.name.as_str());
        let body = html! {
            div class="px-4 pb-4" {
                @if jam.status != JamStatus::Live {
                    div class="space-y-4" {
                        p class="text-sm text-app-text-muted" {
                            (f.s("jam-intro", "Edit one project with up to 3 friends. MIDI and pattern tracks are shared; audio recordings stay on your device."))
                        }
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::StartJam, busy, html! { (f.s("jam-start", "Start a jam from this project")) }))
                        div class="surface-panel space-y-2 rounded-app p-4" {
                            p class="text-xs text-app-text-muted" { (f.s("jam-join-hint", "Or join with a room code. Your open project is saved to your library first.")) }
                            div class="flex gap-2" {
                                input aria-label=(f.s("field-jam-code", "Room code")) data-enter="#studio-join"
                                    class="h-10 w-full rounded-app-sm border border-app-border bg-app-bg px-3 font-mono uppercase text-app-text"
                                    maxlength="10" placeholder=(f.s("jam-code", "Room code")) value=(code) data-input=(act(&Msg::JamCode("$value".into())));
                                button type="button" id="studio-join" class={ (parts::BUTTON) " " (parts::DEFAULT) " " (parts::SM) }
                                    disabled[busy || code.trim().len() < 4] data-do=(act(&Msg::JoinJam)) { (f.s("jam-join", "Join")) }
                            }
                        }
                    }
                } @else {
                    div class="space-y-3" {
                        div class="flex items-center justify-between gap-2" {
                            span class="font-mono text-lg tracking-widest text-app-text" { (jam.code.as_deref().unwrap_or("")) }
                            (parts::button(parts::GHOST, parts::XS, &Msg::CopyCode, false, html! { (icon(icons::COPY, "size-3")) (f.s("jam-copy", "Copy")) }))
                        }
                        ul class="space-y-1 text-sm" {
                            @for p in &jam.peers {
                                li class="flex justify-between text-app-text" data-key=(p.user_id) {
                                    span { (p.name) }
                                    @if p.is_host { span class="text-xs text-app-text-dim" { (f.s("jam-host", "host")) } }
                                }
                            }
                        }
                        div {
                            p class="mb-1 text-xs font-medium text-app-text-muted" { (f.s("jam-tracks", "Track editors")) }
                            ul class="space-y-1 text-xs text-app-text-muted" {
                                @for track in self.app.store.tracks.iter().filter(|t| t.kind != TrackType::Audio) {
                                    li class="flex items-center justify-between" data-key=(track.id) {
                                        span { (track.name) }
                                        span class="flex items-center gap-1" {
                                            @if let Some(holder) = jam.locks.get(&track.id) {
                                                (icon(icons::LOCK, "h-3 w-3"))
                                                @if Some(holder) == jam.my_id.as_ref() { (f.s("jam-you", "you")) } @else { (name_of(holder)) }
                                            } @else {
                                                (f.s("jam-free", "free"))
                                            }
                                        }
                                    }
                                }
                            }
                            p class="mt-2 text-xs text-app-text-dim" { (f.s("jam-lock-hint", "Editing a track locks it for you until you pause for a few seconds.")) }
                        }
                        div class="flex gap-2" {
                            @if host {
                                (parts::button(parts::DEFAULT, parts::SM, &Msg::SaveSnapshot, false, html! { (icon(icons::SAVE, "size-4")) (f.s("jam-save", "Save snapshot")) }))
                            }
                            (parts::button(parts::GHOST, parts::SM, &Msg::LeaveJam, false, html! {
                                @if host { (f.s("jam-end", "End jam")) } @else { (f.s("jam-leave", "Leave")) }
                            }))
                        }
                    }
                }
            }
        };
        parts::dialog(title, Some(&Msg::ClosePanel), "max-w-md", body)
    }
}
