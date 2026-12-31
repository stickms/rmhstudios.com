//! What the daily puzzles keep, on this device and on the server (`lib/daily-puzzles/persistence.ts`,
//! `result-shapes.ts`, and the reading half of `lib/lights-out/persistence.ts`).
//!
//! The React pages and these share `localStorage`, so a store is kept as it was read: every entry stays the text it
//! was, and only the entry a run writes is new. Nothing a type here does not know is dropped.
//!
//! In a page: [`Store::load`] in `new`, [`Store::result`] to restore, and [`Store::finish`] when a run ends. A write
//! reads the device's store again first, so that another tab's runs stay; make one write in one message.

use std::fmt;

use kit::json::{self, Loose, Raw};
use kit::{Answer, Cx, Start};
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::modes::{GLOBESET, LIGHTS_OUT};
use crate::seed;

/// Where every mode's runs are.
pub const KEY: &str = "rmh-daily-puzzles";

// ── JSON as it stands ───────────────────────────────────────────────────────────────────────────────────────────────

/// An object: its names in their order, each value as written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj(pub Vec<(String, Raw)>);

impl Obj {
    pub fn read(text: &str) -> Option<Self> {
        json::read(text)
    }

    pub fn get(&self, name: &str) -> Option<&Raw> {
        self.0.iter().find(|(key, _)| key == name).map(|(_, value)| value)
    }

    /// A name that is there keeps its place.
    pub fn set(&mut self, name: &str, value: Raw) {
        match self.0.iter_mut().find(|(key, _)| key == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name.to_owned(), value)),
        }
    }

    pub fn text(&self) -> String {
        json::write(self).unwrap_or_default()
    }
}

impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Obj;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Obj, M::Error> {
                let mut out = Obj::default();
                while let Some((name, value)) = map.next_entry::<String, Raw>()? {
                    out.set(&name, value);
                }
                Ok(out)
            }
        }
        from.deserialize_map(Entries)
    }
}

impl Serialize for Obj {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// `typeof v === 'object' && v !== null && !Array.isArray(v)`, or nothing in it.
fn record(raw: &Raw) -> Obj {
    Obj::read(&raw.0).unwrap_or_default()
}

fn falsy(raw: &Raw) -> bool {
    matches!(raw.0.trim(), "null" | "false" | "0" | "-0" | "\"\"")
}

/// The array under a name, if it is one.
pub fn array(of: &Obj, name: &str) -> Option<Vec<Raw>> {
    json::read(&of.get(name)?.0)
}

/// The strings of an array; what else is in it is passed over.
pub fn strings(of: &Obj, name: &str) -> Vec<String> {
    array(of, name).unwrap_or_default().iter().filter_map(|x| json::read(&x.0)).collect()
}

pub fn numbers(of: &Obj, name: &str) -> Vec<f64> {
    array(of, name).unwrap_or_default().iter().filter_map(number).collect()
}

/// A value that is a number.
pub fn number(raw: &Raw) -> Option<f64> {
    json::read::<Loose>(&raw.0).and_then(|loose| loose.number)
}

pub fn finite(of: &Obj, name: &str) -> Option<f64> {
    of.get(name).and_then(number)
}

/// `v === true`.
pub fn truth(of: &Obj, name: &str) -> bool {
    of.get(name).is_some_and(|raw| raw.0.trim() == "true")
}

pub fn text_of(of: &Obj, name: &str) -> Option<String> {
    json::read(&of.get(name)?.0)
}

/// A value as `kit::json` writes it.
pub fn raw(value: &impl Serialize) -> Raw {
    Raw(json::write(value).unwrap_or_else(|| "null".to_owned()))
}

// ── One run ─────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PuzzleResult {
    pub puzzle_date: String,
    pub score: f64,
    pub time_seconds: Option<f64>,
    /// The mode's own shape ([`shapes`]), or `null`.
    pub result_json: Raw,
    pub completed_at: String,
}

impl PuzzleResult {
    /// A run that ends now.
    pub fn now<M>(cx: &Cx<M>, date: &str, score: f64, time_seconds: Option<f64>, result: &impl Serialize) -> Self {
        Self {
            puzzle_date: date.to_owned(),
            score,
            time_seconds,
            result_json: raw(result),
            completed_at: seed::iso(cx.clock),
        }
    }

    /// Whatever stands under a date: what is missing or of another kind reads as nothing.
    pub fn read(raw: &Raw) -> Self {
        let of = record(raw);
        Self {
            puzzle_date: text_of(&of, "puzzleDate").unwrap_or_default(),
            score: finite(&of, "score").unwrap_or(0.0),
            time_seconds: finite(&of, "timeSeconds"),
            result_json: of.get("resultJson").cloned().unwrap_or_else(|| Raw("null".to_owned())),
            completed_at: text_of(&of, "completedAt").unwrap_or_default(),
        }
    }
}

// ── The store ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// `rmh-daily-puzzles`: `{ version, results: { mode: { date: run } } }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Store(Obj);

impl Default for Store {
    fn default() -> Self {
        Self(Obj(vec![("version".into(), Raw("1".into())), ("results".into(), Raw("{}".into()))]))
    }
}

impl Store {
    /// A store that is none (`loadState`'s `validate`) reads as a new one.
    pub fn parse(text: Option<&str>) -> Self {
        let read = text.and_then(Obj::read).filter(|top| top.get("results").is_some_and(|r| !falsy(r)));
        read.map_or_else(Self::default, Self)
    }

    pub fn load(start: &Start) -> Self {
        Self::parse(start.read(KEY).as_deref())
    }

    /// The device's store as it is now. In a test the store held here is the device's.
    pub fn refresh(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            *self = Self::parse(kit::browser::kept(KEY).as_deref());
        }
    }

    pub fn text(&self) -> String {
        self.0.text()
    }

    /// `results[mode]`.
    fn mode(&self, mode: &str) -> Obj {
        let results = self.0.get("results").map(record).unwrap_or_default();
        results.get(mode).map(record).unwrap_or_default()
    }

    /// `getResult`.
    pub fn result(&self, mode: &str, date: &str) -> Option<PuzzleResult> {
        let of = self.mode(mode);
        of.get(date).filter(|raw| raw.0.trim() != "null").map(PuzzleResult::read)
    }

    /// `hasCompleted`.
    pub fn has(&self, mode: &str, date: &str) -> bool {
        self.result(mode, date).is_some()
    }

    /// `getCompletedDates`: every date of a mode with its run, in the store's order.
    pub fn completed(&self, mode: &str) -> Vec<(String, PuzzleResult)> {
        self.mode(mode).0.iter().map(|(date, raw)| (date.clone(), PuzzleResult::read(raw))).collect()
    }

    /// Puts runs under their dates. Where `results` or the mode's own entry is something else than an object, the
    /// TypeScript cannot write there and throws; nothing is written then.
    fn put(&mut self, mode: &str, entries: &[(String, Raw)]) -> bool {
        let Some(results) = self.0.get("results") else { return false };
        let Some(mut results) = Obj::read(&results.0) else { return false };
        let had = results.get(mode).filter(|raw| !falsy(raw)).cloned();
        let Some(mut of) = had.map_or_else(|| Some(Obj::default()), |raw| Obj::read(&raw.0)) else { return false };
        for (date, run) in entries {
            of.set(date, run.clone());
        }
        results.set(mode, Raw(of.text()));
        self.0.set("results", Raw(results.text()));
        true
    }

    /// `saveResult` for several runs of a mode at once.
    pub fn keep<M>(&mut self, cx: &mut Cx<M>, mode: &str, entries: &[(String, Raw)]) {
        self.refresh();
        if self.put(mode, entries) {
            cx.store(KEY, &self.text());
        }
    }

    /// `saveResult`.
    pub fn save<M>(&mut self, cx: &mut Cx<M>, mode: &str, date: &str, result: &PuzzleResult) {
        self.keep(cx, mode, &[(date.to_owned(), raw(result))]);
    }

    /// `saveResultWithSync`: kept here, and for a member sent to the server. `posted` hears the status: when
    /// [`worth_retry`] says so, send [`post`] the same body once more after [`RETRY_MS`].
    pub fn finish<M: 'static>(
        &mut self,
        cx: &mut Cx<M>,
        mode: &str,
        date: &str,
        result: &PuzzleResult,
        signed_in: bool,
        posted: impl FnOnce(u16, ScoreBody) -> M + 'static,
    ) {
        self.save(cx, mode, date, result);
        if signed_in {
            let body = score_body(mode, date, result);
            let again = body.clone();
            post(cx, &body, move |status| posted(status, again));
        }
    }

    /// `syncFromServer`, given what [`results_path`] answered: the server's runs go over this device's.
    pub fn sync<M>(&mut self, cx: &mut Cx<M>, mode: &str, answer: &Answer) {
        let entries = server_results(answer);
        if !entries.is_empty() {
            self.keep(cx, mode, &entries);
        }
    }
}

// ── The server ──────────────────────────────────────────────────────────────────────────────────────────────────────

pub const SCORE_PATH: &str = "/api/daily-puzzles/score";
pub const RETRY_MS: f64 = 4000.0;

/// The last 30 days of a mode's runs.
pub fn results_path(mode: &str) -> String {
    ["/api/daily-puzzles/results?gameMode=", mode].concat()
}

/// One day's run.
pub fn result_path(mode: &str, date: &str) -> String {
    ["/api/daily-puzzles/results?gameMode=", mode, "&date=", date].concat()
}

/// `fetchResultsFromServer`: nothing when the server did not say.
pub fn server_results(answer: &Answer) -> Vec<(String, Raw)> {
    let body = if answer.ok() { Obj::read(&answer.text) } else { None };
    body.and_then(|body| body.get("results").and_then(|r| Obj::read(&r.0))).map_or_else(Vec::new, |o| o.0)
}

/// `fetchResultFromServer`: the run as the server wrote it, to hand to [`Store::keep`], and as read.
pub fn server_result(answer: &Answer) -> Option<(Raw, PuzzleResult)> {
    let body = if answer.ok() { Obj::read(&answer.text) } else { None };
    let raw = body?.get("result")?.clone();
    if raw.0.trim() == "null" {
        return None;
    }
    let read = PuzzleResult::read(&raw);
    Some((raw, read))
}

/// What `POST /api/daily-puzzles/score` takes, in the TypeScript's order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreBody {
    pub game_mode: String,
    pub date_key: String,
    pub result_json: Raw,
    pub time_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint_used: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dnf: Option<bool>,
}

pub fn score_body(mode: &str, date: &str, result: &PuzzleResult) -> ScoreBody {
    let mut body = ScoreBody {
        game_mode: mode.to_owned(),
        date_key: date.to_owned(),
        result_json: result.result_json.clone(),
        time_seconds: result.time_seconds,
        score: None,
        moves: None,
        hint_used: None,
        dnf: None,
    };
    if mode == LIGHTS_OUT {
        let shape = shapes::LightsOut::read(&result.result_json);
        body.moves = Some(shape.moves.unwrap_or(result.score));
        body.hint_used = Some(shape.hint_used);
        body.dnf = Some(shape.dnf);
    } else {
        body.score = Some(result.score);
        // GlobeSet's `dnf` is "the auto-solver was used": the run is stored but is not a solve.
        if mode == GLOBESET {
            body.dnf = Some(shapes::GlobeSet::read(&result.result_json).solver_used);
        }
    }
    body
}

/// Sends a score. It is kept alive if the page is left.
pub fn post<M: 'static>(cx: &mut Cx<M>, body: &ScoreBody, then: impl FnOnce(u16) -> M + 'static) {
    cx.send("POST", SCORE_PATH, Some(body), move |answer| then(answer.status));
}

/// Only a server that failed, or did not answer, is worth another try; a refusal is final.
pub fn worth_retry(status: u16) -> bool {
    status == 0 || status >= 500
}

// ── What each mode stores (`result-shapes.ts`) ──────────────────────────────────────────────────────────────────────

/// Readers that never trust what is stored: a well-formed result with safe defaults, and `has` for whether there is
/// anything to show again.
pub mod shapes {
    use super::{Deserialize, Obj, Raw, Serialize, array, finite, numbers, record, strings, text_of, truth};

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct Alibi {
        pub guesses: Vec<String>,
        pub solved: bool,
        pub failed: bool,
    }

    impl Alibi {
        pub fn has(raw: &Raw) -> bool {
            array(&record(raw), "guesses").is_some()
        }
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            Self { guesses: strings(&r, "guesses"), solved: truth(&r, "solved"), failed: truth(&r, "failed") }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Chainlink {
        pub chain: Vec<String>,
        pub completed: bool,
        pub gave_up: bool,
    }

    impl Chainlink {
        pub fn has(raw: &Raw) -> bool {
            array(&record(raw), "chain").is_some()
        }
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            let mut chain = strings(&r, "chain");
            if chain.is_empty() {
                chain.push(String::new());
            }
            Self { chain, completed: truth(&r, "completed"), gave_up: truth(&r, "gaveUp") }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Outcast {
        pub correct_rounds: Vec<bool>,
        pub selected_names: Vec<String>,
    }

    impl Outcast {
        pub fn has(raw: &Raw) -> bool {
            array(&record(raw), "correctRounds").is_some()
        }
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            let rounds = array(&r, "correctRounds").unwrap_or_default();
            Self {
                correct_rounds: rounds.iter().map(|x| x.0.trim() == "true").collect(),
                selected_names: strings(&r, "selectedNames"),
            }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SpectrumItem {
        pub name: String,
        pub player_rank: f64,
        pub true_rank: f64,
        pub score: f64,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Spectrum {
        pub accuracy: f64,
        pub points: f64,
        pub item_scores: Vec<SpectrumItem>,
    }

    impl Spectrum {
        pub fn has(raw: &Raw) -> bool {
            let items = array(&record(raw), "itemScores").unwrap_or_default();
            items.iter().any(|s| text_of(&record(s), "name").is_some())
        }
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            let item_scores: Vec<SpectrumItem> = array(&r, "itemScores")
                .unwrap_or_default()
                .iter()
                .filter_map(|s| {
                    let s = record(s);
                    Some(SpectrumItem {
                        name: text_of(&s, "name")?,
                        player_rank: finite(&s, "playerRank").unwrap_or(0.0),
                        true_rank: finite(&s, "trueRank").unwrap_or(0.0),
                        score: finite(&s, "score").unwrap_or(0.0),
                    })
                })
                .collect();
            let accuracy =
                finite(&r, "accuracy").unwrap_or_else(|| item_scores.iter().fold(0.0, |sum, s| sum + s.score));
            Self { accuracy, points: finite(&r, "points").unwrap_or(0.0), item_scores }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Impostor {
        pub found_fakes: Vec<String>,
        pub guess_number: u8,
        pub confirmed_real: Vec<f64>,
    }

    impl Impostor {
        pub fn has(raw: &Raw) -> bool {
            array(&record(raw), "foundFakes").is_some()
        }
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            Self {
                found_fakes: strings(&r, "foundFakes"),
                guess_number: if finite(&r, "guessNumber") == Some(1.0) { 1 } else { 2 },
                confirmed_real: numbers(&r, "confirmedReal"),
            }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct LightsOut {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub moves: Option<f64>,
        pub dnf: bool,
        pub hint_used: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub optimal_moves: Option<f64>,
    }

    impl LightsOut {
        pub fn read(raw: &Raw) -> Self {
            let r = record(raw);
            Self {
                moves: finite(&r, "moves"),
                dnf: truth(&r, "dnf"),
                hint_used: truth(&r, "hintUsed"),
                optimal_moves: finite(&r, "optimalMoves"),
            }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct GlobeSet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sizes: Option<Vec<f64>>,
        pub misses: f64,
        pub hints: f64,
        pub solver_used: bool,
        /// GlobeSet's page writes `null` here when the solver was not used: give the writer a shape of its own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub solver_from: Option<f64>,
    }

    impl GlobeSet {
        pub fn read(raw: &Raw) -> Self {
            let r: Obj = record(raw);
            Self {
                sizes: array(&r, "sizes").map(|_| numbers(&r, "sizes")),
                misses: finite(&r, "misses").unwrap_or(0.0),
                hints: finite(&r, "hints").unwrap_or(0.0),
                solver_used: truth(&r, "solverUsed"),
                solver_from: finite(&r, "solverFrom"),
            }
        }
    }
}

// ── A half-played Outcast (`OutcastGame.tsx`) ───────────────────────────────────────────────────────────────────────

pub fn outcast_progress_key(date: &str) -> String {
    ["rmh-outcast-progress:", date].concat()
}

/// The rounds answered so far: one to five, a name for each. Write them with `cx.store_json`, and `cx.forget` the key
/// when the fifth is done.
pub fn outcast_progress(start: &Start, date: &str) -> Option<shapes::Outcast> {
    let of = Obj::read(&start.read(&outcast_progress_key(date))?)?;
    let (rounds, names) = (array(&of, "correctRounds")?, array(&of, "selectedNames")?);
    let fits = !rounds.is_empty() && rounds.len() <= 5 && rounds.len() == names.len();
    fits.then(|| shapes::Outcast::read(&Raw(of.text())))
}

// ── Lights Out's own stores (read here for the hub and the statistics) ──────────────────────────────────────────────

pub const LIGHTS_OUT_SAVE_KEY: &str = "rmh-daily-puzzle";
pub const LIGHTS_OUT_HISTORY_KEY: &str = "rmh-puzzle-history";

/// A day of Lights Out, from the save or from the history.
#[derive(Clone, Debug, PartialEq)]
pub struct LightsOutDay {
    pub date_key: String,
    pub moves: Option<f64>,
    pub dnf: bool,
}

fn lights_out_day(raw: &Raw) -> Option<LightsOutDay> {
    let of = Obj::read(&raw.0)?;
    let dnf = of.get("dnf").is_some_and(|d| !falsy(d));
    Some(LightsOutDay { date_key: text_of(&of, "dateKey")?, moves: finite(&of, "moves"), dnf })
}

/// `loadSave`: the board of `date`, if the save is of that day.
pub fn lights_out_save(start: &Start, date: &str) -> Option<LightsOutDay> {
    lights_out_save_in(start.read(LIGHTS_OUT_SAVE_KEY), date)
}

/// The same, of what stands under [`LIGHTS_OUT_SAVE_KEY`].
pub fn lights_out_save_in(kept: Option<String>, date: &str) -> Option<LightsOutDay> {
    lights_out_day(&Raw(kept?)).filter(|day| day.date_key == date)
}

/// `loadHistory`, most recent first.
pub fn lights_out_history(start: &Start) -> Vec<LightsOutDay> {
    lights_out_history_in(start.read(LIGHTS_OUT_HISTORY_KEY))
}

/// The same, of what stands under [`LIGHTS_OUT_HISTORY_KEY`].
pub fn lights_out_history_in(kept: Option<String>) -> Vec<LightsOutDay> {
    let all: Vec<Raw> = kept.and_then(|text| json::read(&text)).unwrap_or_default();
    all.iter().filter_map(lights_out_day).collect()
}
