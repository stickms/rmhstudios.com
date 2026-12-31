//! /homes/submit (`app/routes/homes/submit.tsx`, `components/homes/ListingForm.tsx`): the yard sign painted from what
//! is typed, and the form in four steps. The behaviour moves between the steps, draws the photos and posts.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::Address;
use site_ui::address::segment;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn, Head, Said, drawn};
use site_ui::ui::button::{Size, Variant};
use site_ui::viewer::Viewer;

use super::format::{self, Listing};
use super::index::location_clear;
use super::{CHECKBOX, INPUT, SELECT, TEXTAREA};
use crate::pages::shell;

#[path = "../../browser/browse/sign.rs"]
mod sign;

/// `AMENITY_OPTIONS`.
const AMENITIES: [&str; 18] = [
    "In-unit laundry",
    "Dishwasher",
    "Central A/C",
    "Heating",
    "Parking",
    "Garage",
    "Balcony",
    "Hardwood floors",
    "Gym",
    "Pool",
    "Furnished",
    "Utilities included",
    "Elevator",
    "Wheelchair accessible",
    "Rooftop",
    "Storage",
    "EV charging",
    "Backyard",
];

#[derive(Deserialize)]
struct One {
    listing: Listing,
}

pub fn member_asks(address: &Address) -> Vec<String> {
    address.query("edit").map(|id| format!("/api/homes/listings/{}", segment(id))).into_iter().collect()
}

fn words() -> sign::Words {
    let t = use_t("c-homes");
    sign::Words {
        for_rent: t.s("sg-for-rent", "FOR RENT").to_owned(),
        for_sale: t.s("sg-for-sale", "FOR SALE").to_owned(),
        per_mo: t.s("sg-per-mo", "/MO").to_owned(),
        studio: t.s("sg-studio", "STUDIO").to_owned(),
        beds: t.s("sg-beds", "{{n}} BED").to_owned(),
        baths: t.s("sg-baths", "{{n}} BATH").to_owned(),
        rooms_blank: t.s("sg-rooms-blank", "BEDS / BATHS").to_owned(),
        place_blank: t.s("sg-place-blank", "YOUR CITY").to_owned(),
        poster_blank: t.s("sg-poster-blank", "YOUR NAME").to_owned(),
    }
}

/// A line of lettering the behaviour shrinks until it fits `max`.
fn fit(name: &'static str, text: String, class: String, [base, min, max]: [u32; 3], x: u32, y: u32) -> impl IntoView {
    view! {
        <text
            x=x.to_string()
            y=y.to_string()
            text-anchor=if name == "title" { "start" } else { "middle" }
            font-size=base.to_string()
            class=class
            style="unicode-bidi:plaintext"
            data-sign=name
            data-fit=format!("{base},{min},{max}")
        >
            {text}
        </text>
    }
}

fn yard_sign(draft: &sign::Draft, kind: &str) -> impl IntoView + use<> {
    let s = sign::sign(draft, &words());
    let (letter, fill) = format::lot(kind);
    let blank = |base: &str, blank: bool| if blank { format!("{base} is-blank") } else { base.to_owned() };
    view! {
        <div class="sg-signwrap">
            <svg viewBox="0 0 400 640" class="sg-svg" aria-hidden="true" focusable="false">
                <g class="sg-stake"><rect x="186" y="440" width="28" height="200"></rect></g>
                <g class="sg-board">
                    <rect x="20" y="16" width="360" height="450" class="sg-boardface"></rect>
                    <rect x="20" y="16" width="360" height="104" class="sg-band"></rect>
                    {fit("head", s.head, "sg-head".to_owned(), [92, 48, 320], 200, 94)}
                    {fit("price", s.price, blank("sg-price", !s.has_price), [124, 56, if draft.rent { 236 } else { 320 }], if draft.rent { 172 } else { 200 }, 216)}
                    <text x="318" y="216" text-anchor="middle" class="sg-mo" data-sign="mo">{s.mo}</text>
                    <g>
                        <rect x="52" y="232" width="26" height="26" fill=format::fill_hex(fill) class="sg-flag" data-sign="flag"></rect>
                        <text x="65" y="251" text-anchor="middle" font-size="16" class="sg-chip-letter" data-sign="letter">{letter}</text>
                        <text x="88" y="251" font-size="15" class="sg-flag-word" data-sign="kind">{format::type_label(kind).to_uppercase()}</text>
                    </g>
                    {fit("title", s.title, "sg-title".to_owned(), [16, 10, 296], 52, 282)}
                    {fit("rooms", s.rooms, blank("sg-line", s.no_rooms), [60, 28, 296], 200, 346)}
                    {fit("place", s.place, blank("sg-line", draft.city.is_empty()), [50, 26, 296], 200, 394)}
                    <rect x="52" y="408" width="296" height="3" class="sg-rule"></rect>
                    {fit("poster", s.poster, blank("sg-line", draft.poster.is_empty()), [46, 24, 296], 200, 452)}
                </g>
                <g data-taped></g>
            </svg>
            <p class="hm-vh" role="status" aria-live="polite" data-said></p>
        </div>
    }
}

/// The page around a message: a blank sign on one side, the words on the other.
fn sign_only(title: &'static str, lede: &'static str, to: String, label: &'static str) -> AnyView {
    let blank = sign::Draft { rent: true, ..sign::Draft::default() };
    view! {
        <div class="hm-page hm-p-submit sg">
            <aside class="sg-poster sg-poster-solo" aria-hidden="true">
                <div class="sg-poster-in">{yard_sign(&blank, "APARTMENT")}</div>
            </aside>
            <div class="sg-main">
                {shell::sheet_ref("submit")}
                <h1 class="sg-h1">{title}</h1>
                <p class="sg-lede">{lede}</p>
                <a href=to class="sg-btn">{label}</a>
            </div>
        </div>
    }
    .into_any()
}

fn field(label: &'static str, id: &'static str, control: impl IntoView + 'static) -> impl IntoView {
    view! {
        <div class="sg-fl">
            <label for=id>{label}</label>
            {control}
        </div>
    }
}

fn input(id: &'static str, kind: &'static str, value: String, placeholder: Option<&'static str>) -> impl IntoView {
    view! {
        <input data-slot="input" id=id type=kind min=(kind == "number").then_some("0") class=INPUT value=value placeholder=placeholder />
    }
}

fn select(id: &'static str, class: &'static str, options: Vec<(String, String)>, value: String) -> impl IntoView {
    view! {
        <span class=format!("relative block {class}") data-slot="select-control">
            <select data-slot="select" id=id class=SELECT>
                {options.into_iter().map(|(v, label)| view! { <option value=v.clone() selected=v == value>{label}</option> }).collect_view()}
            </select>
        </span>
    }
}

fn form(listing: Option<&Listing>, poster: &str, member: String) -> AnyView {
    let t = use_t("c-homes");
    let editing = listing.is_some();
    let empty = Listing {
        listing_type: "RENT".to_owned(),
        property_type: "APARTMENT".to_owned(),
        beds: 1.0,
        baths: 1.0,
        ..Listing::default()
    };
    let l = listing.unwrap_or(&empty);
    let rent = l.listing_type == "RENT";
    let price = if l.price > 0.0 { l.price.to_string() } else { String::new() };
    let (beds, baths) = (l.beds.to_string(), l.baths.to_string());
    let address = l.address.clone().unwrap_or_default();
    let draft = sign::Draft {
        rent,
        price: &price,
        beds: &beds,
        baths: &baths,
        city: &l.city,
        state: &l.state,
        title: &l.title,
        poster,
    };
    let steps = [
        ("what", t.s("sg-step-what", "What")),
        ("where", t.s("sg-step-where", "Where")),
        ("photos", t.s("sg-step-photos", "Photos")),
        ("review", t.s("sg-step-review", "Review")),
    ];
    let rail = steps
        .iter()
        .enumerate()
        .map(|(i, (id, name))| {
            view! {
                <li>
                    <button type="button" class="sg-step" aria-current=(i == 0).then_some("step") aria-controls=format!("sg-p-{id}") data-step=*id data-name=*name>
                        <b>{i + 1}</b>
                        <span>{*name}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    let tabs = [("RENT", t.s("sg-for-rent-l", "For rent")), ("SALE", t.s("sg-for-sale-l", "For sale"))]
        .map(|(id, label)| {
            let on = l.listing_type == id;
            let ink = if on { "text-site-text after:opacity-100" } else { "text-site-text-muted hover:text-site-text after:opacity-0" };
            view! {
                <button
                    type="button"
                    role="tab"
                    aria-selected=on.to_string()
                    tabindex=if on { "0" } else { "-1" }
                    data-type=id
                    data-tab-active=on.to_string()
                    class=format!(
                        "flex min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium whitespace-nowrap transition-colors duration-(--m8) pointer-coarse:min-h-11 relative shrink-0 after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] px-3 {ink}",
                    )
                >
                    {label}
                </button>
            }
        })
        .collect_view();
    let amenities = AMENITIES
        .map(|a| {
            let on = l.amenities.iter().any(|had| had == a);
            view! {
                <button type="button" class="sg-chip" aria-pressed=on.to_string() data-amenity=a>
                    <b aria-hidden="true">{if on { "✓" } else { "+" }}</b> " " {a}
                </button>
            }
        })
        .collect_view();
    let kinds = format::PROPERTY_TYPES.map(|k| (k.to_owned(), format::type_label(k).to_owned())).to_vec();
    let bed_options = (0..7)
        .map(|b| (b.to_string(), if b == 0 { t.s("sg-studio-l", "Studio").to_owned() } else { b.to_string() }))
        .collect::<Vec<_>>();
    let bath_options = ["1", "1.5", "2", "2.5", "3", "3.5", "4"].map(|b| (b.to_owned(), b.to_owned())).to_vec();
    let (price_rent, price_sale) =
        (t.s("sg-price-rent", "Monthly rent (USD)"), t.s("sg-price-sale", "Sale price (USD)"));
    let summary = [
        ("type", "what", t.s("sg-r-type", "Listing")),
        ("title", "what", t.s("sg-r-title", "Title")),
        ("price", "what", t.s("sg-r-price", "Price")),
        ("rooms", "what", t.s("sg-r-rooms", "Rooms")),
        ("desc", "what", t.s("sg-r-desc", "Description")),
        ("amen", "what", t.s("sg-r-amen", "Amenities")),
        ("where", "where", t.s("sg-r-where", "Where")),
        ("avail", "where", t.s("sg-r-avail", "Available from")),
        ("photos", "photos", t.s("sg-r-photos", "Photos")),
    ]
    .map(|(row, step, label)| {
        let change = t.with("sg-edit-row", "Change: {{what}}", &[("what", &label)]).into_owned();
        view! {
            <div>
                <dt>{label}</dt>
                <dd dir="auto" data-row=row></dd>
                <button type="button" class="sg-edit" data-goto=step aria-label=change>{t.s("sg-edit", "Change")}</button>
            </div>
        }
    })
    .collect_view();
    let photo = use_t("listing-photo-alt");
    let errors = use_t("errors");
    let photos = json!({ "images": l.images, "aiImages": l.ai_images, "alts": l.image_alts });
    let photo_words = json!({
        "cover": "Cover",
        "notSite": photo.s("photo-not-site", "This photo is not uploaded to this listing. Replace it before you save."),
        "position": photo.s("photo-position", "Photo {{index}} of {{total}}"),
        "describe": photo.s("describe-photo", "Describe this photo"),
        "example": photo.s("describe-photo-example", "e.g. Kitchen with a gas hob and a window over the sink"),
        "allDescribed": photo.s("all-described", "Every photo has a description."),
        "undescribed_one": photo.count("undescribed-count", "{{count}} photo has no description.", "{{count}} photos have no description.", 1),
    });
    let words_json = json!({
        "sign": serde_json::to_value(words()).unwrap_or_default(),
        "forRent": t.s("sg-for-rent-l", "For rent"),
        "forSale": t.s("sg-for-sale-l", "For sale"),
        "priceRent": price_rent,
        "priceSale": price_sale,
        "studio": t.s("sg-studio-l", "Studio"),
        "beds": t.s("sg-n-beds", "{{n}} beds"),
        "baths": t.s("sg-n-baths", "{{n}} baths"),
        "pets": t.s("sg-pets-short", "Pets welcome"),
        "photo": t.count("sg-n-photos", "{{count}} photo", "{{count}} photos", 1),
        "photos": t.count("sg-n-photos", "{{count}} photo", "{{count}} photos", 5).replace('5', "{{count}}"),
        "next": t.s("sg-next", "Next: {{step}}"),
        "eTitle": t.s("sg-e-title", "Give your listing a title."),
        "eDesc": t.s("sg-e-desc", "Add a short description."),
        "ePrice": t.s("sg-e-price", "Enter a valid price."),
        "eCity": t.s("sg-e-city", "City and state are required."),
        "ePhoto": t.s("sg-e-photo", "Add at least one photo."),
        "eNotSite": errors.s("listingPhotoNotSite", "Use photos uploaded to this listing"),
        "saveReminderHint": photo.s("save-reminder-hint", "You asked to be reminded to describe images. People who use a screen reader will hear a generic label."),
        "saveAnyway": photo.s("save-anyway", "Save anyway"),
        "keepEditing": photo.s("keep-editing", "Keep editing"),
    });
    let heading = if editing { t.s("sg-h-edit", "Edit listing") } else { t.s("sg-h-new", "Post a listing") };
    let sign_label = t.s("sg-sign-label", "Your sign, as you type");
    let strip_price = draft.price.parse::<f64>().ok().filter(|p| *p > 0.0).map_or_else(
        || "$ — — —".to_owned(),
        |p| format!("${}{}", format::grouped(p), if rent { t.s("sg-per-mo", "/MO") } else { "" }),
    );
    view! {
        <div
            class="hm-page hm-p-submit sg"
            data-homes-submit=l.id.clone()
            data-words=words_json.to_string()
            data-lat=editing.then(|| l.lat.to_string())
            data-lng=editing.then(|| l.lng.to_string())
            data-poster=poster.to_owned()
            data-member=member
        >
            <aside class="sg-poster" aria-label=sign_label>
                <div class="sg-poster-in">{yard_sign(&draft, &l.property_type)}</div>
            </aside>
            <button type="button" class="sg-strip">
                <span class="sg-strip-head">{if rent { t.s("sg-for-rent", "FOR RENT") } else { t.s("sg-for-sale", "FOR SALE") }}</span>
                <span class="sg-strip-price" dir="ltr">{strip_price}</span>
                <span class="sg-strip-more">{t.s("sg-strip-open", "See the sign")}</span>
            </button>
            <dialog class="sg-dialog" aria-label=sign_label>
                <div style="display:contents" data-sign-copy></div>
                <button type="button" class="sg-btn sg-btn-quiet" data-sign-close>{t.s("sg-close", "Close")}</button>
            </dialog>
            <div class="sg-main">
                {shell::sheet_ref("submit")}
                <h1 class="sg-h1">{heading}</h1>
                <nav aria-label=t.s("sg-steps", "Steps")>
                    <ol class="sg-rail">{rail}</ol>
                </nav>
                <form class="sg-form" novalidate>
                    <fieldset class="sg-fieldset">
                        <div role="alert" class="sg-error" data-error hidden></div>
                        <div id="sg-p-what" role="group" aria-labelledby="sg-t-what" class="sg-panel">
                            <h2 id="sg-t-what" class="sg-t">{t.s("sg-t-what", "1. What is it?")}</h2>
                            <div class="relative w-full min-w-0">
                                <div role="tablist" class="relative flex gap-1 border-b border-site-border" aria-label=t.s("sg-type-label", "Listing type")>{tabs}</div>
                            </div>
                            {field(t.s("sg-property", "Property type"), "property-type", select("property-type", "sm:w-56", kinds, l.property_type.clone()))}
                            {field(t.s("sg-title-l", "Title"), "title", view! {
                                <input data-slot="input" id="title" maxlength="120" class=INPUT value=l.title.clone() placeholder=t.s("sg-title-ph", "Sunny 2-bed near downtown") />
                            })}
                            {field(t.s("sg-desc-l", "Description"), "description", view! {
                                <textarea data-slot="textarea" dir="auto" id="description" maxlength="4000" class=format!("{TEXTAREA} min-h-32") placeholder=t.s("sg-desc-ph", "Describe the place, the neighborhood, lease terms, what's included…")>
                                    {l.description.clone()}
                                </textarea>
                            })}
                            <div class="sg-two">
                                <div class="sg-fl">
                                    <label for="price" data-price-label>{if rent { price_rent } else { price_sale }}</label>
                                    {input("price", "number", price.clone(), Some(if rent { "1800" } else { "350000" }))}
                                </div>
                                <div class="sg-three">
                                    {field(t.s("sg-beds-l", "Beds"), "beds", select("beds", "", bed_options, beds.clone()))}
                                    {field(t.s("sg-baths-l", "Baths"), "baths", select("baths", "", bath_options, baths.clone()))}
                                    {field(t.s("sg-sqft-l", "Sqft"), "sqft", input("sqft", "number", l.sqft.map_or_else(String::new, |v| v.to_string()), Some("—")))}
                                </div>
                            </div>
                            <div class="sg-fl">
                                <span class="sg-lab">{t.s("sg-amen-l", "Amenities")}</span>
                                <div class="sg-chips">{amenities}</div>
                            </div>
                            <label class="sg-check">
                                <input type="checkbox" data-slot="checkbox" id="pets" class=CHECKBOX checked=l.pets_allowed />
                                {t.s("sg-pets", "Pet-friendly")}
                            </label>
                        </div>
                        <div id="sg-p-where" role="group" aria-labelledby="sg-t-where" class="sg-panel" hidden>
                            <h2 id="sg-t-where" class="sg-t">{t.s("sg-t-where", "2. Where is it?")}</h2>
                            <div class="sg-fl">
                                <span class="sg-lab">{t.s("sg-loc-l", "Location")}</span>
                                <div class="relative w-full" data-location>
                                    <div class="relative">
                                        {icon(Icon::Search, "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted")}
                                        <input
                                            data-slot="input"
                                            type="text"
                                            id="address"
                                            autocomplete="off"
                                            class=format!("{INPUT} h-11 ps-9 pe-9")
                                            value=address.clone()
                                            aria-label=t.s("sg-loc-ph", "Search an address or neighborhood")
                                            placeholder=t.s("sg-loc-ph", "Search an address or neighborhood")
                                        />
                                        {location_clear(&address)}
                                    </div>
                                </div>
                                <p class="sg-hint">{t.s("sg-loc-hint", "Pick a suggestion to set the map location. Exact address is optional — city & state are used publicly.")}</p>
                            </div>
                            <div class="sg-three sg-three-wide">
                                {field(t.s("sg-city", "City"), "city", input("city", "text", l.city.clone(), None))}
                                {field(t.s("sg-state", "State"), "state", input("state", "text", l.state.clone(), None))}
                                {field(t.s("sg-zip", "ZIP"), "zip", input("zip", "text", l.postal_code.clone().unwrap_or_default(), None))}
                            </div>
                            {field(t.s("sg-avail", "Available from"), "avail", view! {
                                <input data-slot="input" id="avail" type="date" class=format!("{INPUT} w-auto") value=l.available_from.as_deref().and_then(|a| a.get(..10)).unwrap_or_default().to_owned() />
                            })}
                        </div>
                        <div id="sg-p-photos" role="group" aria-labelledby="sg-t-photos" class="sg-panel" hidden>
                            <h2 id="sg-t-photos" class="sg-t">{t.s("sg-t-photos", "3. Photos")}</h2>
                            <p class="sg-hint">{t.s("sg-photos-hint", "The first photo is the cover. The first three are taped to the post.")}</p>
                            <div data-uploader data-photos=photos.to_string() data-words=photo_words.to_string()>
                                <div class="grid grid-cols-2 gap-x-3 gap-y-4 sm:grid-cols-4" data-tiles></div>
                                <template data-icons>
                                    <span data-i="star">{icon(Icon::Star, "h-3 w-3 fill-current")}</span>
                                    <span data-i="make">{icon(Icon::Star, "")}</span>
                                    <span data-i="x">{icon(Icon::X, "")}</span>
                                    <span data-i="ai">{icon(Icon::Sparkles, "h-3 w-3")}</span>
                                    <span data-i="add">{icon(Icon::ImagePlus, "h-5 w-5")}</span>
                                    <span data-i="busy">{icon(Icon::Loader2, "h-5 w-5 animate-spin")}</span>
                                </template>
                                <input
                                    type="file"
                                    accept="image/png,image/jpeg,image/webp,image/gif"
                                    multiple
                                    class="hidden"
                                    aria-label=photo.s("field-photo-files", "Choose photos")
                                />
                                <p class="t-body mt-3 text-site-text-muted" aria-live="polite" data-slot="homes-photo-alt-count" hidden></p>
                                <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1">
                                    <p class="text-xs text-site-text-muted">"Up to 8 photos. The first is the cover — hover to set cover or remove."</p>
                                    <button type="button" data-slot="button" data-variant="ghost" data-size="xs" class=format!("{} text-xs", Variant::Ghost.class(Size::Sm)) data-ai-toggle hidden>
                                        {icon(Icon::Wand2, "h-3.5 w-3.5")}
                                        <span data-slot="button-label" class="contents">"Generate with AI"</span>
                                    </button>
                                </div>
                                <div class="relative mt-3 py-5" data-ai hidden>
                                    <label for="ai-prompt" class="mb-2 flex items-center gap-2 text-sm font-medium text-site-text">
                                        {icon(Icon::Sparkles, "h-4 w-4 text-site-accent")} " Generate a photo with AI"
                                    </label>
                                    <textarea data-slot="textarea" dir="auto" id="ai-prompt" maxlength="500" class=format!("{TEXTAREA} min-h-16") placeholder="e.g. bright modern living room with hardwood floors and large windows"></textarea>
                                    <div class="mt-2 flex items-center gap-2">
                                        <button type="button" data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm) data-generate>
                                            {icon(Icon::Sparkles, "h-4 w-4")}
                                            <span data-slot="button-label" class="contents">"Generate"</span>
                                        </button>
                                        <span class="text-xs text-site-text-muted">"AI photos are labeled “Generated by AI” on your listing."</span>
                                    </div>
                                </div>
                            </div>
                        </div>
                        <div id="sg-p-review" role="group" aria-labelledby="sg-t-review" class="sg-panel" hidden>
                            <h2 id="sg-t-review" class="sg-t">{t.s("sg-t-review", "4. Check the sign")}</h2>
                            <dl class="sg-review">{summary}</dl>
                        </div>
                        <div class="sg-actions">
                            <button type="button" class="sg-btn sg-btn-quiet" data-back hidden>{t.s("sg-back", "Back")}</button>
                            <button type="button" class="sg-btn" data-next>
                                {t.with("sg-next", "Next: {{step}}", &[("step", &steps[1].1)]).into_owned()}
                            </button>
                            <button type="submit" data-slot="button" data-variant="primary" data-size="default" class=format!("{} sg-btn sg-post", Variant::Primary.class(Size::Default)) data-post hidden>
                                {if editing { t.s("sg-save", "Save changes") } else { t.s("sg-post", "Post listing") }}
                            </button>
                            <button type="button" class="sg-btn sg-btn-quiet sg-cancel" data-cancel=if editing { "/homes/manage" } else { "/homes" }>
                                {t.s("sg-cancel", "Cancel")}
                            </button>
                        </div>
                    </fieldset>
                </form>
            </div>
        </div>
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("c-homes");
    let edit = address.query("edit").is_some();
    let user = use_context::<StoredValue<Viewer>>().and_then(|v| v.with_value(|v| v.user.clone()));
    let title = if edit { t.s("sg-h-edit", "Edit listing") } else { t.s("sg-h-new", "Post a listing") };
    let body = match user {
        None => sign_only(
            title,
            t.s("sg-signin", "Sign in to post a home on RMHHomes."),
            shell::login("/homes/submit"),
            t.s("sg-signin-cta", "Sign in"),
        ),
        Some(user) => {
            let poster = user.name.clone().unwrap_or_default();
            if edit {
                match answers.said::<One>(0) {
                    Some(Said::Found(one)) if one.listing.is_owner => {
                        form(Some(&one.listing), &poster, user.id.clone())
                    }
                    _ => sign_only(
                        title,
                        t.s("sg-not-yours", "You can only edit your own listings."),
                        "/homes/manage".to_owned(),
                        t.s("sg-to-manage", "Your homes"),
                    ),
                }
            } else {
                form(None, &poster, user.id)
            }
        }
    };
    let head = Head {
        title: "Post a listing | RMHHomes".to_owned(),
        description: "Post a home on RMHHomes with a title, a price, its city and at least one photo.".to_owned(),
        path: "/homes/submit".to_owned(),
        noindex: true,
        ..Head::default()
    };
    drawn(shell::frame(body)).map(|d| d.with_head(head))
}
