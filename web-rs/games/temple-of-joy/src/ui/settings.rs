//! Settings (`panels/SettingsPanel.tsx`): sound, look, play, and the save.

use kit::js::round;
use kit::{Html, T, act, html};

use super::Msg;
use super::parts::{Button, section};
use crate::engine::numbers::{fmt, format_duration};
use crate::engine::save::AUTOSAVE_INTERVAL_MS;
use crate::engine::{Action, State};

/// What the panel remembers while it is open (`SaveTools`).
#[derive(Default)]
pub struct Tools {
    /// How the last thing done to the save went.
    pub status: Option<Told>,
    pub pasting: bool,
    pub pasted: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Saved,
    SaveFailed,
    Copied,
    CopyRefused,
    Downloaded,
    DownloadFailed,
    Loaded,
    NotASave,
    TooBig,
}

impl Told {
    fn words(self, t: &T) -> &'static str {
        match self {
            Self::Saved => t.s("save-done", "Saved."),
            Self::SaveFailed => t.s("save-failed", "Could not reach the server."),
            Self::Copied => t.s("export-done", "Copied to the clipboard."),
            Self::CopyRefused => t.s("export-failed", "Clipboard refused."),
            Self::Downloaded => t.s("download-done", "Save file downloaded."),
            Self::DownloadFailed => t.s("download-failed", "Could not make a file."),
            Self::Loaded => t.s("import-done", "Loaded."),
            Self::NotASave => t.s("import-failed", "That is not a save."),
            Self::TooBig => t.s("import-too-big", "That file is too large to be a save."),
        }
    }
}

fn setting(name: &str, note: &str, control: Html) -> Html {
    html! {
        div class="toj-setting" {
            span class="toj-setting-label" {
                span class="toj-setting-name" { (name) }
                span class="toj-setting-note" { (note) }
            }
            span class="toj-setting-control" { (control) }
        }
    }
}

/// `components/ui/switch.tsx`, in the temple's gold.
fn switch(label: &str, on: bool, action: Action) -> Html {
    let track = if on { "background:var(--toj-gold)" } else { "background:var(--toj-rule-strong)" };
    let thumb = [
        "relative block h-5 w-11 shrink-0 cursor-pointer rounded-full transition-[background-color] ",
        "after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']",
    ]
    .concat();
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" aria-checked=(if on { "true" } else { "false" }) data-slot="switch"
                class=(thumb) style=(track) aria-label=(label) data-do=(act(&Msg::Do(action))) {
                span aria-hidden="true" style="background:var(--toj-surface)" class={
                    "absolute top-0.5 start-0.5 block size-4 rounded-full shadow-sm transition-[translate] motion-reduce:transition-none "
                    (if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" })
                } {}
            }
        }
    }
}

/// `TempleSlider`. `settled` is sent when the handle is let go.
fn slider(label: &str, value: f64, input: Msg, settled: Option<Msg>) -> Html {
    let shown = round(value * 100.0);
    html! {
        input type="range" class="toj-slider" min="0" max="100" step="5" value=(shown) aria-label=(label)
            data-input=(act(&input)) data-change=[settled.map(|msg| act(&msg))];
        span class="toj-slider-value" { (shown) "%" }
    }
}

fn button(variant: &'static str, words: &str, msg: Msg) -> Html {
    Button::new(variant, act(&msg)).small().draw(html! { (words) })
}

pub fn view(state: &State, tools: &Tools, t: &T, signed_in: bool, now: f64) -> Html {
    let seconds = i64::from(AUTOSAVE_INTERVAL_MS / 1000);
    let save_note = t
        .count(
            "save-note",
            "The temple saves itself every {{seconds}} second, again shortly after you stop playing, and again the moment the tab is closed or backgrounded. You should never need the button below.",
            "The temple saves itself every {{seconds}} seconds, again shortly after you stop playing, and again the moment the tab is closed or backgrounded. You should never need the button below.",
            seconds,
        )
        .replace("{{seconds}}", &seconds.to_string());
    let since = ((now - state.last_saved) / 1000.0).max(0.0);
    let last = if since < 5.0 {
        t.s("save-just-now", "just now").to_owned()
    } else {
        t.with("save-ago", "{{time}} ago", &[("time", &format_duration(since))]).into_owned()
    };
    let where_ = if signed_in {
        t.s("save-where", "To your account, and to this browser as a fallback.")
    } else {
        t.s("save-where-guest", "To this browser only.")
    };
    let lifetime = fmt(state.lifetime_joy, &state.number_format);
    let vespers = state.theme == "vespers";
    let scientific = state.number_format == "scientific";
    let sound = t.s("setting-sound", "Sound");
    let music = t.s("setting-music", "Music");
    let sfx = t.s("setting-sfx", "Effects");
    let theme = t.s("setting-theme", "Vespers");
    let flourish = t.s("setting-flourish", "Reduced flourish");
    let notation = t.s("setting-scientific", "Scientific notation");
    let steward = t.s("setting-steward", "The Steward");
    let confirm = t.s("setting-confirm", "Ask before ascending");
    html! {
        (setting(
            t.s("setting-main-menu", "Main menu"),
            t.s("setting-main-menu-note", "Saves, then returns to the title screen. Your temple is waiting when you come back."),
            button("plain", t.s("main-menu", "Main menu"), Msg::MainMenu),
        ))
        (section(t.s("section-sound", "Sound")))
        (setting(sound, t.s("setting-sound-note", "The soundtrack, the bells, and every chime below."),
            switch(sound, state.sound_enabled, Action::SetSoundEnabled(!state.sound_enabled))))
        (setting(music, t.s("setting-music-note", "The temple soundtrack. Set to zero to stop it."),
            slider(music, state.music_volume, Msg::Music("$value".into()), None)))
        (setting(sfx, t.s("setting-sfx-note", "Offerings, purchases, halos, harvests. Move the slider to hear it."),
            slider(sfx, state.sfx_volume, Msg::Sfx("$value".into()), Some(Msg::Tick))))
        (section(t.s("section-look", "Look")))
        (setting(theme, t.s("setting-theme-note", "The same temple, after sunset."),
            switch(theme, vespers, Action::SetTheme(if vespers { "dawn" } else { "vespers" }.into()))))
        (setting(flourish, t.s("setting-flourish-note", "Stops the drifting motes, the breathing light and the looping pulses. Everything you need to see still moves."),
            switch(flourish, state.reduced_flourish, Action::SetReducedFlourish(!state.reduced_flourish))))
        (setting(notation, t.s("setting-scientific-note", "Show 1.24e18 instead of 1.24 Qi."),
            switch(notation, scientific, Action::SetNumberFormat(if scientific { "named" } else { "scientific" }.into()))))
        (section(t.s("section-play", "Play")))
        @if state.has_blessing("steward") {
            (setting(steward, t.s("setting-steward-note", "Spends spare joy on whatever pays for itself soonest, keeping a minute of income in reserve."),
                switch(steward, state.steward_enabled, Action::SetStewardEnabled(!state.steward_enabled))))
        }
        (setting(confirm, t.s("setting-confirm-note", "An ascension gives the whole run back. Worth a second look."),
            switch(confirm, state.confirm_ascend, Action::SetConfirmAscend(!state.confirm_ascend))))
        (section(t.s("section-save", "The save")))
        p class="toj-panel-note" { (save_note) }
        @if signed_in {
            (setting(t.s("save-account", "Your account"),
                t.s("save-account-note", "This temple follows you to every device you sign in on."),
                html! { span class="toj-setting-value" { "✓" } }))
        } @else {
            (setting(t.s("save-guest", "Playing as a guest"),
                t.s("save-guest-note", "This temple lives in this browser. Clearing your site data takes it with them, and it will not be here on another device."),
                Button::new("gold", act(&Msg::SignIn)).small().draw(html! { (t.s("save-sign-in", "Sign in")) })))
            p class="toj-panel-note" {
                (t.s("save-guest-carry", "Signing in carries this temple up to your account as it is — you do not start again."))
            }
        }
        (setting(t.s("save-last", "Last saved"), where_, html! { span class="toj-setting-value" { (last) } }))
        (setting(
            t.s("save-playtime", "Time in the temple"),
            &t.with("save-lifetime", "{{joy}} joy, all time.", &[("joy", &lifetime)]),
            html! { span class="toj-setting-value" { (format_duration(state.playtime)) } },
        ))
        div class="toj-desk" {
            (button("plain", t.s("save-now", "Save now"), Msg::SaveNow))
            (button("plain", t.s("export-save", "Copy save"), Msg::Copy))
            (button("plain", t.s("download-save", "Download save"), Msg::Download))
            (button("danger", t.s("import-file", "Load from file"), Msg::PickFile))
            // No accept list: iOS greys out what it does not know, and a wrong file says so.
            input type="file" class="sr-only toj-save-file" tabindex="-1" aria-hidden="true"
                data-change=(act(&Msg::FileChosen("$value".into())));
            (button("danger", t.s("import-save", "Load a save"), Msg::Paste))
        }
        @if tools.pasting {
            div class="toj-desk" data-key="paste" {
                @let prompt = t.s("import-prompt", "Paste a save. This replaces the current one.");
                // 16px: anything smaller makes iOS Safari zoom the page.
                textarea rows="3" spellcheck="false" autocapitalize="off" autocorrect="off" aria-label=(prompt)
                    placeholder=(prompt) data-input=(act(&Msg::Pasted("$value".into())))
                    style="width:100%;font-size:16px;padding:0.5rem;border-radius:var(--toj-radius-sm);border:1px solid var(--toj-rule-strong);background:var(--toj-surface-sunk);color:var(--toj-ink)" {
                    (tools.pasted)
                }
                (button("danger", t.s("import-confirm", "Replace my temple"), Msg::ImportPasted))
            }
        }
        @if let Some(told) = tools.status {
            p class="toj-panel-note" role="status" { (told.words(t)) }
        }
        (section(t.s("start-again", "Start again")))
        p class="toj-panel-note" {
            (t.s("reset-note-anywhere", "Deletes this temple everywhere it is kept — this device, and your account if you are signed in. Copy your save first if you want it back."))
        }
        div class="toj-desk" {
            (button("danger", t.s("reset-save", "Empty the temple"), Msg::Do(Action::ShowResetDialog(true))))
        }
    }
}
