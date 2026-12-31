//! The profile's editor (`components/feed/ProfileEditModal.tsx` and `profile-edit/`): the picture and cover with their
//! cropper, name, handle, bio, links, support, soundtrack and privacy, with a live preview. A Leptos view in a dialog.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Blob, FormData, HtmlInputElement, HtmlTextAreaElement};

use super::dom::Listener;
use super::post_menu::refusal;
use super::profile::Person;
use super::profile_crop::{self, Crop};
use super::{api, lazy, stay};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::islands::dialog::{Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::{Size, Variant};

const LOOK: &str = "surface-overlay fixed z-50 flex flex-col inset-0 h-dvh w-dvw overflow-y-auto text-site-text p-0 \
    md:inset-auto md:left-1/2 md:top-1/2 md:h-auto md:max-h-[92dvh] md:-translate-x-1/2 md:-translate-y-1/2 \
    md:rounded-site pass-editor";

const MAX_NAME: usize = 50;
const MAX_BIO: usize = 160;
const MAX_HANDLE: usize = 20;
const MAX_LINKS: usize = 5;
const MAX_AVATAR_MB: u32 = 5;
const MAX_BANNER_MB: u32 = 8;
const BANNER_ASPECT: f64 = 3.0;
const BANNER_WIDTH: f64 = 1500.0;
/// How long a model is waited for (`AI_TIMEOUT_MS`).
const AI_MS: u32 = 60_000;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Link {
    label: String,
    url: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Track {
    id: String,
    title: String,
    artist: String,
    preview_url: Option<String>,
    album_art: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Initial {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    handle_cooldown_ms: f64,
    image: Option<String>,
    has_custom_avatar: bool,
    banner_url: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    links: Vec<Link>,
    show_likes: bool,
    show_supporter_marks: Option<bool>,
    dm_privacy: Option<String>,
    follow_list_visibility: Option<String>,
    dm_requests: Option<bool>,
    tip_goal: Option<f64>,
    tip_goal_label: Option<String>,
    membership_price_coins: Option<f64>,
    profile_song_spotify_id: Option<String>,
    profile_song_title: Option<String>,
    profile_song_artist: Option<String>,
    profile_song_preview_url: Option<String>,
    profile_song_album_art: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Idle,
    Checking,
    Available,
    Taken,
    Invalid,
}

/// The banner's whole picture: `kept` when the server holds it already, so a save sends only the cut.
struct Picture {
    blob: Blob,
    kept: bool,
}

/// A link being written: its number, its name and its address.
type Row = (u32, RwSignal<String>, RwSignal<String>);

/// Everything typed and chosen. All of it is a handle to a signal, so it is copied into each closure.
#[derive(Clone, Copy)]
struct Form {
    section: RwSignal<&'static str>,
    name: RwSignal<String>,
    handle: RwSignal<String>,
    status: RwSignal<Handle>,
    bio: RwSignal<String>,
    location: RwSignal<String>,
    website: RwSignal<String>,
    links: RwSignal<Vec<Row>>,
    next_link: StoredValue<u32>,
    show_likes: RwSignal<bool>,
    marks: RwSignal<bool>,
    dm: RwSignal<String>,
    follows: RwSignal<String>,
    requests: RwSignal<bool>,
    tip_goal: RwSignal<String>,
    tip_label: RwSignal<String>,
    price: RwSignal<String>,
    song: RwSignal<Option<Track>>,
    /// The picture shown: the saved one, or an object URL of the one chosen.
    avatar: RwSignal<Option<String>>,
    avatar_new: RwSignal<bool>,
    avatar_file: StoredValue<Option<Blob>, LocalStorage>,
    custom: RwSignal<bool>,
    banner: RwSignal<Option<String>>,
    banner_new: RwSignal<bool>,
    banner_gone: RwSignal<bool>,
    banner_file: StoredValue<Option<Blob>, LocalStorage>,
    picture: StoredValue<Option<Picture>, LocalStorage>,
    loading_banner: RwSignal<bool>,
    submitting: RwSignal<bool>,
    resetting: RwSignal<bool>,
    error: RwSignal<Option<String>>,
}

fn words(key: &str, english: &'static str) -> &'static str {
    use_t("feed").s(key, english)
}

fn coins(value: Option<f64>) -> String {
    value.filter(|v| *v != 0.0).map(|v| v.to_string()).unwrap_or_default()
}

impl Form {
    fn new(from: &Initial) -> Self {
        let links: Vec<_> = from
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| (i as u32, RwSignal::new(l.label.clone()), RwSignal::new(l.url.clone())))
            .collect();
        let text = |value: &Option<String>| RwSignal::new(value.clone().unwrap_or_default());
        Self {
            section: RwSignal::new("identity"),
            name: text(&from.name),
            handle: text(&from.handle),
            status: RwSignal::new(Handle::Idle),
            bio: text(&from.bio),
            location: text(&from.location),
            website: text(&from.website),
            next_link: StoredValue::new(links.len() as u32),
            links: RwSignal::new(links),
            show_likes: RwSignal::new(from.show_likes),
            marks: RwSignal::new(from.show_supporter_marks.unwrap_or(true)),
            dm: RwSignal::new(from.dm_privacy.clone().unwrap_or_else(|| "EVERYONE".into())),
            follows: RwSignal::new(from.follow_list_visibility.clone().unwrap_or_else(|| "everyone".into())),
            requests: RwSignal::new(from.dm_requests.unwrap_or(false)),
            tip_goal: RwSignal::new(coins(from.tip_goal)),
            tip_label: text(&from.tip_goal_label),
            price: RwSignal::new(coins(from.membership_price_coins)),
            song: RwSignal::new(from.profile_song_spotify_id.clone().filter(|id| !id.is_empty()).map(|id| Track {
                id,
                title: from.profile_song_title.clone().unwrap_or_default(),
                artist: from.profile_song_artist.clone().unwrap_or_default(),
                preview_url: from.profile_song_preview_url.clone(),
                album_art: from.profile_song_album_art.clone(),
            })),
            avatar: RwSignal::new(from.image.clone().filter(|i| !i.is_empty())),
            avatar_new: RwSignal::new(false),
            avatar_file: StoredValue::new_local(None),
            custom: RwSignal::new(from.has_custom_avatar),
            banner: RwSignal::new(from.banner_url.clone().filter(|b| !b.is_empty())),
            banner_new: RwSignal::new(false),
            banner_gone: RwSignal::new(false),
            banner_file: StoredValue::new_local(None),
            picture: StoredValue::new_local(None),
            loading_banner: RwSignal::new(false),
            submitting: RwSignal::new(false),
            resetting: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }

    /// What was typed, as it stands: the draft is dirty when this is not what it was.
    fn typed(self) -> Value {
        let links: Vec<_> = self.links.with(|links| links.iter().map(|(_, l, u)| (l.get(), u.get())).collect());
        json!([
            self.name.get(),
            self.handle.get(),
            self.bio.get(),
            self.location.get(),
            self.website.get(),
            links,
            self.show_likes.get(),
            self.marks.get(),
            self.dm.get(),
            self.follows.get(),
            self.requests.get(),
            self.tip_goal.get(),
            self.tip_label.get(),
            self.price.get(),
            self.song.with(|s| s.as_ref().map(|s| s.id.clone())),
        ])
    }

    fn dirty(self, was: StoredValue<Value>) -> bool {
        let typed = self.typed();
        let pictures = [self.avatar_new.get(), self.banner_new.get(), self.banner_gone.get()];
        was.with_value(|was| *was != typed) || pictures.contains(&true)
    }

    fn can_save(self, initial: StoredValue<Initial>) -> bool {
        let name = self.name.get();
        let changed = initial.with_value(|i| i.handle.clone().unwrap_or_default()) != self.handle.get();
        !name.trim().is_empty()
            && name.encode_utf16().count() <= MAX_NAME
            && self.bio.get().encode_utf16().count() <= MAX_BIO
            && (!changed || self.status.get() == Handle::Available)
    }

    /// The `PATCH /api/profile` body (`buildProfilePatch`).
    fn patch(self, initial: StoredValue<Initial>) -> Value {
        let trimmed =
            |signal: RwSignal<String>| Some(signal.get_untracked().trim().to_owned()).filter(|v| !v.is_empty());
        let number = |signal: RwSignal<String>| {
            trimmed(signal).map(|v| {
                let digits: String = v.chars().take_while(char::is_ascii_digit).collect();
                digits.parse::<u64>().unwrap_or(0)
            })
        };
        let links: Vec<Value> = self
            .links
            .get_untracked()
            .iter()
            .filter_map(|(_, l, u)| Some(json!({ "label": trimmed(*l)?, "url": trimmed(*u)? })))
            .collect();
        let song = self.song.get_untracked();
        let song = song.as_ref();
        let mut body = json!({
            "displayName": self.name.get_untracked().trim(),
            "bio": trimmed(self.bio),
            "location": trimmed(self.location),
            "website": trimmed(self.website),
            "links": links,
            "tipGoal": number(self.tip_goal),
            "tipGoalLabel": trimmed(self.tip_label),
            "membershipPriceCoins": number(self.price),
            "showLikes": self.show_likes.get_untracked(),
            "showSupporterMarks": self.marks.get_untracked(),
            "dmPrivacy": self.dm.get_untracked(),
            "followListVisibility": self.follows.get_untracked(),
            "dmRequests": self.requests.get_untracked(),
            "profileSongSpotifyId": song.map(|s| &s.id),
            "profileSongTitle": song.map(|s| &s.title),
            "profileSongArtist": song.map(|s| &s.artist),
            "profileSongPreviewUrl": song.and_then(|s| s.preview_url.as_ref()),
            "profileSongAlbumArt": song.and_then(|s| s.album_art.as_ref()),
        });
        let handle = self.handle.get_untracked();
        if handle != initial.with_value(|i| i.handle.clone().unwrap_or_default()) {
            body["handle"] = handle.trim().into();
        }
        body
    }
}

fn revoke(url: Option<String>) {
    if let Some(url) = url.filter(|u| u.starts_with("blob:")) {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
}

fn shown(signal: RwSignal<Option<String>>, blob: &Blob) {
    revoke(signal.get_untracked());
    signal.set(web_sys::Url::create_object_url_with_blob(blob).ok());
}

/// A call whose refusal is shown in the server's words, or in `fallback`.
async fn answered(
    method: &str,
    path: &str,
    body: Option<wasm_bindgen::JsValue>,
    json: bool,
    fallback: &str,
) -> Result<Value, String> {
    let headers: &[(&str, &str)] = if json { &[("content-type", "application/json")] } else { &[] };
    match api::raw(method, path, body, headers, Some(60_000)).await {
        Ok(said) if said.ok() => Ok(said.body),
        Ok(said) => Err(said.body["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback).to_owned()),
        Err(_) => Err(fallback.to_owned()),
    }
}

async fn save(form: Form, initial: StoredValue<Initial>) -> Result<Value, String> {
    let lost = |_| words("failed-save", "Failed to save").to_owned();
    if let Some(file) = form.avatar_file.get_value() {
        let fallback = words("failed-upload-avatar", "Failed to upload avatar");
        let body = FormData::new().map_err(lost)?;
        body.append_with_blob_and_filename("avatar", &file, "avatar.png").map_err(lost)?;
        let said = answered("POST", "/api/profile/avatar", Some(body.into()), false, fallback).await?;
        if said["image"].as_str().is_none_or(str::is_empty) {
            return Err(fallback.to_owned());
        }
    }
    if let Some(file) = form.banner_file.get_value() {
        let fallback = words("failed-upload-banner", "Failed to upload banner");
        let body = FormData::new().map_err(lost)?;
        body.append_with_blob_and_filename("banner", &file, "banner.png").map_err(lost)?;
        let whole = form.picture.with_value(|p| p.as_ref().map(|p| (p.kept, p.blob.clone())));
        match whole {
            Some((true, _)) => body.append_with_str("source", "keep").map_err(lost)?,
            Some((false, blob)) => body.append_with_blob_and_filename("original", &blob, "original").map_err(lost)?,
            None => {}
        }
        let said = answered("POST", "/api/profile/banner", Some(body.into()), false, fallback).await?;
        if said["bannerUrl"].as_str().is_none_or(str::is_empty) {
            return Err(fallback.to_owned());
        }
    } else if form.banner_gone.get_untracked() && initial.with_value(|i| i.banner_url.is_some()) {
        let fallback = words("failed-remove-banner", "Failed to remove banner");
        answered("DELETE", "/api/profile/banner", None, false, fallback).await?;
    }
    let body = form.patch(initial).to_string();
    answered("PATCH", "/api/profile", Some(body.into()), true, words("failed-save", "Failed to save")).await
}

/// Whether it is fine to leave: nothing to lose, or they agreed to lose it.
async fn may_discard(dirty: bool) -> bool {
    if !dirty {
        return true;
    }
    let question = Confirm {
        title: words("discard-profile-changes-title", "Discard profile changes?").into(),
        description: Some(words("discard-profile-changes-body", "Your unsaved profile updates will be lost.").into()),
        confirm_label: Some(words("discard-changes", "Discard changes").into()),
        cancel_label: None,
        danger: true,
    };
    match lazy::confirm(question).await {
        Ok(agreed) => agreed.await,
        Err(_) => false,
    }
}

pub fn open(person: Person) {
    if document().query_selector(".pass-editor").ok().flatten().is_some() {
        return;
    }
    spawn_local(async move {
        let path = ["/api/profile/", &person.id].concat();
        match api::get::<Initial>(&path).await {
            Ok(initial) => show(initial),
            Err(error) => super::post_menu::refused(&error, use_t("errors").s("generic", "Something went wrong")),
        }
    });
}

fn show(initial: Initial) {
    let owner = leptos::reactive::owner::Owner::new();
    let (form, was, stored) = owner.with(|| {
        let form = Form::new(&initial);
        (form, StoredValue::new(form.typed()), StoredValue::new(initial.clone()))
    });
    // The picture was reset on the server while the editor was open: the page is asked again when it shuts.
    let reset = Rc::new(Cell::new(false));
    let held: Rc<RefCell<Option<Dialog>>> = Rc::default();
    let close: Rc<dyn Fn()> = {
        let held = held.clone();
        Rc::new(move || {
            if form.submitting.get_untracked() {
                return;
            }
            let held = held.clone();
            spawn_local(async move {
                if may_discard(form.dirty(was)).await
                    && let Some(dialog) = held.borrow().clone()
                {
                    dialog.close();
                }
            });
        })
    };
    let (ask, was_reset) = (close.clone(), reset.clone());
    let (cancel, reset_flag, done) = owner.with(|| {
        (StoredValue::new_local(ask.clone()), StoredValue::new_local(reset), StoredValue::new_local(held.clone()))
    });
    // Focus on the dialog itself: on a control it scrolled the heading out of sight as the editor opened.
    let look = Look { described: false, focus_self: true, ..Look::new(LOOK) };
    let dialog = Dialog::view(look, move || editor(form, was, stored, cancel, done, reset_flag), || {});
    let Some(dialog) = dialog else { return };
    named(&dialog);
    dialog.guard(move || {
        if form.submitting.get_untracked() {
            return false;
        }
        if !form.dirty(was) {
            return true;
        }
        ask();
        false
    });
    let closed = held.clone();
    dialog.on_closed(move || {
        closed.borrow_mut().take();
        revoke(form.avatar.get_untracked());
        revoke(form.banner.get_untracked());
        if was_reset.get() {
            stay::go(&window().location().href().unwrap_or_default());
        }
        owner.cleanup();
    });
    *held.borrow_mut() = Some(dialog);
}

/// A dialog of a view is named by its heading, which was not there when the dialog was made.
pub(super) fn named(dialog: &Dialog) {
    let content = dialog.content();
    if let (Some(name), Ok(Some(title))) =
        (content.get_attribute("aria-labelledby"), content.query_selector("[data-dialog-title]"))
    {
        title.set_id(&name);
    }
}

type Held<T> = StoredValue<T, LocalStorage>;

fn editor(
    form: Form,
    was: StoredValue<Value>,
    initial: StoredValue<Initial>,
    cancel: Held<Rc<dyn Fn()>>,
    dialog: Held<Rc<RefCell<Option<Dialog>>>>,
    reset: Held<Rc<Cell<bool>>>,
) -> impl IntoView {
    let tabs = [
        ("identity", words("profile-editor-identity", "Identity"), Icon::User),
        ("links", words("profile-editor-links", "Links"), Icon::Link2),
        ("creator", words("profile-editor-creator", "Creator"), Icon::Sparkles),
        ("privacy", words("profile-editor-privacy", "Privacy"), Icon::Lock),
    ];
    let submit = move |_| {
        if form.submitting.get_untracked() || form.resetting.get_untracked() || !form.can_save(initial) {
            return;
        }
        form.submitting.set(true);
        form.error.set(None);
        spawn_local(async move {
            match save(form, initial).await {
                Ok(data) => {
                    let name = data["displayName"].as_str().unwrap_or_default().to_owned();
                    let name = if name.is_empty() { form.name.get_untracked().trim().to_owned() } else { name };
                    // The session's own name, which the frame and new posts read.
                    let body = json!({ "name": name });
                    let _ = api::send::<serde::de::IgnoredAny>("POST", "/api/auth/update-user", &body).await;
                    let handle = data["handle"].as_str().map(str::to_owned);
                    let handle = handle.unwrap_or_else(|| form.handle.get_untracked());
                    let key = if handle.is_empty() { initial.with_value(|i| i.id.clone()) } else { handle };
                    let tab = window().location().search().unwrap_or_default();
                    if let Some(open) = dialog.get_value().borrow().clone() {
                        reset.get_value().set(false);
                        open.close();
                    }
                    stay::go(&super::localized(&["/u/", &key, &tab].concat()));
                }
                Err(message) => {
                    form.error.set(Some(message));
                    form.submitting.set(false);
                }
            }
        });
    };
    view! {
        <div class="pass-editor__head">
            <h2 data-dialog-title class="t-heading">{words("edit-profile", "Edit profile")}</h2>
            <div class="pass-editor__tabs" role="tablist" aria-label=words("profile-editor-sections", "Profile editor sections")>
                {tabs
                    .into_iter()
                    .map(|(id, label, which)| {
                        view! {
                            <button
                                type="button"
                                role="tab"
                                aria-selected=move || (form.section.get() == id).to_string()
                                on:click=move |_| {
                                    form.section.set(id);
                                    form.error.set(None);
                                }
                            >
                                {icon(which, "")}
                                <span>{label}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
        <div class="pass-editor__body">
            <div class="pass-editor__fields">
                <div role="tabpanel" hidden=move || form.section.get() != "identity">
                    <div class="pass-editor__narrow">{preview(form)}</div>
                    {cover(form)}
                    {avatar(form, initial, reset)}
                    {identity(form, initial)}
                </div>
                <div role="tabpanel" hidden=move || form.section.get() != "links">{links(form)}</div>
                <div role="tabpanel" hidden=move || form.section.get() != "creator">{creator(form, was, dialog)}</div>
                <div role="tabpanel" hidden=move || form.section.get() != "privacy">{privacy(form)}</div>
            </div>
            <aside class="pass-editor__wide">
                <p class="t-meta">{icon(Icon::Sparkles, "")} " " {words("live-preview", "Live preview")}</p>
                {preview(form)}
            </aside>
        </div>
        <p class="pass-error" role="alert" hidden=move || form.error.with(Option::is_none)>
            {move || form.error.get()}
        </p>
        <div class="pass-editor__foot">
            <p class="t-meta">
                {move || {
                    if form.dirty(was) {
                        words("unsaved-profile-changes", "You have unsaved changes.")
                    } else {
                        words("profile-up-to-date", "Your profile is up to date.")
                    }
                }}
            </p>
            <button
                type="button"
                data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Default)
                disabled=move || form.submitting.get()
                on:click=move |_| (cancel.get_value())()
            >
                {words("cancel", "Cancel")}
            </button>
            <button
                type="button"
                data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)
                disabled=move || {
                    !form.dirty(was) || !form.can_save(initial) || form.resetting.get() || form.submitting.get()
                }
                on:click=submit
            >
                {icon(Icon::Sparkles, "")}
                {move || {
                    if form.submitting.get() { words("saving", "Saving…") } else { words("save-profile", "Save profile") }
                }}
            </button>
        </div>
    }
}

fn preview(form: Form) -> impl IntoView {
    view! {
        <div class="pass-preview">
            <div class="pass-preview__banner">
                {move || form.banner.get().map(|src| view! { <img src=src alt="" /> })}
            </div>
            <div class="pass-preview__face">{move || face(form)}</div>
            <p class="pass-preview__name" dir="auto">
                {move || {
                    let name = form.name.get();
                    if name.is_empty() { words("display-name-placeholder", "Your display name").to_owned() } else { name }
                }}
            </p>
            <p class="t-meta">
                <bdi dir="ltr">
                    {move || {
                        let handle = form.handle.get();
                        if handle.is_empty() { words("handle-placeholder", "@handle").to_owned() } else { ["@", &handle].concat() }
                    }}
                </bdi>
            </p>
            <p class="pass-preview__bio" dir="auto">
                {move || {
                    let bio = form.bio.get();
                    if bio.is_empty() { words("bio-preview-placeholder", "Your bio will appear here.").to_owned() } else { bio }
                }}
            </p>
        </div>
    }
}

fn face(form: Form) -> AnyView {
    match form.avatar.get() {
        Some(src) => view! { <img src=src alt=words("avatar-alt", "Avatar") /> }.into_any(),
        None => form.name.get().chars().next().unwrap_or('U').to_uppercase().to_string().into_any(),
    }
}

fn label(of: &'static str, words: &'static str, hint: Option<String>, count: Option<Signal<String>>) -> impl IntoView {
    view! {
        <div class="pass-label">
            <div>
                <label class="t-label" for=of>{words}</label>
                {hint.map(|hint| view! { <p class="t-meta">{hint}</p> })}
            </div>
            {count.map(|count| view! { <span class="t-meta">{move || count.get()}</span> })}
        </div>
    }
}

/// The file a picker gave, unless it is over `megabytes`. The picker is emptied, so the same file can be chosen again.
fn picked(event: &web_sys::Event, form: Form, megabytes: u32, key: &str, english: &'static str) -> Option<Blob> {
    let input: HtmlInputElement = event.target()?.dyn_into().ok()?;
    let file = input.files()?.get(0)?;
    input.set_value("");
    if file.size() > f64::from(megabytes * 1024 * 1024) {
        let said = use_t("feed").with(key, english, &[("maxMb", &megabytes)]);
        form.error.set(Some(said.into_owned()));
        return None;
    }
    form.error.set(None);
    Some(file.into())
}

fn choose(of: &'static str) {
    if let Some(input) = document().get_element_by_id(of).and_then(|i| i.dyn_into::<web_sys::HtmlElement>().ok()) {
        input.click();
    }
}

/// Opens the cropper on a whole banner picture; applying it makes the cut the new cover.
fn crop_banner(form: Form, whole: Blob, kept: bool) {
    let crop = Crop {
        picture: whole.clone(),
        aspect: BANNER_ASPECT,
        round: false,
        cover: true,
        out_width: Some(BANNER_WIDTH),
    };
    profile_crop::open(
        crop,
        Rc::new(move |cut: Blob| {
            form.picture.set_value(Some(Picture { blob: whole.clone(), kept }));
            shown(form.banner, &cut);
            form.banner_file.set_value(Some(cut));
            form.banner_new.set(true);
            form.banner_gone.set(false);
        }),
    );
}

fn adjust(form: Form) {
    if form.loading_banner.get_untracked() {
        return;
    }
    form.error.set(None);
    if let Some((whole, kept)) = form.picture.with_value(|p| p.as_ref().map(|p| (p.blob.clone(), p.kept))) {
        return crop_banner(form, whole, kept);
    }
    form.loading_banner.set(true);
    spawn_local(async move {
        let fetched = async {
            let answer = wasm_bindgen_futures::JsFuture::from(window().fetch_with_str("/api/profile/banner-source"));
            let answer: web_sys::Response = answer.await.ok()?.unchecked_into();
            if !answer.ok() {
                return None;
            }
            wasm_bindgen_futures::JsFuture::from(answer.blob().ok()?).await.ok()?.dyn_into::<Blob>().ok()
        };
        let fetched = fetched.await;
        if form.loading_banner.try_get_untracked().is_none() {
            return;
        }
        match fetched {
            Some(whole) => crop_banner(form, whole, true),
            None => form.error.set(Some(words("failed-load-banner", "Could not load the cover to adjust it").into())),
        }
        form.loading_banner.set(false);
    });
}

const PICTURES: &str = "image/png,image/jpeg,image/gif,image/webp";

fn cover(form: Form) -> impl IntoView {
    let hint = use_t("feed")
        .with("profile-cover-hint", "Wide images work best. Maximum {{maxMb}} MB.", &[("maxMb", &MAX_BANNER_MB)])
        .into_owned();
    view! {
        <div class="pass-field-group">
            <div class="pass-label">
                <div>
                    <p class="t-label">{words("profile-cover", "Profile cover")}</p>
                    <p class="t-meta">{hint}</p>
                </div>
            </div>
            <button type="button" class="pass-cover" on:click=move |_| choose("pass-cover-file")>
                <span class="pass-preview__banner">
                    {move || match form.banner.get() {
                        Some(src) => view! { <img src=src alt="" /> }.into_any(),
                        None => icon(Icon::Image, "").into_any(),
                    }}
                </span>
                <span class="pass-cover__words">{icon(Icon::Camera, "")} " " {words("change-cover", "Change cover")}</span>
            </button>
            <input
                id="pass-cover-file"
                type="file"
                accept=PICTURES
                hidden
                aria-label=words("field-cover-file", "Choose a cover picture")
                on:change=move |event| {
                    if let Some(file) = picked(&event, form, MAX_BANNER_MB, "banner-size-error", "Banner must be under {{maxMb}} MB") {
                        // Nothing changes until the cut is applied.
                        crop_banner(form, file, false);
                    }
                }
            />
            <div class="pass-row-acts" hidden=move || form.banner.with(Option::is_none)>
                <button
                    type="button"
                    data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)
                    disabled=move || form.loading_banner.get()
                    on:click=move |_| adjust(form)
                >
                    {icon(Icon::Crop, "")}
                    {words("adjust-cover", "Adjust crop")}
                </button>
                <button
                    type="button"
                    data-slot="button" data-variant="danger" class=Variant::Danger.class(Size::Sm)
                    on:click=move |_| {
                        revoke(form.banner.get_untracked());
                        form.banner_file.set_value(None);
                        form.picture.set_value(None);
                        form.banner.set(None);
                        form.banner_new.set(false);
                        form.banner_gone.set(true);
                    }
                >
                    {icon(Icon::Trash2, "")}
                    {words("remove-banner", "Remove cover")}
                </button>
            </div>
        </div>
    }
}

fn reset_avatar(form: Form, reset: Held<Rc<Cell<bool>>>) {
    spawn_local(async move {
        let question = Confirm {
            title: words("reset-avatar-confirm-title", "Reset avatar?").into(),
            description: Some(
                words(
                    "reset-avatar-confirm-body",
                    "This removes your custom avatar and restores your account picture.",
                )
                .into(),
            ),
            confirm_label: Some(words("reset-avatar-btn", "Reset avatar").into()),
            cancel_label: None,
            danger: true,
        };
        let Ok(agreed) = lazy::confirm(question).await else { return };
        // The editor may have been shut while they were asked, or before the answer below came.
        if !agreed.await
            || form.submitting.try_get_untracked() != Some(false)
            || form.resetting.try_get_untracked() != Some(false)
        {
            return;
        }
        form.resetting.set(true);
        form.error.set(None);
        let fallback = words("failed-reset-avatar", "Failed to reset avatar");
        let said = answered("DELETE", "/api/profile/avatar", None, false, fallback).await;
        if form.resetting.try_get_untracked().is_none() {
            // Shut meanwhile: the page is asked again, which shows the picture as it now is.
            return stay::go(&window().location().href().unwrap_or_default());
        }
        match said {
            Ok(said) => {
                revoke(form.avatar.get_untracked());
                form.avatar.set(said["image"].as_str().map(str::to_owned));
                form.avatar_file.set_value(None);
                form.avatar_new.set(false);
                form.custom.set(false);
                reset.get_value().set(true);
            }
            Err(message) => form.error.set(Some(message)),
        }
        form.resetting.set(false);
    });
}

fn avatar(form: Form, _initial: StoredValue<Initial>, reset: Held<Rc<Cell<bool>>>) -> impl IntoView {
    let hint = use_t("feed")
        .with("avatar-change-hint", "Square images work best. Maximum {{maxMb}} MB.", &[("maxMb", &MAX_AVATAR_MB)])
        .into_owned();
    view! {
        <div class="pass-field-group">
            <div class="pass-label">
                <div>
                    <p class="t-label">{words("profile-photo", "Profile photo")}</p>
                    <p class="t-meta">{hint}</p>
                </div>
            </div>
            <div class="pass-photo">
                <button type="button" class="pass-preview__face" aria-label=words("change-avatar", "Change profile photo") on:click=move |_| choose("pass-avatar-file")>
                    {move || face(form)}
                </button>
                <div class="pass-row-acts">
                    <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) on:click=move |_| choose("pass-avatar-file")>
                        {icon(Icon::Camera, "")}
                        {words("upload-photo", "Upload photo")}
                    </button>
                    <button
                        type="button"
                        data-slot="button" data-variant="danger" class=Variant::Danger.class(Size::Sm)
                        hidden=move || !(form.custom.get() || form.avatar_new.get())
                        disabled=move || form.submitting.get() || form.resetting.get()
                        on:click=move |_| reset_avatar(form, reset)
                    >
                        {icon(Icon::RotateCcw, "")}
                        {words("reset-avatar", "Reset")}
                    </button>
                </div>
            </div>
            <input
                id="pass-avatar-file"
                type="file"
                accept=PICTURES
                hidden
                aria-label=words("field-avatar-file", "Choose an avatar picture")
                on:change=move |event| {
                    if let Some(file) = picked(&event, form, MAX_AVATAR_MB, "avatar-size-error", "Avatar must be under {{maxMb}} MB") {
                        let crop = Crop { picture: file, aspect: 1.0, round: true, cover: false, out_width: None };
                        profile_crop::open(
                            crop,
                            Rc::new(move |cut: Blob| {
                                shown(form.avatar, &cut);
                                form.avatar_file.set_value(Some(cut));
                                form.avatar_new.set(true);
                            }),
                        );
                    }
                }
            />
        </div>
    }
}

fn sanitized(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
        .take(MAX_HANDLE)
        .collect()
}

/// Asks whether the handle is free, a moment after the typing stops. An answer for an older one is dropped.
fn check(form: Form, initial: StoredValue<Initial>, asked: StoredValue<u32>, value: String) {
    let turn = asked.get_value() + 1;
    asked.set_value(turn);
    form.handle.set(value.clone());
    form.status.set(Handle::Idle);
    set_timeout(
        move || {
            if asked.try_get_value() != Some(turn) {
                return;
            }
            let current = initial.with_value(|i| i.handle.clone().unwrap_or_default());
            if value.is_empty() || value == current {
                return form.status.set(Handle::Idle);
            }
            if value.len() < 3 || !value.starts_with(|c: char| c.is_ascii_lowercase()) {
                return form.status.set(Handle::Invalid);
            }
            form.status.set(Handle::Checking);
            spawn_local(async move {
                #[derive(Deserialize)]
                struct Said {
                    #[serde(default)]
                    available: bool,
                    reason: Option<String>,
                }
                let path = ["/api/handle/check?handle=", &value].concat();
                let said = api::get::<Said>(&path).await;
                if asked.try_get_value() != Some(turn) {
                    return;
                }
                form.status.set(match said {
                    Ok(Said { available: true, .. }) => Handle::Available,
                    Ok(Said { reason: Some(_), .. }) => Handle::Invalid,
                    Ok(_) => Handle::Taken,
                    Err(_) => Handle::Idle,
                });
            });
        },
        Duration::from_millis(400),
    );
}

fn identity(form: Form, initial: StoredValue<Initial>) -> impl IntoView {
    let asked = StoredValue::new(0);
    let changed = move || initial.with_value(|i| i.handle.clone().unwrap_or_default()) != form.handle.get();
    let cooldown = initial.with_value(|i| i.handle_cooldown_ms);
    let locked = cooldown > 0.0;
    let bad = move || changed() && matches!(form.status.get(), Handle::Taken | Handle::Invalid);
    let hint = move || {
        if cooldown > 0.0 {
            let days = (cooldown / 86_400_000.0).ceil() as usize;
            let t = use_t("feed");
            let left = if days <= 1 {
                t.s("cooldown-less-than-a-day", "less than a day").to_owned()
            } else {
                t.with("cooldown-days", "{{days}} days", &[("days", &days)]).into_owned()
            };
            return t
                .with("handle-cooldown", "You can change your handle again in {{cooldown}}", &[("cooldown", &left)])
                .into_owned();
        }
        match (changed(), form.status.get()) {
            (true, Handle::Available) => words("handle-available", "Handle is available"),
            (true, Handle::Taken) => words("handle-taken", "Handle is already taken"),
            (true, Handle::Invalid) => words(
                "handle-invalid-hint",
                "Use 3–20 lowercase letters, numbers, or underscores; start with a letter.",
            ),
            (true, Handle::Checking) => "…",
            _ => use_t("race-fixes").s(
                "handle-hint-30-days",
                "Used for mentions and your profile URL. You can change it once every 30 days, and the old one is held for 30 days.",
            ),
        }
        .to_owned()
    };
    let area = NodeRef::<leptos::html::Textarea>::new();
    view! {
        <div class="pass-field-group">
            {label("pass-name-field", words("display-name-label", "Display name"), None, Some(Signal::derive(move || {
                (MAX_NAME as i64 - form.name.get().encode_utf16().count() as i64).to_string()
            })))}
            <input
                id="pass-name-field"
                data-slot="input"
                class="pass-field"
                dir="auto"
                maxlength=MAX_NAME.to_string()
                placeholder=words("display-name-placeholder", "Your display name")
                aria-invalid=move || form.name.get().trim().is_empty().to_string()
                prop:value=move || form.name.get()
                on:input=move |event| form.name.set(event_target_value(&event))
            />
        </div>
        <div class="pass-field-group">
            {label("pass-handle-field", words("handle-label", "Handle"), None, Some(Signal::derive(move || {
                format!("{}/{MAX_HANDLE}", form.handle.get().len())
            })))}
            <div class="pass-handle-field" dir="ltr">
                <span aria-hidden="true">"@"</span>
                <input
                    id="pass-handle-field"
                    data-slot="input"
                    class="pass-field"
                    autocapitalize="none"
                    spellcheck="false"
                    disabled=locked
                    aria-invalid=move || bad().to_string()
                    prop:value=move || form.handle.get()
                    on:input=move |event| {
                        let value = sanitized(&event_target_value(&event));
                        // Written back even when nothing of the keystroke is kept.
                        if let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                            input.set_value(&value);
                        }
                        check(form, initial, asked, value);
                    }
                />
                <span data-state=move || match form.status.get() {
                    Handle::Available if changed() => "good",
                    _ if bad() => "bad",
                    _ => "",
                }>
                    {move || match form.status.get() {
                        Handle::Available if changed() => Some(icon(Icon::Check, "").into_any()),
                        Handle::Taken | Handle::Invalid if changed() => Some(icon(Icon::X, "").into_any()),
                        _ => None,
                    }}
                </span>
            </div>
            <p class="t-meta" role="status">{hint}</p>
        </div>
        <div class="pass-field-group">
            {label("pass-bio-field", words("bio-label", "Bio"), None, Some(Signal::derive(move || {
                (MAX_BIO as i64 - form.bio.get().encode_utf16().count() as i64).to_string()
            })))}
            <textarea
                id="pass-bio-field"
                node_ref=area
                data-slot="textarea"
                class="pass-field"
                dir="auto"
                rows="4"
                maxlength=MAX_BIO.to_string()
                placeholder=words("bio-placeholder", "Tell people what you make, play, or care about.")
                prop:value=move || form.bio.get()
                on:input=move |event| form.bio.set(event_target_value(&event))
            ></textarea>
            {emoji(form, area)}
            {assist(form)}
        </div>
    }
}

/// The emoji picker under the bio: what is picked goes where the caret is.
fn emoji(form: Form, area: NodeRef<leptos::html::Textarea>) -> impl IntoView {
    let open = RwSignal::new(false);
    let host = NodeRef::<leptos::html::Div>::new();
    let listeners: Held<Vec<Listener>> = StoredValue::new_local(Vec::new());
    let toggle = move |_| {
        let now = !open.get_untracked();
        open.set(now);
        let Some(host) = host.get_untracked() else { return };
        if !now || !listeners.with_value(Vec::is_empty) {
            return;
        }
        super::emoji_table::warm();
        let pick: Rc<dyn Fn(String)> = Rc::new(move |glyph: String| {
            let Some(area) = area.get_untracked() else { return };
            let area: HtmlTextAreaElement = area.unchecked_into();
            let value: Vec<u16> = area.value().encode_utf16().collect();
            let at = |end: Result<Option<u32>, _>| {
                end.ok().flatten().map_or(value.len(), |at| (at as usize).min(value.len()))
            };
            let (start, end) = (at(area.selection_start()), at(area.selection_end()));
            let added: Vec<u16> = glyph.encode_utf16().collect();
            let next: Vec<u16> = [&value[..start], &added, &value[end.max(start)..]].concat();
            if next.len() > MAX_BIO {
                return;
            }
            form.bio.set(String::from_utf16_lossy(&next));
            let caret = (start + added.len()) as u32;
            request_animation_frame(move || {
                let _ = area.focus();
                let _ = area.set_selection_range(caret, caret);
            });
        });
        spawn_local(async move {
            if let Ok(heard) = lazy::emoji(host.into(), pick).await {
                listeners.set_value(heard);
            }
        });
    };
    view! {
        <button
            type="button"
            class="pass-chip"
            aria-label=words("emoji-picker-open", "Add emoji")
            title=words("emoji-picker-open", "Add emoji")
            aria-expanded=move || open.get().to_string()
            on:click=toggle
        >
            {icon(Icon::Smile, "")}
        </button>
        <div class="pass-emoji" data-no-twemoji="true" hidden=move || !open.get()>
            <div node_ref=host></div>
        </div>
    }
}

/// "Write one for me": the draft takes the field's place, and what was there is offered back.
fn assist(form: Form) -> impl IntoView {
    let busy = RwSignal::new(None::<&'static str>);
    let previous = RwSignal::new(None::<String>);
    let run = move |tone: &'static str| {
        busy.set(Some(tone));
        spawn_local(async move {
            #[derive(Deserialize)]
            struct Draft {
                bio: Option<String>,
            }
            let body = json!({ "tone": tone, "maxChars": MAX_BIO });
            let said = api::post_within::<Draft>("/api/ai/bio", &body, AI_MS).await;
            // The editor may have been shut while the model wrote.
            let Some(was) = form.bio.try_get_untracked() else { return };
            match said {
                Ok(Draft { bio: Some(bio) }) if !bio.is_empty() => {
                    previous.set(Some(was));
                    form.bio.set(bio);
                }
                Ok(_) => {
                    toast::info(words(
                        "bio-not-enough",
                        "Post a few times first — there is nothing to write from yet.",
                    ));
                }
                Err(error) if error.status == 503 => {
                    toast::error(words("ai-unavailable", "AI assist is unavailable right now."));
                }
                Err(error) => {
                    toast::error(
                        refusal(&error).unwrap_or_else(|| words("bio-failed", "Could not write a bio").into()),
                    );
                }
            }
            busy.set(None);
        });
    };
    let tones = [
        ("friendly", words("bio-tone-friendly", "Friendly")),
        ("professional", words("bio-tone-professional", "Professional")),
        ("funny", words("bio-tone-funny", "Funny")),
    ];
    view! {
        <div class="pass-row-acts" role="group" aria-label=words("bio-assist-label", "Write my bio with AI")>
            <span class="t-meta">{icon(Icon::Sparkles, "")} " " {words("bio-assist-title", "Write one for me")}</span>
            {tones
                .into_iter()
                .map(|(tone, label)| {
                    view! {
                        <button
                            type="button"
                            data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)
                            disabled=move || busy.get().is_some()
                            aria-busy=move || (busy.get() == Some(tone)).then_some("true")
                            on:click=move |_| run(tone)
                        >
                            {label}
                        </button>
                    }
                })
                .collect_view()}
            <button
                type="button"
                data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)
                hidden=move || previous.with(Option::is_none)
                on:click=move |_| {
                    if let Some(was) = previous.get_untracked() {
                        form.bio.set(was);
                        previous.set(None);
                    }
                }
            >
                {words("bio-undo", "Undo")}
            </button>
        </div>
    }
}

fn text_field(
    of: &'static str,
    title: &'static str,
    value: RwSignal<String>,
    kind: &'static str,
    limit: Option<u32>,
    placeholder: &'static str,
) -> impl IntoView {
    view! {
        <div class="pass-field-group">
            {label(of, title, None, None)}
            <input
                id=of
                type=kind
                data-slot="input"
                class="pass-field"
                min=(kind == "number").then_some("0")
                inputmode=match kind {
                    "number" => "numeric",
                    "url" => "url",
                    _ => "text",
                }
                maxlength=limit.map(|l| l.to_string())
                placeholder=placeholder
                prop:value=move || value.get()
                on:input=move |event| value.set(event_target_value(&event))
            />
        </div>
    }
}

fn links(form: Form) -> impl IntoView {
    let t = use_t("feed");
    let add = move |_| {
        let id = form.next_link.get_value();
        form.next_link.set_value(id + 1);
        form.links.update(|links| links.push((id, RwSignal::new(String::new()), RwSignal::new(String::new()))));
    };
    let place = move |id: u32| form.links.with(|l| l.iter().position(|l| l.0 == id).unwrap_or(0) + 1);
    let said =
        move |id: u32, key: &str, english: &'static str| t.with(key, english, &[("count", &place(id))]).into_owned();
    view! {
        {text_field("pass-location", words("location-label", "Location"), form.location, "text", Some(100), words("location-placeholder", "Where are you based?"))}
        {text_field("pass-website", words("website-label", "Website"), form.website, "url", Some(200), "https://example.com")}
        <div class="pass-field-group">
            <div class="pass-label">
                <p class="t-label">{words("links-label", "Featured links")}</p>
                <span class="t-meta">{move || format!("{}/{MAX_LINKS}", form.links.with(Vec::len))}</span>
            </div>
            <For each=move || form.links.get() key=|link| link.0 let:link>
                {
                    let (id, name, url) = link;
                    view! {
                        <div class="pass-link">
                            <input
                                data-slot="input"
                                class="pass-field"
                                maxlength="30"
                                placeholder=words("link-label-placeholder", "Label")
                                aria-label=move || said(id, "link-label-aria", "Link {{count}} label")
                                prop:value=move || name.get()
                                on:input=move |event| name.set(event_target_value(&event))
                            />
                            <button
                                type="button"
                                class="pass-chip"
                                aria-label=move || said(id, "remove-link-aria", "Remove link {{count}}")
                                on:click=move |_| form.links.update(|links| links.retain(|l| l.0 != id))
                            >
                                {icon(Icon::Trash2, "")}
                            </button>
                            <input
                                type="url"
                                inputmode="url"
                                data-slot="input"
                                class="pass-field"
                                maxlength="200"
                                placeholder="https://example.com"
                                aria-label=move || said(id, "link-url-aria", "Link {{count}} URL")
                                prop:value=move || url.get()
                                on:input=move |event| url.set(event_target_value(&event))
                            />
                        </div>
                    }
                }
            </For>
            <button
                type="button"
                data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)
                hidden=move || { form.links.with(Vec::len) >= MAX_LINKS }
                on:click=add
            >
                {icon(Icon::Plus, "")}
                {words("add-link", "Add link")}
            </button>
        </div>
    }
}

/// A switch with its words, and a line under them.
fn switch(
    of: &'static str,
    title: &'static str,
    hint: Signal<Option<&'static str>>,
    value: RwSignal<bool>,
    off: Signal<bool>,
) -> impl IntoView {
    let on = move || value.get() && !off.get();
    view! {
        <div class="pass-switch">
            <div>
                <label class="t-label" for=of>{title}</label>
                <p class="t-meta" id=[of, "-hint"].concat()>{move || hint.get()}</p>
            </div>
            <span class="inline-flex shrink-0">
                <button
                    id=of
                    type="button"
                    role="switch"
                    data-slot="switch"
                    aria-checked=move || on().to_string()
                    aria-describedby=[of, "-hint"].concat()
                    disabled=move || off.get()
                    class=move || switch_class(on())
                    on:click=move |_| value.update(|v| *v = !*v)
                >
                    <span aria-hidden="true" class=move || thumb_class(on())></span>
                </button>
            </span>
        </div>
    }
}

/// The profile's song: what is chosen, or a search of Spotify.
fn song(form: Form) -> impl IntoView {
    let searching = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let results = RwSignal::new(Vec::<Track>::new());
    let loading = RwSignal::new(false);
    let asked = StoredValue::new(0u32);
    let typed = move |value: String| {
        query.set(value.clone());
        let turn = asked.get_value() + 1;
        asked.set_value(turn);
        set_timeout(
            move || {
                if asked.try_get_value() != Some(turn) {
                    return;
                }
                let value = value.trim().to_owned();
                if value.is_empty() {
                    return results.set(Vec::new());
                }
                loading.set(true);
                spawn_local(async move {
                    #[derive(Deserialize)]
                    struct Found {
                        #[serde(default)]
                        tracks: Vec<Track>,
                    }
                    let path = ["/api/spotify/search?q=", &String::from(js_sys::encode_uri_component(&value))].concat();
                    let found = api::get::<Found>(&path).await;
                    if asked.try_get_value() != Some(turn) {
                        return;
                    }
                    if let Ok(found) = found {
                        results.set(found.tracks);
                    }
                    loading.set(false);
                });
            },
            Duration::from_millis(300),
        );
    };
    let stop = move || {
        searching.set(false);
        query.set(String::new());
        results.set(Vec::new());
        loading.set(false);
    };
    let art = |src: Option<String>| match src {
        Some(src) => view! { <img src=src alt="" width="40" height="40" /> }.into_any(),
        None => icon(Icon::Music2, "").into_any(),
    };
    view! {
        <p class="t-label">{words("profile-song", "Profile Song")}</p>
        {move || {
            let chosen = form.song.get();
            match chosen {
                Some(track) if !searching.get() => {
                    view! {
                        <div class="pass-track">
                            {art(track.album_art.clone())}
                            <span><b>{track.title.clone()}</b> <span class="t-meta">{track.artist.clone()}</span></span>
                            <button type="button" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm) on:click=move |_| searching.set(true)>
                                {words("change", "Change")}
                            </button>
                            <button type="button" class="pass-chip" aria-label=words("remove-song", "Remove song") title=words("remove-song", "Remove song") on:click=move |_| form.song.set(None)>
                                {icon(Icon::X, "")}
                            </button>
                        </div>
                    }
                        .into_any()
                }
                None if !searching.get() => {
                    view! {
                        <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) on:click=move |_| searching.set(true)>
                            {icon(Icon::Music2, "")}
                            {words("add-profile-song", "Add a profile song")}
                        </button>
                    }
                        .into_any()
                }
                chosen => {
                    let now = chosen.map(|t| t.id);
                    view! {
                        <button
                            type="button"
                            data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)
                            hidden=now.is_none()
                            on:click=move |_| stop()
                        >
                            {words("cancel", "Cancel")}
                        </button>
                        <input
                            type="search"
                            data-slot="input"
                            class="pass-field"
                            autofocus
                            aria-label=words("field-search-songs", "Search for a song")
                            placeholder=words("search-for-a-song", "Search for a song...")
                            on:input=move |event| typed(event_target_value(&event))
                        />
                        <p class="t-meta" role="status">
                            {move || {
                                if loading.get() {
                                    Some(words("searching", "Searching..."))
                                } else if results.with(Vec::is_empty) && !query.get().trim().is_empty() {
                                    Some(words("no-songs-found", "No songs found"))
                                } else {
                                    None
                                }
                            }}
                        </p>
                        <ul class="pass-tracks" hidden=move || loading.get()>
                            {move || {
                                results
                                    .get()
                                    .into_iter()
                                    .map(|track| {
                                        let on = now.as_deref() == Some(track.id.as_str());
                                        let (title, artist, src) = (track.title.clone(), track.artist.clone(), track.album_art.clone());
                                        view! {
                                            <li>
                                                <button
                                                    type="button"
                                                    class="pass-track"
                                                    aria-pressed=on.to_string()
                                                    on:click=move |_| {
                                                        stop();
                                                        form.song.set(Some(track.clone()));
                                                    }
                                                >
                                                    {art(src)}
                                                    <span><b>{title}</b> <span class="t-meta">{artist}</span></span>
                                                    {on.then(|| icon(Icon::Check, ""))}
                                                </button>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </ul>
                    }
                        .into_any()
                }
            }
        }}
    }
}

fn creator(form: Form, was: StoredValue<Value>, dialog: Held<Rc<RefCell<Option<Dialog>>>>) -> impl IntoView {
    let cosmetics = move |_| {
        spawn_local(async move {
            if !may_discard(form.dirty(was)).await {
                return;
            }
            if let Some(open) = dialog.get_value().borrow().clone() {
                open.close();
            }
            stay::go(&super::localized("/settings/profile"));
        });
    };
    let marks = use_t("supporter-marks");
    view! {
        <section class="pass-field-group">
            <h3>{words("creator-support", "Creator support")}</h3>
            <div class="pass-two">
                {text_field("pass-tip-goal", words("monthly-tip-goal", "Monthly tip goal"), form.tip_goal, "number", None, "1000")}
                {text_field("pass-price", words("membership-price-short", "Membership / month"), form.price, "number", None, "500")}
            </div>
            {text_field("pass-tip-label", words("tip-goal-name", "Goal name"), form.tip_label, "text", Some(80), words("tip-goal-label-placeholder", "New microphone fund"))}
        </section>
        <section class="pass-field-group">
            {switch(
                "pass-marks-switch",
                marks.s("show-supporter-marks", "Show supporter marks on replies"),
                Signal::stored(Some(marks.s("show-supporter-marks-hint", "Only you see a Supporter mark, beside replies to your posts from your active supporters."))),
                form.marks,
                Signal::stored(false),
            )}
        </section>
        <section class="pass-field-group">
            <h3>{words("profile-soundtrack", "Profile soundtrack")}</h3>
            {song(form)}
        </section>
        <section class="pass-field-group">
            <h3>{words("profile-look", "Profile look")}</h3>
            <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) on:click=cosmetics>
                {icon(Icon::Palette, "")}
                {words("profile-cosmetics-title", "Profile customization")}
            </button>
        </section>
    }
}

fn privacy(form: Form) -> impl IntoView {
    let requests = use_t("message-requests");
    let follows = use_t("follow-list-privacy");
    let closed = Signal::derive(move || form.dm.get() == "EVERYONE");
    let hint = Signal::derive(move || {
        Some(if closed.get() {
            use_t("message-requests")
                .s("switch-hint-everyone", "Available when only people you follow, or nobody, can message you.")
        } else {
            use_t("message-requests").s(
                "switch-hint",
                "Someone who cannot message you may send one text message. It waits in Requests, with no notification, until you accept or decline.",
            )
        })
    });
    let option = move |value: &'static str, label: &'static str| {
        view! { <option value=value selected=move || form.dm.get() == value>{label}</option> }
    };
    let choice = move |value: &'static str, label: &'static str| {
        view! {
            <label class="pass-radio">
                <input
                    type="radio"
                    name="profile-follow-list-visibility"
                    value=value
                    prop:checked=move || form.follows.get() == value
                    on:change=move |_| form.follows.set(value.to_owned())
                />
                <span>{label}</span>
            </label>
        }
    };
    view! {
        <section class="pass-field-group">
            {switch(
                "pass-likes-switch",
                words("show-liked-posts", "Show liked posts"),
                Signal::stored(None),
                form.show_likes,
                Signal::stored(false),
            )}
        </section>
        <section class="pass-field-group">
            <h3>{words("direct-messages", "Direct messages")}</h3>
            {label("pass-dm", words("dm-privacy-label", "Who can message you"), None, None)}
            <select id="pass-dm" class="pass-field" on:change=move |event| form.dm.set(event_target_value(&event))>
                {option("EVERYONE", words("dm-everyone", "Everyone"))}
                {option("FOLLOWERS", words("dm-followers", "People I follow"))}
                {option("NONE", words("dm-none", "Nobody"))}
            </select>
            {switch(
                "pass-requests-switch",
                requests.s("switch-label", "Let others send message requests"),
                hint,
                form.requests,
                closed,
            )}
        </section>
        <fieldset class="pass-field-group">
            <legend>
                <b>{follows.s("legend", "Who can see your followers and following")}</b>
                <span class="t-meta">{follows.s("counts-stay-visible", "Your counts stay visible")}</span>
            </legend>
            {choice("everyone", follows.s("everyone", "Everyone"))}
            {choice("mutuals", follows.s("mutuals", "People I follow back"))}
            {choice("me", follows.s("me", "Only me"))}
        </fieldset>
    }
}
