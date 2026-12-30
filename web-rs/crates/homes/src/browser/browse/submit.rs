//! The post form: the four steps, the yard sign painted from the fields, the photos and the post itself. The fields
//! are the state; the photos are kept here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{api, dom, stay};
use site_ui::islands::{dialogs, toast};
use site_ui::ui::button::GHOST_ICON_SM;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlDialogElement, KeyboardEvent};

use super::location::{self, Calls, Place};
use super::sign::{self, Draft};
use super::{
    attr, checked, confirmed, encoded, failed, field, on, pressed, set_hidden, set_text, set_value, value, word, words,
};

const STEPS: [&str; 4] = ["what", "where", "photos", "review"];
const MAX: usize = 8;

#[derive(Default, Clone)]
struct Photo {
    url: String,
    ai: bool,
    alt: String,
}

struct Form {
    root: Element,
    words: Value,
    photo_words: Value,
    sign_words: sign::Words,
    photos: RefCell<Vec<Photo>>,
    step: Cell<usize>,
    coords: RefCell<Option<(f64, f64)>>,
    uploading: Cell<bool>,
    posting: Cell<bool>,
    said: Cell<Option<TimeoutHandle>>,
}

impl Form {
    fn get(&self, id: &str) -> String {
        dom::find::<Element>(&self.root, &format!("#{id}")).map(|e| value(&e)).unwrap_or_default()
    }

    fn rent(&self) -> bool {
        dom::find::<Element>(&self.root, "[data-type][aria-selected=\"true\"]")
            .is_none_or(|t| attr(&t, "data-type") == "RENT")
    }

    fn amenities(&self) -> Vec<String> {
        dom::all::<Element>(&self.root, "[data-amenity][aria-pressed=\"true\"]")
            .iter()
            .map(|a| attr(a, "data-amenity"))
            .collect()
    }

    fn pets(&self) -> bool {
        dom::find::<Element>(&self.root, "#pets").is_some_and(|p| checked(&p))
    }

    /// A photo that is not the member's own on this site: marked here, refused by the server.
    fn foreign(&self, url: &str) -> bool {
        let member = attr(&self.root, "data-member");
        let owned =
            |prefix: &str| url.split_once(prefix).is_some_and(|(_, name)| name.starts_with(&format!("{member}-")));
        !member.is_empty() && !owned("/api/feed/image/") && !owned("/rmharks/")
    }

    fn paint_sign(&self) {
        let (price, beds, baths) = (self.get("price"), self.get("beds"), self.get("baths"));
        let (city, state, title) = (self.get("city"), self.get("state"), self.get("title"));
        let poster = attr(&self.root, "data-poster");
        let rent = self.rent();
        let draft = Draft {
            rent,
            price: &price,
            beds: &beds,
            baths: &baths,
            city: &city,
            state: &state,
            title: &title,
            poster: &poster,
        };
        let s = sign::sign(&draft, &self.sign_words);
        let kind = self.get("property-type");
        let (letter, fill) = match kind.as_str() {
            "APARTMENT" => ("A", "#e9a79a"),
            "HOUSE" => ("H", "#ecd472"),
            "CONDO" => ("C", "#a9c4d6"),
            "TOWNHOUSE" => ("T", "#a9c4d6"),
            _ => ("R", "#c9c5bd"),
        };
        let Some(poster_box) = dom::find::<Element>(&self.root, ".sg-poster") else { return };
        let text = |name: &str, to: &str| set_text(&poster_box, &format!("[data-sign=\"{name}\"]"), to);
        text("head", &s.head);
        text("price", &s.price);
        text("mo", &s.mo);
        text("title", &s.title);
        text("rooms", &s.rooms);
        text("place", &s.place);
        text("poster", &s.poster);
        text("letter", letter);
        let kind_word = dom::find::<Element>(&self.root, "#property-type option:checked")
            .and_then(|o| o.text_content())
            .unwrap_or_default();
        text("kind", &kind_word.to_uppercase());
        if let Some(flag) = dom::find::<Element>(&poster_box, "[data-sign=\"flag\"]") {
            dom::set_attr(&flag, "fill", Some(fill));
        }
        let blanks =
            [("price", !s.has_price), ("rooms", s.no_rooms), ("place", city.is_empty()), ("poster", poster.is_empty())];
        for (name, blank) in blanks {
            if let Some(line) = dom::find::<Element>(&poster_box, &format!("[data-sign=\"{name}\"]")) {
                let _ = line.class_list().toggle_with_force("is-blank", blank);
            }
        }
        if let Some(line) = dom::find::<Element>(&poster_box, "[data-sign=\"price\"]") {
            dom::set_attr(&line, "x", Some(if rent { "172" } else { "200" }));
            dom::set_attr(&line, "data-fit", Some(if rent { "124,56,236" } else { "124,56,320" }));
        }
        fit(&poster_box);
        if let Some(taped) = dom::find::<Element>(&poster_box, "[data-taped]") {
            let html: String = self
                .photos
                .borrow()
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, photo)| {
                    let (turn, at, x) = [(-4, 76, 40), (3, 200, 164), (-2, 324, 288)][i];
                    format!(
                        r#"<g class="sg-taped" transform="rotate({turn} {at} 548)"><rect x="{x}" y="512" width="72" height="54" class="sg-photo-frame"></rect><image href="{}" x="{}" y="515" width="66" height="48" preserveAspectRatio="xMidYMid slice"></image><rect x="{}" y="504" width="24" height="12" class="sg-tape"></rect></g>"#,
                        dom::esc(&photo.url),
                        x + 3,
                        x + 24,
                    )
                })
                .collect();
            taped.set_inner_html(&html);
        }
        // The strip a phone shows instead of the sign.
        set_text(&self.root, ".sg-strip-head", &s.head);
        set_text(
            &self.root,
            ".sg-strip-price",
            &if s.has_price { format!("{}{}", s.price, s.mo) } else { s.price.clone() },
        );
        if let Some(line) = dom::find::<Element>(&poster_box, "[data-said]") {
            if let Some(timer) = self.said.take() {
                timer.clear();
            }
            self.said.set(super::after(600, move || line.set_text_content(Some(&s.said))));
        }
    }

    fn paint_review(&self) {
        let w = |key: &str| word(&self.words, key);
        let text = |id: &str| self.get(id);
        let dash = |value: String| if value.is_empty() { "—".to_owned() } else { value };
        let rent = self.rent();
        let kind = dom::find::<Element>(&self.root, "#property-type option:checked")
            .and_then(|o| o.text_content())
            .unwrap_or_default();
        let beds = text("beds");
        let rooms = if beds == "0" { w("studio") } else { w("beds").replace("{{n}}", &beds) };
        let sqft = text("sqft");
        let sqft = if sqft.is_empty() { String::new() } else { format!(", {sqft} sqft") };
        let mut amenities = self.amenities();
        if self.pets() {
            amenities.push(w("pets"));
        }
        let place = [text("city"), text("state"), text("zip")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let place = [text("address"), place].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let price = text("price");
        let count = self.photos.borrow().len();
        let photos = if count == 1 {
            w("photo").replace("{{count}}", "1")
        } else {
            w("photos").replace("{{count}}", &count.to_string())
        };
        let rows = [
            ("type", format!("{}, {kind}", w(if rent { "forRent" } else { "forSale" }))),
            ("title", dash(text("title"))),
            ("price", if price.is_empty() { "—".to_owned() } else { format!("${price}") }),
            ("rooms", format!("{rooms}, {}{sqft}", w("baths").replace("{{n}}", &text("baths")))),
            ("desc", dash(text("description"))),
            ("amen", dash(amenities.join(", "))),
            ("where", dash(place)),
            ("avail", dash(text("avail"))),
            ("photos", photos),
        ];
        for (row, said) in rows {
            set_text(&self.root, &format!("[data-row=\"{row}\"]"), &said);
        }
    }

    fn painted(&self) {
        self.paint_sign();
        self.paint_review();
    }

    fn error(&self, message: Option<&str>) {
        if let Some(line) = dom::find::<Element>(&self.root, "[data-error]") {
            line.set_text_content(message);
            set_hidden(&line, message.is_none());
        }
    }

    fn step(&self, to: usize) {
        self.step.set(to);
        for (i, id) in STEPS.iter().enumerate() {
            if let Some(panel) = dom::find::<Element>(&self.root, &format!("#sg-p-{id}")) {
                set_hidden(&panel, i != to);
            }
        }
        for button in dom::all::<Element>(&self.root, ".sg-step") {
            let on = attr(&button, "data-step") == STEPS[to];
            dom::set_attr(&button, "aria-current", on.then_some("step"));
        }
        super::show(&self.root, "[data-back]", to > 0);
        super::show(&self.root, "[data-next]", to < 3);
        super::show(&self.root, "[data-post]", to == 3);
        if to < 3
            && let Some(next) = dom::find::<Element>(&self.root, &format!(".sg-step[data-step=\"{}\"]", STEPS[to + 1]))
        {
            set_text(
                &self.root,
                "[data-next]",
                &word(&self.words, "next").replace("{{step}}", &attr(&next, "data-name")),
            );
        }
        // The board settles again.
        if let Some(board) = dom::find::<Element>(&self.root, ".sg-poster .sg-board")
            && let Ok(copy) = board.clone_node_with_deep(true)
        {
            let _ = board.replace_with_with_node_1(&copy);
        }
    }

    /// Back and Next: a step, from the top of the page.
    fn go(&self, by: isize) {
        self.error(None);
        self.step((self.step.get() as isize + by).clamp(0, 3) as usize);
        window().scroll_to_with_x_and_y(0.0, 0.0);
    }

    fn icon(&self, name: &str) -> String {
        dom::find::<web_sys::HtmlTemplateElement>(&self.root, "[data-icons]")
            .and_then(|t| t.content().query_selector(&format!("[data-i=\"{name}\"]")).ok().flatten())
            .map(|i| i.inner_html())
            .unwrap_or_default()
    }

    fn undescribed(&self) -> usize {
        self.photos.borrow().iter().filter(|p| p.alt.trim().is_empty()).count()
    }

    fn described(&self) {
        let Some(line) = dom::find::<Element>(&self.root, "[data-slot=\"homes-photo-alt-count\"]") else { return };
        let (total, missing) = (self.photos.borrow().len(), self.undescribed());
        set_hidden(&line, total == 0);
        let said = match missing {
            0 => word(&self.photo_words, "allDescribed"),
            1 => word(&self.photo_words, "undescribed_one"),
            n => site_ui::i18n::use_t("listing-photo-alt")
                .count(
                    "undescribed-count",
                    "{{count}} photo has no description.",
                    "{{count}} photos have no description.",
                    n,
                )
                .into_owned(),
        };
        line.set_text_content(Some(&said));
    }

    fn tiles(&self) {
        let Some(grid) = dom::find::<Element>(&self.root, "[data-tiles]") else { return };
        let photos = self.photos.borrow();
        let w = |key: &str| dom::esc(&word(&self.photo_words, key)).to_string();
        let round = "rounded-full bg-site-media-scrim-strong text-site-media-ink hover:bg-site-media-scrim-hover";
        let mut html: String = photos
            .iter()
            .enumerate()
            .map(|(i, photo)| {
                let foreign = self.foreign(&photo.url);
                let border = if foreign { "border-site-danger" } else { "border-site-border" };
                let cover = if i == 0 {
                    format!(r#"<span class="absolute left-1 top-1 inline-flex items-center gap-1 rounded-full bg-site-media-scrim-strong px-1.5 py-0.5 text-micro font-medium text-site-media-ink">{} {}</span>"#, self.icon("star"), w("cover"))
                } else {
                    String::new()
                };
                let ai = if photo.ai {
                    format!(r#"<span class="absolute bottom-1 left-1 inline-flex items-center gap-1 rounded-full bg-site-accent/90 px-1.5 py-0.5 text-micro font-semibold text-site-accent-fg">{} AI</span>"#, self.icon("ai"))
                } else {
                    String::new()
                };
                let make = if i == 0 {
                    String::new()
                } else {
                    format!(r#"<button type="button" class="{GHOST_ICON_SM} {round}" data-cover="{i}" aria-label="Make cover photo" title="Make cover photo">{}</button>"#, self.icon("make"))
                };
                let refused = if foreign {
                    format!(r#"<p role="alert" class="t-meta mt-1.5 text-site-danger" data-slot="homes-photo-not-site">{}</p>"#, w("notSite"))
                } else {
                    String::new()
                };
                let position = w("position").replace("{{index}}", &(i + 1).to_string()).replace("{{total}}", &photos.len().to_string());
                format!(
                    r#"<div class="min-w-0"><div class="group relative aspect-square overflow-hidden rounded-site-sm border bg-site-bg-subtle {border}"><img src="{url}" alt="{alt}" class="h-full w-full object-cover">{cover}{ai}<div class="absolute inset-0 flex items-start justify-end gap-1 p-1 transition-opacity sm:opacity-0 sm:group-hover:opacity-100 sm:group-focus-within:opacity-100">{make}<button type="button" class="{GHOST_ICON_SM} {round}" data-remove-photo="{i}" aria-label="Remove photo" title="Remove photo">{x}</button></div></div>{refused}<p id="alt-pos-{i}" class="t-meta mt-1.5">{position}</p><label for="alt-{i}" class="t-label mt-1 block">{describe}</label><textarea data-slot="textarea" dir="auto" id="alt-{i}" maxlength="1000" data-alt="{i}" aria-describedby="alt-pos-{i}" placeholder="{example}" class="flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text mt-1 min-h-20">{alt}</textarea></div>"#,
                    url = dom::esc(&photo.url),
                    alt = dom::esc(&photo.alt),
                    x = self.icon("x"),
                    describe = w("describe"),
                    example = w("example"),
                )
            })
            .collect();
        if photos.len() < MAX {
            let inner = if self.uploading.get() {
                self.icon("busy")
            } else {
                format!(r#"{}<span class="text-xs">Upload</span>"#, self.icon("add"))
            };
            let disabled = if self.uploading.get() { " disabled" } else { "" };
            html += &format!(
                r#"<button type="button" data-upload{disabled} class="flex aspect-square flex-col items-center justify-center gap-1 rounded-site-sm border border-dashed border-site-border text-site-text-muted transition-colors hover:border-site-accent/50 hover:text-site-text disabled:opacity-50">{inner}</button>"#
            );
        }
        grid.set_inner_html(&html);
        for selector in ["[data-generate]", "#ai-prompt"] {
            if let Some(control) = dom::find::<Element>(&self.root, selector) {
                dom::set_attr(&control, "disabled", (photos.len() >= MAX).then_some(""));
            }
        }
        drop(photos);
        self.described();
    }

    fn photos_changed(&self) {
        self.tiles();
        self.painted();
    }

    fn add(&self, url: String, ai: bool) {
        let mut photos = self.photos.borrow_mut();
        if photos.len() < MAX {
            photos.push(Photo { url, ai, alt: String::new() });
        }
    }
}

/// `FitText`: a line of lettering that shrinks until it fits.
fn fit(sign: &Element) {
    for line in dom::all::<Element>(sign, "[data-fit]") {
        let sizes: Vec<f64> = attr(&line, "data-fit").split(',').map(dom::parsed).collect();
        let [base, min, max] = sizes[..] else { continue };
        let _ = line.set_attribute("font-size", &dom::number(base));
        let width = js_sys::Reflect::get(&line, &"getComputedTextLength".into())
            .ok()
            .and_then(|f| js_sys::Function::from(f).call0(&line).ok())
            .and_then(|w| w.as_f64())
            .unwrap_or(0.0);
        if width > max {
            let _ = line.set_attribute("font-size", &dom::number((base * max / width).floor().max(min)));
        }
    }
}

/// Best-effort city and state from a place's label.
fn city_state(label: &str) -> (String, String) {
    let tokens: Vec<&str> = label
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .filter(|t| !t.eq_ignore_ascii_case("united states") && !t.eq_ignore_ascii_case("usa"))
        .filter(|t| !(t.len() >= 4 && t.bytes().all(|b| b.is_ascii_digit())))
        .collect();
    let Some(state) = tokens.last() else { return Default::default() };
    let first = tokens[0];
    let city = if first.starts_with(|c: char| c.is_ascii_digit()) {
        tokens.get(1).copied().unwrap_or_default()
    } else {
        first
    };
    (city.to_owned(), (*state).to_owned())
}

fn upload(form: &Rc<Form>, input: &Element) {
    let files = field(input, "files");
    if !files.is_truthy() {
        return;
    }
    let files: web_sys::FileList = files.unchecked_into();
    let left = MAX.saturating_sub(form.photos.borrow().len());
    if files.length() == 0 {
        return;
    }
    if left == 0 {
        toast::error("You can add up to 8 photos.");
        return;
    }
    let chosen: Vec<web_sys::File> = (0..files.length()).filter_map(|i| files.get(i)).take(left).collect();
    set_value(input, "");
    form.uploading.set(true);
    form.tiles();
    let form = form.clone();
    leptos::task::spawn_local(async move {
        let mut got = Vec::new();
        let mut refused = None;
        // The endpoint takes four files a request.
        for chunk in chosen.chunks(4) {
            let Ok(data) = web_sys::FormData::new() else { break };
            for file in chunk {
                let _ = data.append_with_blob("images", file);
            }
            match api::raw("POST", "/api/rmharks/image", Some(JsValue::from(data)), &[], None).await {
                Ok(answer) if answer.ok() => {
                    got.extend(
                        answer.body["urls"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_owned),
                    );
                }
                Ok(answer) => refused = Some(answer.body["error"].as_str().unwrap_or("Upload failed").to_owned()),
                Err(_) => refused = Some("Upload failed".to_owned()),
            }
            if refused.is_some() {
                break;
            }
        }
        form.uploading.set(false);
        match refused {
            Some(message) => {
                toast::error(message);
            }
            None => got.into_iter().for_each(|url| form.add(url, false)),
        }
        form.photos_changed();
    });
}

fn generate(form: &Rc<Form>, button: Element) {
    let prompt = form.get("ai-prompt").trim().to_owned();
    if prompt.chars().count() < 3 {
        toast::error("Describe the photo you want to generate.");
        return;
    }
    if form.photos.borrow().len() >= MAX {
        toast::error("You can add up to 8 photos.");
        return;
    }
    dom::set_attr(&button, "disabled", Some(""));
    dom::set_attr(&button, "aria-busy", Some("true"));
    let form = form.clone();
    leptos::task::spawn_local(async move {
        // As long as `AI_IMAGE_TIMEOUT_MS`.
        match api::post_within::<Value>("/api/homes/ai-image", &json!({ "prompt": prompt }), 240_000).await {
            Ok(answer) if answer["url"].is_string() => {
                form.add(answer["url"].as_str().unwrap_or_default().to_owned(), true);
                if let Some(area) = dom::find::<Element>(&form.root, "#ai-prompt") {
                    set_value(&area, "");
                }
                toast::success("Image generated");
                form.photos_changed();
            }
            Ok(_) => {
                toast::error("Could not generate an image.");
            }
            Err(error) => failed(&error, "Could not generate an image."),
        }
        dom::set_attr(&button, "disabled", None);
        dom::set_attr(&button, "aria-busy", None);
    });
}

async fn post(form: Rc<Form>) {
    let w = |key: &str| word(&form.words, key);
    let fail = |step: usize, message: String| {
        form.step(step);
        form.error(Some(&message));
    };
    let price = form.get("price").trim().parse::<f64>().unwrap_or(0.0);
    let (title, description) = (form.get("title").trim().to_owned(), form.get("description").trim().to_owned());
    let (city, state) = (form.get("city").trim().to_owned(), form.get("state").trim().to_owned());
    if title.chars().count() < 3 {
        return fail(0, w("eTitle"));
    }
    if description.chars().count() < 10 {
        return fail(0, w("eDesc"));
    }
    if !(price.is_finite() && price > 0.0) {
        return fail(0, w("ePrice"));
    }
    if city.is_empty() || state.is_empty() {
        return fail(1, w("eCity"));
    }
    let photos = form.photos.borrow().clone();
    if photos.is_empty() {
        return fail(2, w("ePhoto"));
    }
    if photos.iter().any(|p| form.foreign(&p.url)) {
        return fail(2, w("eNotSite"));
    }
    let missing = form.undescribed();
    if missing > 0 {
        let asks = api::get::<Value>("/api/settings/alt-text").await;
        if asks.is_ok_and(|s| s["requireAltText"].as_bool() == Some(true)) {
            let t = site_ui::i18n::use_t("listing-photo-alt");
            let question = dialogs::Confirm {
                title: t
                    .count(
                        "save-reminder",
                        "{{count}} photo has no description. Save anyway?",
                        "{{count}} photos have no description. Save anyway?",
                        missing,
                    )
                    .into_owned(),
                description: Some(w("saveReminderHint")),
                confirm_label: Some(w("saveAnyway")),
                cancel_label: Some(w("keepEditing")),
                danger: false,
            };
            if !confirmed(question).await {
                return;
            }
        }
    }
    let number = |id: &str| form.get(id).parse::<f64>().unwrap_or(0.0);
    let text = |id: &str| Some(form.get(id).trim().to_owned()).filter(|s| !s.is_empty());
    let available = text("avail").and_then(|day| {
        let date = js_sys::Date::new(&day.into());
        date.get_time().is_finite().then(|| String::from(date.to_iso_string()))
    });
    let mut body = json!({
        "listingType": if form.rent() { "RENT" } else { "SALE" },
        "propertyType": form.get("property-type"),
        "title": title,
        "description": description,
        "price": price,
        "beds": number("beds") as i64,
        "baths": number("baths"),
        "sqft": text("sqft").and_then(|s| s.parse::<f64>().ok()),
        "address": text("address"),
        "city": city,
        "state": state,
        "postalCode": text("zip"),
        "amenities": form.amenities(),
        "petsAllowed": form.pets(),
        "availableFrom": available,
        "images": photos.iter().map(|p| p.url.as_str()).collect::<Vec<_>>(),
        "aiImages": photos.iter().filter(|p| p.ai).map(|p| p.url.as_str()).collect::<Vec<_>>(),
        "imageAlts": photos.iter().map(|p| p.alt.trim()).collect::<Vec<_>>(),
    });
    if let Some((lat, lng)) = *form.coords.borrow() {
        body["lat"] = json!(lat);
        body["lng"] = json!(lng);
    }
    if form.posting.replace(true) {
        return;
    }
    let button = dom::find::<Element>(&form.root, "[data-post]");
    if let Some(button) = &button {
        dom::set_attr(button, "disabled", Some(""));
        dom::set_attr(button, "aria-busy", Some("true"));
    }
    form.error(None);
    let id = attr(&form.root, "data-homes-submit");
    let (method, path) = if id.is_empty() {
        ("POST", "/api/homes/listings".to_owned())
    } else {
        ("PATCH", format!("/api/homes/listings/{}", encoded(&id)))
    };
    match api::send::<Value>(method, &path, &body).await {
        Ok(answer) => {
            toast::success(if id.is_empty() { "Listing posted" } else { "Listing updated" });
            let to = if id.is_empty() { answer["id"].as_str().unwrap_or_default().to_owned() } else { id };
            stay::go(&format!("/homes/listing/{}", encoded(&to)));
        }
        Err(error) => {
            form.error(Some(error.message.as_deref().unwrap_or("Could not save listing")));
            form.posting.set(false);
            if let Some(button) = &button {
                dom::set_attr(button, "disabled", None);
                dom::set_attr(button, "aria-busy", None);
            }
        }
    }
}

pub fn run(root: Element) {
    let words = words(&root, "data-words");
    let Some(uploader) = dom::find::<Element>(&root, "[data-uploader]") else { return };
    let given: Value = super::words(&uploader, "data-photos");
    let list = |key: &str| {
        given[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_str().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    let (ai, alts) = (list("aiImages"), list("alts"));
    let photos = list("images")
        .into_iter()
        .enumerate()
        .map(|(i, url)| Photo { ai: ai.contains(&url), alt: alts.get(i).cloned().unwrap_or_default(), url })
        .collect();
    let coords = root
        .get_attribute("data-lat")
        .zip(root.get_attribute("data-lng"))
        .map(|(lat, lng)| (dom::parsed(&lat), dom::parsed(&lng)));
    let form = Rc::new(Form {
        sign_words: serde_json::from_value(words["sign"].clone()).unwrap_or_default(),
        photo_words: super::words(&uploader, "data-words"),
        words,
        root: root.clone(),
        photos: RefCell::new(photos),
        step: Cell::new(0),
        coords: RefCell::new(coords),
        uploading: Cell::new(false),
        posting: Cell::new(false),
        said: Cell::new(None),
    });
    form.tiles();
    form.painted();
    // The faces may load after the first fit.
    {
        let form = form.clone();
        if let Ok(ready) = js_sys::Reflect::get(&field(&document(), "fonts"), &"ready".into()) {
            leptos::task::spawn_local(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(ready)).await;
                if let Some(sign) = dom::find::<Element>(&form.root, ".sg-poster") {
                    fit(&sign);
                }
            });
        }
    }
    {
        let available = root.clone();
        leptos::task::spawn_local(async move {
            if let Ok(answer) = api::get::<Value>("/api/homes/ai-image").await
                && answer["available"].as_bool() == Some(true)
            {
                super::show(&available, "[data-ai-toggle]", true);
            }
        });
    }
    if let Some(host) = dom::find::<Element>(&root, "[data-location]") {
        let (typed, chosen) = (form.clone(), form.clone());
        location::wire(
            host,
            Calls {
                typed: Box::new(move || {
                    typed.coords.borrow_mut().take();
                    typed.paint_review();
                }),
                chosen: Box::new(move |place: &Place| {
                    *chosen.coords.borrow_mut() = Some((place.lat, place.lng));
                    let (city, state) = city_state(&place.label);
                    for (id, to) in [("city", city), ("state", state)] {
                        if let Some(input) = dom::find::<Element>(&chosen.root, &format!("#{id}"))
                            && value(&input).is_empty()
                            && !to.is_empty()
                        {
                            set_value(&input, &to);
                        }
                    }
                    chosen.painted();
                }),
                // Enter in the field goes to the next step, as the form's own submit does.
                submit: Box::new({
                    let form = form.clone();
                    move || form.go(1)
                }),
            },
        );
    }

    let at = form.clone();
    on(&root, "input", move |event| {
        if let Some(area) = pressed(&event, "[data-alt]") {
            if let Ok(i) = attr(&area, "data-alt").parse::<usize>()
                && let Some(photo) = at.photos.borrow_mut().get_mut(i)
            {
                photo.alt = value(&area);
            }
            at.described();
        } else {
            at.painted();
        }
    });
    let at = form.clone();
    on(&root, "change", move |event| {
        if let Some(input) = pressed(&event, "input[type=\"file\"]") {
            upload(&at, &input);
        } else {
            at.painted();
        }
    });
    if let Some(element) = dom::find::<Element>(&root, "form") {
        let at = form.clone();
        on(&element, "submit", move |event| {
            event.prevent_default();
            // Enter on an earlier step goes to the next one; only the review posts.
            if at.step.get() < 3 {
                at.go(1);
                return;
            }
            at.error(None);
            leptos::task::spawn_local(post(at.clone()));
        });
    }
    on(&root, "keydown", move |event| {
        let Some(tab) = pressed(&event, "[role=\"tab\"]") else { return };
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if matches!(key.as_str(), "ArrowLeft" | "ArrowRight" | "Home" | "End") {
            event.prevent_default();
            let other = tab.next_element_sibling().or_else(|| tab.previous_element_sibling());
            if let Some(other) = other {
                dom::focus(&other);
                other.unchecked_ref::<web_sys::HtmlElement>().click();
            }
        }
    });
    if let Some(dialog) = dom::find::<HtmlDialogElement>(&root, "dialog.sg-dialog") {
        let shut = dialog.clone();
        on(&dialog, "close", move |_| {
            if let Some(copy) = dom::find::<Element>(&shut, "[data-sign-copy]") {
                copy.set_inner_html("");
            }
        });
    }
    let at = form.clone();
    on(&root, "click", move |event| {
        if let Some(tab) = pressed(&event, "[data-type]") {
            for other in dom::all::<Element>(&at.root, "[data-type]") {
                let on = other == tab;
                let flag = if on { "true" } else { "false" };
                dom::set_attr(&other, "aria-selected", Some(flag));
                dom::set_attr(&other, "data-tab-active", Some(flag));
                dom::set_attr(&other, "tabindex", Some(if on { "0" } else { "-1" }));
                let list = other.class_list();
                let _ = list.toggle_with_force("text-site-text", on);
                let _ = list.toggle_with_force("after:opacity-100", on);
                let _ = list.toggle_with_force("text-site-text-muted", !on);
                let _ = list.toggle_with_force("hover:text-site-text", !on);
                let _ = list.toggle_with_force("after:opacity-0", !on);
            }
            let rent = at.rent();
            set_text(&at.root, "[data-price-label]", &word(&at.words, if rent { "priceRent" } else { "priceSale" }));
            if let Some(price) = dom::find::<Element>(&at.root, "#price") {
                dom::set_attr(&price, "placeholder", Some(if rent { "1800" } else { "350000" }));
            }
            at.painted();
        } else if let Some(chip) = pressed(&event, "[data-amenity]") {
            let on = attr(&chip, "aria-pressed") != "true";
            dom::set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
            set_text(&chip, "b", if on { "✓" } else { "+" });
            at.paint_review();
        } else if let Some(button) = pressed(&event, ".sg-step, [data-goto]") {
            let to = attr(&button, if button.has_attribute("data-goto") { "data-goto" } else { "data-step" });
            at.error(None);
            at.paint_review();
            at.step(STEPS.iter().position(|s| *s == to).unwrap_or(0));
        } else if pressed(&event, "[data-next]").is_some() {
            at.paint_review();
            at.go(1);
        } else if pressed(&event, "[data-back]").is_some() {
            at.go(-1);
        } else if let Some(button) = pressed(&event, "[data-cancel]") {
            stay::go(&attr(&button, "data-cancel"));
        } else if pressed(&event, ".sg-strip").is_some() {
            if let (Some(dialog), Some(sign)) = (
                dom::find::<HtmlDialogElement>(&at.root, "dialog.sg-dialog"),
                dom::find::<Element>(&at.root, ".sg-poster-in"),
            ) {
                if let Some(copy) = dom::find::<Element>(&dialog, "[data-sign-copy]") {
                    copy.set_inner_html(&sign.inner_html());
                }
                let _ = dialog.show_modal();
                fit(&dialog);
            }
        } else if pressed(&event, "[data-sign-close]").is_some() {
            if let Some(dialog) = dom::find::<HtmlDialogElement>(&at.root, "dialog.sg-dialog") {
                dialog.close();
            }
        } else if pressed(&event, "[data-upload]").is_some() {
            if let Some(input) = dom::find::<web_sys::HtmlElement>(&at.root, "input[type=\"file\"]") {
                input.click();
            }
        } else if let Some(button) = pressed(&event, "[data-cover]") {
            if let Ok(i) = attr(&button, "data-cover").parse::<usize>() {
                let mut photos = at.photos.borrow_mut();
                if i < photos.len() {
                    let photo = photos.remove(i);
                    photos.insert(0, photo);
                }
            }
            at.photos_changed();
        } else if let Some(button) = pressed(&event, "[data-remove-photo]") {
            if let Ok(i) = attr(&button, "data-remove-photo").parse::<usize>() {
                let mut photos = at.photos.borrow_mut();
                if i < photos.len() {
                    photos.remove(i);
                }
            }
            at.photos_changed();
        } else if let Some(button) = pressed(&event, "[data-ai-toggle]") {
            if let Some(panel) = dom::find::<Element>(&at.root, "[data-ai]") {
                let open = panel.has_attribute("hidden");
                set_hidden(&panel, !open);
                set_text(
                    &button,
                    "[data-slot=\"button-label\"]",
                    if open { "Hide AI generator" } else { "Generate with AI" },
                );
            }
        } else if let Some(button) = pressed(&event, "[data-generate]") {
            generate(&at, button);
        }
    });
}
