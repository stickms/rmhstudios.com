//! The library script of the import and transcribe screens (`js/files.ts`): pdf.js, the canvas, Basic Pitch and Demucs.
//! It is loaded when a screen first asks. A command goes out as the device's others do and what comes back is an event
//! of its own. A `job` numbers one opening or one run: what answers an older one is dropped by the screen.

use serde::{Deserialize, Serialize};

use kit::{Cx, Live};

use crate::engine::score::schema::ScoreDoc;
use crate::engine::songs::library::Instrument;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    /// Whether this device and the server can separate instruments.
    Demucs,
    /// Stops the run of `Notes`.
    Cancel,
    /// The file the field has, as sheet music.
    Sheet { job: u32, field: String },
    /// One page of it, cut into strips.
    Page { job: u32, index: usize },
    /// The file the field has, as a recording.
    Audio { job: u32, field: String },
    Notes {
        job: u32,
        start: f64,
        length: u32,
        /// The instrument to pull out of the mix first: `other`, `vocals` or `bass`.
        stem: Option<String>,
    },
    /// The score the found notes make. `bpm` is what the member typed.
    Draft { bpm: Option<f64>, beats: u32, instrument: Instrument },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Download,
    Separate,
    #[default]
    Notes,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Heard {
    Demucs {
        available: bool,
    },
    SheetOpened {
        job: u32,
        count: usize,
    },
    /// `message` is the library's own sentence, when it has one.
    SheetFailed {
        job: u32,
        message: Option<String>,
    },
    PageImage {
        job: u32,
        index: usize,
        strips: Vec<String>,
        preview: String,
    },
    PageFailed {
        job: u32,
        index: usize,
        file: bool,
    },
    AudioOpened {
        job: u32,
        duration: f64,
    },
    AudioFailed {
        job: u32,
        message: Option<String>,
    },
    Stage {
        job: u32,
        stage: Stage,
    },
    Progress {
        job: u32,
        fraction: f64,
    },
    Found {
        job: u32,
        count: usize,
    },
    Stopped {
        job: u32,
        cancelled: bool,
        separating: bool,
    },
    Drafted {
        doc: ScoreDoc,
        bpm: f64,
        heard: Option<f64>,
    },
    /// The script did not load.
    Broken {
        ask: Ask,
    },
}

impl Ask {
    pub fn send<M>(&self, cx: &mut Cx<M>) {
        cx.command("files", self);
    }

    /// Back from what `Stage::commands` holds, in a test.
    pub fn of((name, data): &(String, String)) -> Option<Self> {
        if name == "files" { kit::json::read(data) } else { None }
    }
}

impl Heard {
    pub fn of(live: &Live) -> Option<Self> {
        match live {
            Live::Event(name, data) if name == "files" => kit::json::read(data),
            _ => None,
        }
    }

    /// As the script says it, for `Stage::device` in a test.
    pub fn live(&self) -> Live {
        Live::Event("files".to_owned(), kit::json::write(self).unwrap_or_default())
    }
}
