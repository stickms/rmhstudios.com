//! `/rmhmusic/songs/import`: `ImportScreen.tsx` and `useSheetImport.ts`. A picture or PDF of sheet music, each page read
//! on request and checked, the approved ones saved as one private song. The pages are drawn and cut into strips by the
//! library script (`device/files.rs`); the upload is never stored.

use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::{FIELD, file_field, instrument_name, sheet, web};
use crate::device::files::{Ask, Heard};
use crate::engine::score::schema::{MAX_MEASURES, ScoreDoc};
use crate::engine::songs::library::Instrument;
use crate::ui::shell::{PRIMARY, Page, SECONDARY, page, t};
use crate::ui::{Msg as App, Screen, Shared, env};

const IMPORT: &str = "/api/rmhmusic/songbook/import";
const SONGS: &str = "/api/rmhmusic/songbook";
const FILE: &str = "#rmm-import-file";
/// The box a read page's notation is drawn in.
const SCORE: &str = "[data-imp-score]";
/// What React says, in English for every reader.
pub(super) const UNOPENED: &str = "Couldn't open that file.";

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Quota(Answer),
    Instrument(String),
    /// A file was chosen.
    File,
    /// Read a page: with `again`, as a correction by the note typed under it.
    Read {
        index: usize,
        again: bool,
    },
    #[serde(skip)]
    Said {
        job: u32,
        index: usize,
        answer: Answer,
    },
    Note(usize, String),
    Approve(usize),
    Title(String),
    Composer(String),
    Save,
    #[serde(skip)]
    Saved(Answer),
    Measure,
}

fn msg(m: Msg) -> App {
    App::Import(m)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Quota {
    pub limit: Option<i64>,
    /// None when there is no limit.
    pub left: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Idle,
    Reading,
    Ready,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Limit,
    Unavailable,
    File,
}

#[derive(Default)]
struct Picture {
    strips: Vec<String>,
    preview: String,
}

#[derive(Default)]
struct One {
    status: Status,
    image: Option<Picture>,
    doc: Option<ScoreDoc>,
    warnings: Vec<String>,
    error: Option<Why>,
    approved: bool,
    note: String,
    /// The note a correction was asked with, held while its picture is made.
    sent: Option<String>,
}

#[derive(Default)]
pub struct Import {
    quota: Option<Quota>,
    instrument: Instrument,
    /// The file opened last: an answer about an earlier one is dropped.
    job: u32,
    pages: Vec<One>,
    file_error: Option<String>,
    title: String,
    composer: String,
    saving: bool,
    save_error: Option<String>,
    width: f64,
}

#[derive(Serialize)]
struct PageBody<'a> {
    strips: &'a [String],
    instrument: Instrument,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous: Option<&'a ScoreDoc>,
}

#[derive(Serialize)]
struct SongBody<'a> {
    title: &'a str,
    composer: &'a str,
    tags: [&'a str; 0],
    instrument: Instrument,
    score: &'a ScoreDoc,
    source: &'static str,
}

/// `mergePages.ts`: the first page's key, meter and tempo, all measures in page order.
pub fn merge<'a>(docs: impl IntoIterator<Item = &'a ScoreDoc>) -> Option<ScoreDoc> {
    let mut docs = docs.into_iter();
    let mut all = docs.next()?.clone();
    for doc in docs {
        all.measures.extend_from_slice(&doc.measures);
    }
    all.measures.truncate(MAX_MEASURES);
    Some(all)
}

impl Import {
    fn can_read(&self) -> bool {
        self.quota.and_then(|q| q.left).is_none_or(|left| left > 0)
    }

    fn ask_quota(cx: &mut Cx<App>) {
        cx.get(IMPORT, |answer| msg(Msg::Quota(answer)));
    }

    fn post(&mut self, index: usize, cx: &mut Cx<App>) {
        let (job, instrument) = (self.job, self.instrument);
        let Some(one) = self.pages.get_mut(index) else { return };
        let note = one.sent.clone();
        let Some(image) = &one.image else { return };
        let body = PageBody {
            strips: &image.strips,
            instrument,
            note: note.as_deref(),
            previous: note.as_ref().and(one.doc.as_ref()),
        };
        cx.send("POST", IMPORT, Some(&body), move |answer| msg(Msg::Said { job, index, answer }));
    }

    fn read(&mut self, index: usize, again: bool, cx: &mut Cx<App>) {
        if !self.can_read() {
            return;
        }
        let job = self.job;
        let Some(one) = self.pages.get_mut(index) else { return };
        let note = again.then(|| one.note.trim().to_owned());
        if one.status == Status::Reading || note.as_deref() == Some("") {
            return;
        }
        one.status = Status::Reading;
        one.error = None;
        one.sent = note;
        if one.image.is_some() {
            self.post(index, cx);
        } else {
            Ask::Page { job, index }.send(cx);
        }
    }

    fn failed(&mut self, index: usize, why: Why, cx: &mut Cx<App>) {
        let Some(one) = self.pages.get_mut(index) else { return };
        one.status = Status::Error;
        one.error = Some(why);
        Self::ask_quota(cx);
    }

    fn said(&mut self, index: usize, answer: Answer, cx: &mut Cx<App>) {
        #[derive(Deserialize)]
        struct Read {
            doc: ScoreDoc,
            warnings: Vec<String>,
            quota: Quota,
        }
        let status = answer.status;
        let Some(read) = answer.found::<Read>() else {
            let why = if status == 402 { Why::Limit } else { Why::Unavailable };
            return self.failed(index, why, cx);
        };
        self.quota = Some(read.quota);
        let Some(one) = self.pages.get_mut(index) else { return };
        one.status = Status::Ready;
        one.doc = Some(read.doc);
        one.warnings = read.warnings;
        one.approved = false;
    }

    fn save(&mut self, cx: &mut Cx<App>) {
        if self.saving {
            return;
        }
        let t = t();
        let title = self.title.trim();
        if title.is_empty() {
            self.save_error = Some(t.s("new-title-required", "Give the song a title.").to_owned());
            return;
        }
        let approved = self.pages.iter().filter(|p| p.approved).filter_map(|p| p.doc.as_ref());
        let Some(score) = merge(approved) else { return };
        self.saving = true;
        self.save_error = None;
        let body = SongBody {
            title,
            composer: self.composer.trim(),
            tags: [],
            instrument: self.instrument,
            score: &score,
            source: "image",
        };
        cx.send("POST", SONGS, Some(&body), |answer| msg(Msg::Saved(answer)));
    }

    fn measure(&mut self) {
        if let Some(width) = env::width(SCORE).filter(|w| *w > 0.0) {
            self.width = width;
        }
    }
}

fn limit_text() -> &'static str {
    t().s("imp-err-limit", "You've used this month's pages. They renew next month, or upgrade for more.")
}

fn why_text(why: Why) -> &'static str {
    let t = t();
    match why {
        Why::Limit => limit_text(),
        Why::File => t.s("imp-err-file", "That page couldn't be prepared. Try a clearer or smaller file."),
        Why::Unavailable => t.s("imp-err-unavailable", "Couldn't read that page. Try again, or try a clearer picture."),
    }
}

impl Screen for Import {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        Self::ask_quota(cx);
        web::on_resize("[data-imp-measure]");
    }

    fn files(&mut self, heard: Heard, cx: &mut Cx<App>) {
        let lost = || UNOPENED.to_owned();
        match heard {
            Heard::SheetOpened { job, count } if job == self.job => {
                self.pages = std::iter::repeat_with(One::default).take(count).collect();
            }
            Heard::SheetFailed { job, message } if job == self.job => {
                self.file_error = Some(message.unwrap_or_else(lost));
            }
            Heard::PageImage { job, index, strips, preview } if job == self.job => {
                if let Some(one) = self.pages.get_mut(index) {
                    one.image = Some(Picture { strips, preview });
                    self.post(index, cx);
                }
            }
            Heard::PageFailed { job, index, file } if job == self.job => {
                self.failed(index, if file { Why::File } else { Why::Unavailable }, cx);
            }
            Heard::Broken { ask: Ask::Sheet { job, .. } } if job == self.job => self.file_error = Some(lost()),
            Heard::Broken { ask: Ask::Page { job, index } } if job == self.job => {
                self.failed(index, Why::Unavailable, cx);
            }
            _ => {}
        }
    }

    fn update(&mut self, m: App, _: &mut Shared, cx: &mut Cx<App>) {
        let App::Import(m) = m else { return };
        match m {
            Msg::Quota(answer) => {
                if let Some(quota) = answer.found::<Quota>() {
                    self.quota = Some(quota);
                }
            }
            Msg::Instrument(v) => self.instrument = Instrument::parse(&v).unwrap_or_default(),
            Msg::File => {
                self.job += 1;
                self.pages.clear();
                self.file_error = None;
                Ask::Sheet { job: self.job, field: FILE.into() }.send(cx);
            }
            Msg::Read { index, again } => self.read(index, again, cx),
            Msg::Said { job, index, answer } => {
                if job == self.job {
                    self.said(index, answer, cx);
                    cx.later(0.0, msg(Msg::Measure));
                }
            }
            Msg::Note(index, note) => {
                if let Some(one) = self.pages.get_mut(index) {
                    one.note = note;
                }
            }
            Msg::Approve(index) => {
                if let Some(one) = self.pages.get_mut(index) {
                    one.approved = !one.approved;
                }
            }
            Msg::Title(v) => self.title = v,
            Msg::Composer(v) => self.composer = v,
            Msg::Save => self.save(cx),
            Msg::Saved(answer) => {
                #[derive(Deserialize)]
                struct Made {
                    id: String,
                }
                match answer.found::<Made>() {
                    Some(made) => cx.go(&format!("/rmhmusic/songs/{}/edit", made.id)),
                    None => {
                        self.saving = false;
                        let why = t().s("new-failed", "Couldn't make the song. Try again.");
                        self.save_error = Some(why.to_owned());
                    }
                }
            }
            Msg::Measure => self.measure(),
        }
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let label = "block space-y-1 text-sm font-medium text-app-text";
        let approved = self.pages.iter().filter(|p| p.approved).count();
        let body = html! {
            div class="rmm-measure space-y-4" {
                p class="text-sm leading-6 text-app-text-muted" {
                    (t.s("imp-intro", "Choose a photo, scan or PDF of one part. Each page is read for you to check; only the score you approve is saved, never the picture. Tab from a picture is a best guess, so check it."))
                }
                label class=(label) {
                    (t.s("new-field-instrument", "Instrument"))
                    select data-change=(act(&msg(Msg::Instrument("$value".into())))) class=(FIELD) {
                        @for i in Instrument::ALL {
                            option value=(i.name()) selected[self.instrument == i] { (instrument_name(i)) }
                        }
                    }
                }
                label class=(label) {
                    (t.s("imp-file", "PDF or picture"))
                    input id=(&FILE[1..]) type="file" accept="application/pdf,image/png,image/jpeg,image/webp"
                        data-change=(act(&msg(Msg::File))) class=(file_field());
                }
                p role="alert" data-key="file-error" class="min-h-6 text-sm text-app-danger" {
                    @if let Some(error) = &self.file_error { (error) }
                }
                @if let Some(quota) = self.quota {
                    p role="status" data-key="quota" class="text-sm text-app-text-muted" {
                        @match quota.left {
                            None => { (t.s("imp-unlimited", "No page limit for your account.")) }
                            Some(0) => { (limit_text()) }
                            Some(left) => {
                                (t.with("imp-left", "{{left}} of {{limit}} pages left this month.",
                                    &[("left", &left), ("limit", &quota.limit.unwrap_or(0))]))
                            }
                        }
                    }
                }
            }
            @for (i, one) in self.pages.iter().enumerate() {
                (self.card(i, one))
            }
            @if approved > 0 {
                form method="dialog" data-key="save" class="rmm-measure space-y-4 pt-4" {
                    label class=(label) {
                        (t.s("new-field-title", "Title"))
                        input value=(self.title) maxlength="120" required data-input=(act(&msg(Msg::Title("$value".into())))) class=(FIELD);
                    }
                    label class=(label) {
                        (t.s("new-field-composer", "Composer"))
                        input value=(self.composer) maxlength="120" data-input=(act(&msg(Msg::Composer("$value".into())))) class=(FIELD);
                    }
                    p role="alert" class="min-h-6 text-sm text-app-danger" {
                        @if let Some(error) = &self.save_error { (error) }
                    }
                    button type="submit" disabled[self.saving] data-do=(act(&msg(Msg::Save))) class=(PRIMARY) {
                        (t.count("imp-save", "Save the approved page and open the editor", "Save {{count}} approved pages and open the editor", approved as i64))
                    }
                }
            }
            button type="button" hidden data-imp-measure="" data-key="measure" data-do=(act(&msg(Msg::Measure))) {}
        };
        let back = Some(("/rmhmusic/songs", t.s("song-back", "All songs")));
        page(s, Page { back, wide: true, ..Page::titled(t.s("imp-title", "Import sheet music")) }, body)
    }
}

impl Import {
    fn card(&self, i: usize, one: &One) -> Html {
        let t = t();
        let n = i + 1;
        let name = t.with("imp-page", "Page {{n}}", &[("n", &n)]);
        let error = one.error.map(why_text).unwrap_or_default();
        let read = |again| act(&msg(Msg::Read { index: i, again }));
        let caption = "mb-1 text-xs font-medium text-app-text-muted";
        html! {
            section data-key={ "page-" (self.job) "-" (i) } aria-label=(name) class="space-y-3 border-t border-app-border pt-4" {
                h2 class="text-sm font-semibold text-app-text" { (name) }
                @if matches!(one.status, Status::Idle | Status::Error) {
                    div data-key="idle" class="space-y-2" {
                        button type="button" disabled[!self.can_read()] data-do=(read(false)) class=(SECONDARY) {
                            (t.s("imp-read", "Read this page"))
                        }
                        p role="alert" class="min-h-6 text-sm text-app-danger" { (error) }
                    }
                }
                @if one.status == Status::Reading {
                    p role="status" data-key="reading" class="text-sm text-app-text-muted" {
                        (t.s("imp-reading", "Reading the page…"))
                    }
                }
                @if let (Status::Ready, Some(doc), Some(image)) = (one.status, &one.doc, &one.image) {
                    div data-key="ready" class="space-y-3" {
                        div class="grid gap-4 lg:grid-cols-2" {
                            div {
                                p class=(caption) { (t.s("imp-original", "Your page")) }
                                img src=(image.preview) alt=(t.with("imp-original-alt", "Page {{n}} as you chose it", &[("n", &n)]))
                                    class="w-full rounded-app-sm border border-app-border bg-white";
                            }
                            div {
                                p class=(caption) { (t.s("imp-result", "What was read")) }
                                div class="rmm-sheet overflow-x-auto p-2" {
                                    div data-imp-score="" {
                                        (sheet::score(doc, self.width, None, &t.with("imp-result-alt", "The music read from page {{n}}", &[("n", &n)])))
                                    }
                                }
                            }
                        }
                        @if !one.warnings.is_empty() {
                            ul data-key="warnings" class="list-disc ps-5 text-sm text-app-text-muted" {
                                @for w in &one.warnings { li { (w) } }
                            }
                        }
                        div data-key="actions" class="flex flex-wrap items-end gap-3" {
                            button type="button" data-do=(act(&msg(Msg::Approve(i)))) class=(if one.approved { SECONDARY } else { PRIMARY }) {
                                @if one.approved { (t.s("imp-unapprove", "Approved (undo)")) }
                                @else { (t.s("imp-approve", "Approve this page")) }
                            }
                            label class="min-w-48 flex-1 space-y-1 text-sm font-medium text-app-text" {
                                (t.s("imp-note", "Something wrong? Say what"))
                                input value=(one.note) maxlength="300" data-input=(act(&msg(Msg::Note(i, "$value".into()))))
                                    placeholder=(t.s("imp-note-ph", "e.g. this is guitar tab, or bar 12 is wrong")) class=(FIELD);
                            }
                            button type="button" disabled[!self.can_read() || one.note.trim().is_empty()] data-do=(read(true)) class=(SECONDARY) {
                                (t.s("imp-change", "Read again"))
                            }
                        }
                        p role="alert" data-key="error" class="min-h-6 text-sm text-app-danger" { (error) }
                    }
                }
            }
        }
    }
}
