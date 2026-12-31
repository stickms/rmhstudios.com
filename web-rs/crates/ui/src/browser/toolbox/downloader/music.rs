//! Pictures over part of a song (`MusicPanel.tsx`): the sound is the post's own where the platform hands it out, the
//! sound of any video on the page, or a file; the part to play is chosen in the clipper's editor.

use std::rc::Rc;

use web_sys::{Element, File, HtmlInputElement, HtmlSelectElement};

use super::paint::{disable, hide, text};
use super::{App, Held, Picked, fetch};
use crate::browser::dom::{find, set_attr};
use crate::browser::listen;
use crate::browser::toolbox::kit::{self, Did, construct, get, global};
use crate::browser::toolbox::pictures::{editors, run};
use crate::calc::tool::downloader::{self as rules, Media, Platform};
use crate::calc::tool::pictures::args::SoundCut;
use crate::calc::tool::pictures::formats::Kind;

const OWN_FILE: &str = "file";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Fetching {
    #[default]
    Idle,
    Loading,
    Failed,
    Silent,
}

#[derive(Default)]
pub(super) struct Music {
    pub open: bool,
    /// The sound chosen: a post's music or video by its name, or the reader's own file.
    choice: String,
    /// What the chosen sound was fetched from, so it is fetched once.
    from: Option<String>,
    token: fetch::Token,
    file: Option<File>,
    length: Option<f64>,
    start: Option<f64>,
    end: Option<f64>,
    state: Fetching,
    fade: bool,
    clip: Option<Rc<editors::Clip>>,
    /// Counts the sounds taken, so a slow one does not replace a newer one.
    serial: u32,
}

/// A sound that can play over pictures.
struct Choice {
    id: String,
    url: String,
    stem: String,
    words: String,
    platform: Platform,
    post: String,
    music: bool,
}

/// A sound's length in seconds, or None when the browser cannot play it.
async fn sound_length(file: &File) -> Option<f64> {
    let url = web_sys::Url::create_object_url_with_blob(file).ok()?;
    let audio = global("Audio").and_then(|a| construct(&a, &[]))?;
    let promise = js_sys::Promise::new(&mut |done, _| {
        kit::set(&audio, "onloadedmetadata", &done);
        kit::set(&audio, "onerror", &done);
    });
    kit::set(&audio, "preload", &"metadata".into());
    kit::set(&audio, "src", &url.as_str().into());
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    let _ = web_sys::Url::revoke_object_url(&url);
    get(&audio, "duration").as_f64().filter(|d| d.is_finite())
}

fn is_sound(file: &File) -> bool {
    let kind = file.type_();
    kind.starts_with("audio/") || kind.starts_with("video/")
}

impl App {
    pub(super) fn pictures_of(&self, held: &Held) -> Vec<Picked> {
        held.entries.iter().flat_map(super::Entry::picked).filter(|p| !p.video).collect()
    }

    /// Music first: a video may turn out to have no sound.
    fn sounds(&self, held: &Held) -> Vec<Choice> {
        let mut music = Vec::new();
        let mut videos = Vec::new();
        for entry in &held.entries {
            let Some(post) = &entry.post else { continue };
            if let Some(sound) = &post.sound
                && let Some(url) = &sound.url
            {
                let title = if sound.title.is_empty() { self.tool.say("music-untitled") } else { sound.title.clone() };
                let words = if sound.artist.is_empty() { title } else { format!("{title} · {}", sound.artist) };
                music.push(Choice {
                    id: format!("{}/music", entry.key),
                    url: url.clone(),
                    stem: format!("{}-music", post.stem(0)),
                    words,
                    platform: post.platform,
                    post: entry.key.clone(),
                    music: true,
                });
            }
            for (index, item) in post.items.iter().enumerate() {
                // The smallest copy has the same sound and is the quickest to fetch.
                let Some(small) = item.sources.last().filter(|_| item.kind == Media::Video) else { continue };
                let n = (index + 1).to_string();
                videos.push(Choice {
                    id: format!("{}/{index}", entry.key),
                    url: small.url.clone(),
                    stem: post.stem(index),
                    words: self.tool.fill("music-of-video", &[("n", &n), ("author", &post.author)]),
                    platform: post.platform,
                    post: entry.key.clone(),
                    music: false,
                });
            }
        }
        music.extend(videos);
        music
    }

    fn music_select(&self, key: &str) -> Option<HtmlSelectElement> {
        find(&self.tool.root, &["[data-if=music] [data-k='", key, "']"].concat())
    }

    fn close_music(&self) {
        let music = std::mem::take(&mut self.held.borrow_mut().music);
        music.token.stop();
        if let Some(clip) = music.clip {
            clip.close();
        }
    }

    fn toggle_music(&self) {
        let open = self.held.borrow().music.open;
        self.close_music();
        if !open {
            let choice = {
                let held = self.held.borrow();
                let pictures = self.pictures_of(&held);
                let sounds = self.sounds(&held);
                let own = sounds.iter().find(|s| s.music && pictures.iter().any(|p| p.entry == s.post));
                own.or_else(|| sounds.first()).map_or_else(|| OWN_FILE.to_owned(), |s| s.id.clone())
            };
            let mut held = self.held.borrow_mut();
            held.music = Music { open: true, choice, fade: true, ..Music::default() };
        }
        self.paint();
    }

    /// A sound file was chosen, dropped, pasted or fetched.
    async fn take_sound(&self, file: File, serial: u32) {
        let silent = kit::bytes(&file).await.is_some_and(|bytes| !rules::has_sound(&bytes));
        let length = if silent { None } else { sound_length(&file).await };
        {
            let mut held = self.held.borrow_mut();
            let music = &mut held.music;
            if !music.open || music.serial != serial {
                return;
            }
            if let Some(clip) = music.clip.take() {
                clip.close();
            }
            if silent {
                music.file = None;
                music.state = Fetching::Silent;
            } else {
                music.file = Some(file);
                music.length = length;
                music.start = None;
                music.end = length.is_none_or(|l| l > rules::DEFAULT_SECONDS).then_some(rules::DEFAULT_SECONDS);
                music.state = Fetching::Idle;
            }
        }
        let file = self.held.borrow().music.file.clone();
        if let Some(file) = file
            && let Some(host) = find::<Element>(&self.tool.root, "[data-p=sound-editor]")
        {
            let editor = editors::Clip::open(self, &host, &file, Kind::Audio);
            self.held.borrow_mut().music.clip = editor;
        }
        self.paint();
    }

    fn own_sound(&self, files: &[File]) -> bool {
        let Some(file) = files.iter().find(|f| is_sound(f)).cloned() else { return false };
        let serial = {
            let mut held = self.held.borrow_mut();
            if !held.music.open || held.music.choice != OWN_FILE {
                return false;
            }
            held.music.serial += 1;
            held.music.serial
        };
        let app = self.clone();
        leptos::task::spawn_local(async move { app.take_sound(file, serial).await });
        true
    }

    /// A phone's clipboard never holds a sound, so there is no button for it.
    pub(super) fn sound_pasted(&self, files: &[File]) -> bool {
        self.own_sound(files)
    }

    /// Fetches the chosen sound where it is not the one in hand.
    fn fetch_sound(&self, id: &str, url: &str, stem: &str) {
        let (serial, token) = {
            let mut held = self.held.borrow_mut();
            let music = &mut held.music;
            music.token.stop();
            music.token = fetch::Token::default();
            music.from = Some(id.to_owned());
            music.file = None;
            if let Some(clip) = music.clip.take() {
                clip.close();
            }
            music.state = if url.is_empty() { Fetching::Idle } else { Fetching::Loading };
            music.serial += 1;
            (music.serial, music.token.clone())
        };
        if url.is_empty() {
            return;
        }
        let (app, url, stem) = (self.clone(), url.to_owned(), stem.to_owned());
        leptos::task::spawn_local(async move {
            match app.fetch_item(&url, &stem, true, &token, &|_, _| {}).await {
                Ok(file) => app.take_sound(file, serial).await,
                Err(_) => {
                    if app.held.borrow().music.serial == serial {
                        app.held.borrow_mut().music.state = Fetching::Failed;
                        app.paint();
                    }
                }
            }
        });
    }

    /// The part of the sound that plays, in seconds to a tenth.
    fn cut(&self) -> SoundCut {
        let held = self.held.borrow();
        let music = &held.music;
        let start = music.start.unwrap_or(0.0);
        // A typed end past the sound's own is its end.
        let end = match (music.end, music.length) {
            (Some(end), Some(length)) => Some(end.min(length)),
            (end, length) => end.or(length),
        };
        let seconds = end.map_or(0.0, |end| ((end - start) * 10.0).round() / 10.0);
        SoundCut { start, seconds, fade_out: music.fade }
    }

    fn make(&self) {
        let cut = self.cut();
        let (pictures, sound, busy) = {
            let held = self.held.borrow();
            (self.pictures_of(&held), held.music.file.clone(), held.work.is_some())
        };
        let Some(sound) = sound else { return };
        if busy || pictures.is_empty() || cut.seconds < 0.5 {
            return;
        }
        let target = self.music_select("song-format").map(|s| s.value()).unwrap_or_default();
        let target = rules::SOUNDTRACK_TARGETS.iter().find(|t| **t == target).copied().unwrap_or("mp4");
        let app = self.clone();
        leptos::task::spawn_local(async move {
            if let Some(files) = app.collect(&pictures, false).await {
                app.add_song(files, run::Music { sound, cut }, target);
            }
        });
    }

    /// A field or button of the music panel.
    pub(super) fn heard_music(&self, did: &Did, name: &str, value: &str) -> bool {
        if did.act && name == "music" {
            self.toggle_music();
            return true;
        }
        if did.on.closest("[data-if=music]").ok().flatten().is_none() {
            return false;
        }
        match name {
            "sound" => {
                self.held.borrow_mut().music.choice = value.to_owned();
            }
            "choose-sound" => {
                if let Some(input) = find::<HtmlInputElement>(&self.tool.root, "[data-k=sound-file]") {
                    let app = self.clone();
                    let held = input.clone();
                    // Heard once: the field is emptied for the next choice.
                    if !input.has_attribute("data-heard") {
                        set_attr(&input, "data-heard", Some(""));
                        listen(&input, "change", false, move |_| {
                            app.own_sound(&kit::list(held.files()));
                            held.set_value("");
                        });
                    }
                    input.click();
                }
                return true;
            }
            "fade" => {
                self.held.borrow_mut().music.fade = did.on.get_attribute("aria-checked").as_deref() == Some("true")
            }
            "make" => {
                self.make();
                return true;
            }
            "from" | "to" | "start" | "end" => {
                let (clip, start, end) = {
                    let held = self.held.borrow();
                    (held.music.clip.clone(), held.music.start, held.music.end)
                };
                if let Some((start, end)) = clip.and_then(|c| c.typed(name, value, start, end)) {
                    let mut held = self.held.borrow_mut();
                    (held.music.start, held.music.end) = (start, end);
                }
            }
            "play" | "start-here" | "end-here" => {
                let (clip, start, end) = {
                    let held = self.held.borrow();
                    (held.music.clip.clone(), held.music.start, held.music.end)
                };
                if let Some((start, end)) = clip.and_then(|c| c.pressed(name, start, end)) {
                    let mut held = self.held.borrow_mut();
                    (held.music.start, held.music.end) = (start, end);
                }
            }
            _ => {}
        }
        self.paint();
        true
    }

    pub(super) fn paint_music(&self) {
        let t = &self.tool;
        let (open, pictures) = {
            let held = self.held.borrow();
            (held.music.open, self.pictures_of(&held))
        };
        let shown = open && !pictures.is_empty();
        t.show("music", shown);
        if !shown {
            return;
        }
        // The list of sounds, rebuilt when it changes; a sound that has gone leaves the reader's own file.
        let (options, gone, want) = {
            let held = self.held.borrow();
            let sounds = self.sounds(&held);
            let choice = held.music.choice.clone();
            let picked = sounds.iter().find(|s| s.id == choice);
            let gone = picked.is_none() && choice != OWN_FILE;
            let options: String = sounds
                .iter()
                .map(|s| (s.id.as_str(), s.words.as_str()))
                .chain([(OWN_FILE, "")])
                .map(|(id, words)| {
                    let words = if id == OWN_FILE { t.say("music-file") } else { words.to_owned() };
                    format!(
                        r#"<option value="{}">{}</option>"#,
                        crate::calc::html::esc(id),
                        crate::calc::html::esc(&words)
                    )
                })
                .collect();
            let id = picked.map_or_else(|| OWN_FILE.to_owned(), |s| s.id.clone());
            let changed = held.music.from.as_deref() != Some(id.as_str());
            let want = changed.then(|| {
                (
                    id,
                    picked.map_or_else(String::new, |s| s.url.clone()),
                    picked.map_or_else(String::new, |s| s.stem.clone()),
                )
            });
            (options, gone, want)
        };
        if gone {
            self.held.borrow_mut().music.choice = OWN_FILE.to_owned();
        }
        if let Some((id, url, stem)) = want {
            self.fetch_sound(&id, &url, &stem);
        }
        let cut = self.cut();
        let held = self.held.borrow();
        let music = &held.music;
        if let Some(list) = self.music_select("sound") {
            if list.get_attribute("data-built").as_deref() != Some(options.as_str()) {
                set_attr(&list, "data-built", Some(&options));
                list.set_inner_html(&options);
            }
            list.set_value(&music.choice);
        }
        let own = music.choice == OWN_FILE;
        t.show("own", own);
        let sounds = self.sounds(&held);
        // The song an Instagram post names, when there is one, so the right file can be found.
        let instagram = pictures.iter().any(|p| p.post.0 == "Instagram");
        let named = held.entries.iter().filter(|e| pictures.iter().any(|p| p.entry == e.key)).find_map(|e| {
            let sound = e.post.as_ref()?.sound.as_ref()?;
            (!sound.title.is_empty() && sound.url.is_none()).then_some(sound)
        });
        if let Some(hint) = find::<Element>(&t.root, "[data-o=instagram]") {
            hide(&hint, !(instagram && own));
            let words = match named {
                Some(sound) => t.fill("music-named", &[("title", &sound.title), ("artist", &sound.artist)]),
                None => t.say("music-instagram"),
            };
            text(&hint, &words);
        }
        t.out("sound-name", &music.file.as_ref().filter(|_| own).map(File::name).unwrap_or_default());
        t.show("sound-loading", music.state == Fetching::Loading);
        let platform = sounds.iter().find(|s| s.id == music.choice).map(|s| s.platform.name());
        let failed =
            platform.filter(|_| music.state == Fetching::Failed).map(|p| t.fill("music-failed", &[("platform", p)]));
        t.error("sound-failed", failed.as_deref());
        t.show("silent", music.state == Fetching::Silent);
        t.show("sound-ready", music.file.is_some());
        if let Some(clip) = &music.clip {
            clip.sync(music.start, music.end, false, false);
        }
        if let Some(switch) = find::<Element>(&t.root, "[data-f=fade]") {
            t.check(&switch, music.fade);
        }
        if let Some(button) = find::<Element>(&t.root, "[data-act=make]") {
            disable(&button, held.work.is_some() || pictures.is_empty() || cut.seconds < 0.5);
        }
        let n = pictures.len() as f64;
        let each = (cut.seconds / n.max(1.0) * 10.0).round() / 10.0;
        let share =
            if cut.seconds >= 0.5 { t.count("share", n, &[("seconds", &each.to_string())]) } else { String::new() };
        t.out("share", &share);
    }
}
