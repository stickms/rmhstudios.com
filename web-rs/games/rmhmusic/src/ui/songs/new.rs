//! `/rmhmusic/songs/new`: `SongMetaForm.tsx`.

use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::{FIELD, instrument_name, web};
use crate::engine::score::blank::blank_score;
use crate::engine::score::musicxml::parse_music_xml;
use crate::engine::score::schema::ScoreDoc;
use crate::engine::songs::library::Instrument;
use crate::ui::shell::{PRIMARY, Page, page, t};
use crate::ui::{Msg as App, Screen, Shared};

const SONGS: &str = "/api/rmhmusic/songbook";

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Title(String),
    Composer(String),
    Instrument(String),
    Tags(String),
    /// A file was chosen.
    File,
    /// Its text has arrived.
    Read,
    Create,
    #[serde(skip)]
    Created(Answer),
}

fn msg(m: Msg) -> App {
    App::NewSong(m)
}

#[derive(Default)]
pub struct New {
    title: String,
    composer: String,
    instrument: Instrument,
    tags: String,
    imported: Option<ScoreDoc>,
    notes: Vec<String>,
    busy: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Body<'a> {
    title: &'a str,
    composer: &'a str,
    instrument: Instrument,
    tags: Vec<&'a str>,
    score: &'a ScoreDoc,
    source: &'static str,
}

impl New {
    /// A file's text: the score in it, or why there is none.
    pub fn import(&mut self, text: Option<&str>) {
        self.imported = None;
        self.notes.clear();
        // `File.text()` leaves a byte order mark out.
        match text.map(|x| parse_music_xml(x.strip_prefix('\u{feff}').unwrap_or(x))) {
            Some(Ok(parsed)) => {
                self.imported = Some(parsed.doc);
                self.notes = parsed.warnings;
                self.error = None;
            }
            Some(Err(why)) => self.error = Some(why.to_owned()),
            None => self.error = Some(t().s("new-import-failed", "Couldn't read that file.").to_owned()),
        }
    }

    fn create(&mut self, cx: &mut Cx<App>) {
        if self.busy {
            return;
        }
        let title = self.title.trim();
        if title.is_empty() {
            self.error = Some(t().s("new-title-required", "Give the song a title.").to_owned());
            return;
        }
        self.busy = true;
        self.error = None;
        let blank;
        let score = match &self.imported {
            Some(score) => score,
            None => {
                blank = blank_score(self.instrument);
                &blank
            }
        };
        let body = Body {
            title,
            composer: self.composer.trim(),
            instrument: self.instrument,
            tags: self.tags.split(',').map(str::trim).filter(|s| !s.is_empty()).take(8).collect(),
            score,
            source: "editor",
        };
        cx.send("POST", SONGS, Some(&body), |answer| msg(Msg::Created(answer)));
    }
}

impl Screen for New {
    fn update(&mut self, m: App, _: &mut Shared, cx: &mut Cx<App>) {
        let App::NewSong(m) = m else { return };
        match m {
            Msg::Title(v) => self.title = v,
            Msg::Composer(v) => self.composer = v,
            Msg::Instrument(v) => self.instrument = Instrument::parse(&v).unwrap_or_default(),
            Msg::Tags(v) => self.tags = v,
            Msg::File => {
                self.imported = None;
                self.notes.clear();
                web::read_file("#rmm-new-file", "[data-file-read]");
            }
            Msg::Read => {
                if let Some(text) = web::file_read() {
                    self.import(text.as_deref());
                }
            }
            Msg::Create => self.create(cx),
            Msg::Created(answer) => {
                #[derive(Deserialize)]
                struct Made {
                    id: String,
                }
                let status = answer.status;
                match answer.found::<Made>() {
                    Some(made) => cx.go(&format!("/rmhmusic/songs/{}/edit", made.id)),
                    None => {
                        let t = t();
                        self.busy = false;
                        let why = if status == 413 {
                            t.s("new-quota", "You've reached your song limit. Delete a song or upgrade to add more.")
                        } else {
                            t.s("new-failed", "Couldn't make the song. Try again.")
                        };
                        self.error = Some(why.to_owned());
                    }
                }
            }
        }
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let file_field = [
            &FIELD.replace(" px-3", ""),
            " file:mr-3 file:cursor-pointer file:rounded-app-sm file:border-0 file:bg-app-accent file:h-7 file:px-3 file:text-sm file:font-medium file:text-app-accent-fg p-1.5",
        ]
        .concat();
        let label = "block space-y-1 text-sm font-medium text-app-text";
        let body = html! {
            // `method="dialog"` outside a `<dialog>` sends nothing: Enter in a field presses the button.
            form method="dialog" class="rmm-measure space-y-4" {
                label class=(label) {
                    (t.s("new-field-title", "Title"))
                    input value=(self.title) maxlength="120" required data-input=(act(&msg(Msg::Title("$value".into())))) class=(FIELD);
                }
                label class=(label) {
                    (t.s("new-field-composer", "Composer"))
                    input value=(self.composer) maxlength="120" data-input=(act(&msg(Msg::Composer("$value".into())))) class=(FIELD);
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
                    (t.s("new-field-tags", "Tags (separated by commas)"))
                    input value=(self.tags) data-input=(act(&msg(Msg::Tags("$value".into())))) class=(FIELD);
                }
                label class=(label) {
                    (t.s("new-import", "Start from a MusicXML file (optional)"))
                    input id="rmm-new-file" type="file" accept=".xml,.musicxml,application/xml,text/xml"
                        data-change=(act(&msg(Msg::File))) class=(file_field);
                }
                @if let Some(doc) = &self.imported {
                    p role="status" data-key="imported" class="text-sm text-app-text-muted" {
                        (t.count("new-imported", "Imported {{count}} measures. You can edit them next.", "Imported {{count}} measures. You can edit them next.", doc.measures.len() as i64))
                        " " (self.notes.join(" "))
                    }
                }
                p role="alert" data-key="error" class="min-h-6 text-sm text-app-danger" {
                    @if let Some(error) = &self.error { (error) }
                }
                button type="submit" data-key="create" disabled[self.busy] data-do=(act(&msg(Msg::Create))) class=(PRIMARY) {
                    (t.s("new-create", "Create song"))
                }
            }
            button type="button" hidden data-file-read="" data-key="file-read" data-do=(act(&msg(Msg::Read))) {}
        };
        let back = Some(("/rmhmusic/songs", t.s("song-back", "All songs")));
        page(s, Page { back, ..Page::titled(t.s("new-title", "New song")) }, body)
    }
}
