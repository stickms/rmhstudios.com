//! What every part reads, and how one asks something of another. Add a field or an [`Intent`] with a small edit.

use kit::{Cx, Start};

use super::Msg;
use super::settings::Settings;
use crate::engine::net::events::{LoadingSeat, ScoreReport};
use crate::engine::types::{Modifiers, RunStats};

/// What one part asks of the others. Each part's `intent` hears every one and takes what is its own.
#[derive(Clone, Debug)]
pub enum Intent {
    /// Play a song: `play` loads it, `menu` leaves the stage to it. A chart id, or the generated chart of the level.
    StartRun { song_id: String, chart_id: Option<String>, multiplayer: bool },
    /// Back to the menu from a run or its results.
    Menu,
    /// Open the settings.
    Settings,
    /// Open the calibration.
    Calibrate,
    /// Open the lobby screen, with a room's code where an invite named one.
    Versus(Option<String>),
    /// A lobby wants a song picked, or no longer does: the library's rows say ADD. `menu` shows the library.
    ChooseSong(bool),
    /// The library's answer to that, for `versus`: a song's id.
    SongChosen(String),
    /// A song's record was opened: `menu` shows it (a tablet's sheet).
    SongPicked(String),
    /// A phone asks for the whole record.
    ShowDetails,
    /// The record was closed where the pick goes with it.
    CloseDetails,
    /// The song whose leaderboard the record shows, for `boards`; none when the record is closed.
    ShowLeaderboard(Option<String>),
    /// The daily challenge was opened.
    ShowDaily,
    /// Setlists were opened.
    ShowSetlists,
    /// Back from the daily or the setlists to the library.
    Library,
    /// What the next `StartRun` is played with instead of the reader's own modifiers, for that run and its restarts.
    /// Their own are not touched.
    RunModifiers(RunModifiers),
    /// `play` asks it when a solo run that was being played ends, with what the daily and setlists file.
    RunOver { song_id: String, stats: Box<RunStats>, run_token: Option<String> },
    /// `play` asks it when a run could not be started.
    RunFailed,
    /// A match, between `versus` and `play`. `play` asks it when a multiplayer run is loaded (`slice:loaded`); it then
    /// waits for `MatchCountdown` and starts no countdown of its own.
    MatchLoaded,
    /// `play` asks it with a multiplayer run's score, every `SCORE_REPORT_INTERVAL_MS` and, `finished`, at its end.
    MatchScore { report: ScoreReport, finished: bool },
    /// From `versus`: who has loaded, for the loading screen.
    MatchLoading(Vec<LoadingSeat>),
    /// From `versus`: count down to this moment (server ms, against `cx.clock`), then start.
    MatchCountdown { starts_at: f64 },
    /// From `versus`: someone dropped; freeze the run (and drop a countdown under way).
    MatchPause,
    /// From `versus`: count down to this moment, then go on.
    MatchResume { resume_at: f64 },
    /// From `versus`: the room is back in the lobby, or this seat was removed. Put the run away.
    MatchOver,
}

/// The modifiers of a daily or a course run.
#[derive(Clone, Copy, Debug)]
pub enum RunModifiers {
    /// The daily's own.
    Exactly(Modifiers),
    /// The reader's, with the health gauge on: a course.
    Gauge,
}

pub struct Shared {
    pub user: Option<kit::cx::User>,
    pub has_hub: bool,
    /// What is set; one that changes it calls `settings.save(cx)`.
    pub settings: Settings,
    assets: kit::asset::Assets,
    /// The page's own path, for a link to it.
    pub path: String,
    intents: Vec<Intent>,
}

impl Shared {
    pub fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        Self {
            user: start.user.clone(),
            has_hub: start.has_hub(),
            settings: Settings::read(start, cx),
            assets: start.assets(),
            path: start.path().to_owned(),
            intents: Vec::new(),
        }
    }

    /// The address of a file of `public/`: `path` begins with `/`.
    pub fn asset(&self, path: &str) -> String {
        self.assets.of(path)
    }

    pub fn assets(&self) -> kit::asset::Assets {
        self.assets.clone()
    }

    pub fn ask(&mut self, intent: Intent) {
        self.intents.push(intent);
    }

    pub(super) fn next(&mut self) -> Option<Intent> {
        (!self.intents.is_empty()).then(|| self.intents.remove(0))
    }
}
