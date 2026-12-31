//! What the engine says to the member, with the TypeScript's keys and English (`history-labels.ts`, the toasts of
//! `useProjectSession`, `useRecording`'s shell and the jam client).

use kit::use_t;

use super::history::Label;
use super::project::MAX_CLOUD_PROJECTS;

/// The name of a history step ("Move clip").
pub fn step_name(label: Label) -> &'static str {
    let edit = |key, english| use_t("studio-editing").s(key, english);
    match label {
        Label::AddTrack => edit("step-add-track", "Add track"),
        Label::DeleteTrack => edit("step-delete-track", "Delete track"),
        Label::EditTrack => edit("step-edit-track", "Edit track"),
        Label::ReorderTracks => edit("step-reorder-tracks", "Reorder tracks"),
        Label::AddClip => edit("step-add-clip", "Add clip"),
        Label::DeleteClip => edit("step-delete-clip", "Delete clip"),
        Label::MoveClip => edit("step-move-clip", "Move clip"),
        Label::EditClip => edit("step-edit-clip", "Edit clip"),
        Label::EditNotes => edit("step-edit-notes", "Edit notes"),
        Label::AddPattern => edit("step-add-pattern", "Add pattern"),
        Label::DeletePattern => edit("step-delete-pattern", "Delete pattern"),
        Label::EditPattern => edit("step-edit-pattern", "Edit pattern"),
        Label::MasterVolume => edit("step-master-volume", "Change master volume"),
        Label::TrackVolume => edit("step-track-volume", "Change track volume"),
        Label::TrackPan => edit("step-track-pan", "Change track pan"),
        Label::TrackMute => edit("step-track-mute", "Mute track"),
        Label::TrackSolo => edit("step-track-solo", "Solo track"),
        Label::TrackArm => edit("step-track-arm", "Arm track"),
        Label::Tempo => edit("step-tempo", "Change tempo"),
        Label::TimeSignature => edit("step-time-signature", "Change time signature"),
        Label::Paste => edit("step-paste", "Paste"),
        Label::Cut => edit("step-cut", "Cut"),
        Label::DeleteSelection => edit("step-delete-selection", "Delete"),
        Label::Duplicate => edit("step-duplicate", "Duplicate"),
        Label::Transpose => edit("step-transpose", "Transpose notes"),
        Label::ShiftNotes => edit("step-shift-notes", "Shift notes"),
        Label::ImportMidi => use_t("studio-export").s("step-import-midi", "Import MIDI"),
        Label::RecordTake => use_t("studio-record").s("step-record-take", "Record take"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Info,
    Warning,
    Error,
}

/// A toast the screen shows (`App::notices`; take them after each update).
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    NoArmedTrack,
    LoopOn,
    EngineFailed,
    EmptyTake,
    TakeSaved,
    SaveFailed,
    SavedAccount,
    SavedAs(String),
    LimitReached,
    TooLarge,
    IdTaken,
    SaveAccountFailed,
    MissingSamples(usize),
    OpenMissing,
    OpenFailed,
    OpenAccountFailed,
    RestoreMissing,
    RestoreFailed,
    Restored,
    CopyFailed,
    DeleteFailed,
    SharedOpened,
    JamEnded,
    JamLost,
    /// The hub's own words, or who holds the track.
    JamRefused(String),
}

impl Notice {
    pub fn tone(&self) -> Tone {
        match self {
            Self::SavedAccount | Self::SavedAs(_) | Self::Restored | Self::TakeSaved | Self::SharedOpened => {
                Tone::Success
            }
            Self::EmptyTake | Self::JamEnded => Tone::Info,
            Self::MissingSamples(_) => Tone::Warning,
            _ => Tone::Error,
        }
    }

    pub fn text(&self) -> String {
        let p = use_t("studio-projects");
        let h = use_t("studio-history");
        let r = use_t("studio-record");
        match self {
            Self::NoArmedTrack => r.s("record-needs-arm", "Arm a MIDI track to record").into(),
            Self::LoopOn => r.s("record-needs-loop-off", "Turn off the loop to record").into(),
            Self::EngineFailed => {
                r.s("engine-failed", "The audio engine could not start. Nothing was recorded.").into()
            }
            Self::EmptyTake => r.s("empty-take", "No notes were played, so no clip was made.").into(),
            Self::TakeSaved => r.s("take-saved", "Take recorded. Undo removes it.").into(),
            Self::SaveFailed => p.s("save-failed", "Could not save this project on this device.").into(),
            Self::SavedAccount => p.s("saved-account", "Saved to your account.").into(),
            Self::SavedAs(name) => p.with("saved-as", "Saved as {{name}}.", &[("name", name)]).into_owned(),
            Self::LimitReached => p
                .with(
                    "limit-reached",
                    "You can keep {{max}} projects on your account. Delete one to save this.",
                    &[("max", &MAX_CLOUD_PROJECTS)],
                )
                .into_owned(),
            Self::TooLarge => p
                .s("too-large", "This project is too large for your account. Remove audio or clips and try again.")
                .into(),
            Self::IdTaken => {
                p.s("id-taken", "This project cannot be saved to your account. Use Save as to make a copy.").into()
            }
            Self::SaveAccountFailed => p.s("save-account-failed", "Could not save to your account.").into(),
            Self::MissingSamples(n) => p
                .count(
                    "missing-samples",
                    "{{count}} sample is not on this device. Its clips stay silent.",
                    "{{count}} samples are not on this device. Their clips stay silent.",
                    *n as i64,
                )
                .into_owned(),
            Self::OpenMissing => p.s("open-missing", "That project is no longer on this device.").into(),
            Self::OpenFailed => p.s("open-failed", "Could not open that project.").into(),
            Self::OpenAccountFailed => {
                p.s("open-account-failed", "Could not open that project from your account.").into()
            }
            Self::RestoreMissing => h.s("restore-missing", "That version is no longer available.").into(),
            Self::RestoreFailed => h.s("restore-failed", "Could not restore that version.").into(),
            Self::Restored => h.s("restored", "Version restored as a new save.").into(),
            Self::CopyFailed => h.s("copy-failed", "Could not open that version.").into(),
            Self::DeleteFailed => p.s("delete-failed", "Could not delete that project.").into(),
            Self::SharedOpened => {
                use_t("studio-share").s("opened", "Opened a copy. Your changes stay on your copy.").into()
            }
            Self::JamEnded => "The jam ended because the host left. Your copy stays open.".into(),
            Self::JamLost => "Jam connection lost. Rejoin with the room code.".into(),
            Self::JamRefused(reason) => reason.clone(),
        }
    }
}
