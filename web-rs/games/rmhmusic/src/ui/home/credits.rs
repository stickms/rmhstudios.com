//! `/rmhmusic/credits` (`SoundCredits.tsx`): where each recorded sound comes from and under which licence.

use kit::{Cx, Html, T};
use kit::{Html as Markup, html};

use crate::device::catalog::InstrumentId;
use crate::ui::shell;
use crate::ui::{Msg as App, Screen, Shared};

pub struct Credit {
    pub id: &'static str,
    pub work: &'static str,
    pub author: &'static str,
    pub licence: &'static str,
    pub licence_url: Option<&'static str>,
    pub source_url: &'static str,
    pub fetched_from: Option<&'static str>,
    pub note: Option<&'static str>,
    pub changes: &'static str,
    pub licence_text: Option<&'static str>,
    /// The instruments recorded in it.
    pub sounds: &'static [&'static str],
}

/// `soundName`.
pub fn sound_name(t: T, id: InstrumentId) -> &'static str {
    let english = match id {
        InstrumentId::Piano => "Piano",
        InstrumentId::Guitar => "Acoustic guitar",
        InstrumentId::Violin => "Violin",
        InstrumentId::Flute => "Flute",
        InstrumentId::Cello => "Cello",
        InstrumentId::Clarinet => "Clarinet",
        InstrumentId::Oboe => "Oboe",
        InstrumentId::GuitarNylon => "Nylon-string guitar",
        InstrumentId::Ukulele => "Ukulele",
        InstrumentId::Organ => "Organ",
    };
    t.s(id.label_key(), english)
}

fn link(url: &str) -> Markup {
    html! {
        a href=(url) rel="noopener noreferrer" target="_blank" class="text-app-accent underline underline-offset-4" {
            (url.strip_prefix("https://").unwrap_or(url))
        }
    }
}

/// What stands under the title.
pub fn view(t: T) -> Markup {
    html! {
        p class="text-app-text-muted" {
            (t.s("credits-intro", "The lessons play recordings of real instruments. These are their makers and licences."))
        }
        @for c in super::credits_data::CREDITS {
            @let used: Vec<&str> = c.sounds.iter().filter_map(|id| InstrumentId::parse(id)).map(|id| sound_name(t, id)).collect();
            section aria-labelledby={ "credit-" (c.id) } class="rmm-sheet space-y-2 p-5 sm:p-6" {
                h2 id={ "credit-" (c.id) } class="text-lg font-semibold break-words text-app-text" { (c.work) }
                dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-sm" {
                    dt class="text-app-text-muted" { (t.s("credits-sound", "Sound")) }
                    dd class="text-app-text" { (used.join(", ")) }
                    dt class="text-app-text-muted" { (t.s("credits-author", "By")) }
                    dd class="text-app-text" { (c.author) }
                    dt class="text-app-text-muted" { (t.s("credits-licence", "Licence")) }
                    dd class="break-words text-app-text" {
                        @match c.licence_url {
                            Some(url) => {
                                a href=(url) rel="noopener noreferrer license" target="_blank"
                                    class="text-app-accent underline underline-offset-4" { (c.licence) }
                            }
                            None => { (c.licence) }
                        }
                    }
                    dt class="text-app-text-muted" { (t.s("credits-source", "Source")) }
                    dd class="break-words" { (link(c.source_url)) }
                    @if let Some(from) = c.fetched_from {
                        dt class="text-app-text-muted" { (t.s("credits-fetched-from", "Fetched from")) }
                        dd class="break-words" { (link(from)) }
                    }
                }
                @if let Some(note) = c.note {
                    p class="text-sm text-app-text" { (note) }
                }
                p class="text-sm text-app-text-muted" {
                    span class="font-medium text-app-text" { (t.s("credits-changes-label", "Changes:")) " " }
                    (c.changes)
                }
                @if let Some(text) = c.licence_text {
                    pre tabindex="0" role="region"
                        aria-label=(t.with("credits-licence-text", "Licence text for {{work}}", &[("work", &c.work)]))
                        class="max-h-80 overflow-auto rounded-app-sm bg-app-surface p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-app-text" {
                        (text)
                    }
                }
            }
        }
    }
}

/// The page, which has nothing to do but be read.
pub struct Credits;

impl Screen for Credits {
    fn update(&mut self, _msg: App, _shared: &mut Shared, _cx: &mut Cx<App>) {}

    fn view(&self, shared: &Shared) -> Html {
        let t = shell::t();
        shell::page(shared, shell::Page::titled(t.s("credits-title", "Sound credits")), view(t))
    }
}
