//! /homes/compare and /homes/rent-split. Their sheets are written as markup in `reckon/`, which the browser writes
//! again after an edit (`browser/reckon.rs`).

#[allow(dead_code)] // Part of it is for the browser.
mod compare;
#[allow(dead_code)]
mod say;
#[allow(dead_code)]
mod split;

use leptos::prelude::*;
use site_ui::address::{Address, segment};
use site_ui::calc::html::esc;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::{Locale, use_t};
use site_ui::pages::{Answers, Drawn, drawn};
use site_ui::ui::button;
use site_ui::viewer::Viewer;
use site_ui::{Page, pages::Head, pages::PAGE};

use say::Words;

pub static PAGES: &[Page] = &[
    Page {
        path: "/homes/compare",
        route: "/homes/compare",
        title: "Compare saved homes | RMHHomes",
        description: "Saved homes side by side, with price, size and the straight-line distance to a place you choose.",
        script: true,
        bare: true,
        parts: &["homes_reckon"],
        member_asks: Some(member_asks),
        draw: compare_page,
        ..PAGE
    },
    Page {
        path: "/homes/rent-split",
        route: "/homes/rent-split",
        title: "Fair Rent Split Calculator | RMHHomes",
        description: "Split rent by room size and features, with every number explained and a link to share.",
        script: true,
        bare: true,
        parts: &["homes_reckon"],
        draw: split_page,
        ..PAGE
    },
];

/// The ids an address asks to compare, and the address's own text of them.
fn asked(address: &Address) -> (String, Vec<String>) {
    let raw: String = address.query("ids").map(split::plain).unwrap_or_default().chars().take(1000).collect();
    let ids = compare::parse_ids(&raw);
    (raw, ids)
}

fn member_asks(address: &Address) -> Vec<String> {
    let (_, ids) = asked(address);
    if ids.is_empty() || ids.len() > compare::MAX_COMPARE {
        return Vec::new();
    }
    vec![format!("/api/homes/compare?ids={}", segment(&ids.join(",")))]
}

/// "Sheet n of 6 / name" (`SheetRef`).
fn sheet_ref(n: &str, name: &str) -> String {
    use_t("c-homes").with("sheet-ref", "Sheet {{n}} of 6 / {{name}}", &[("n", &n), ("name", &name)]).into_owned()
}

fn compare_words() -> Words {
    let t = use_t("homes-compare");
    let mut w = Words::default();
    let menu = use_t("c-homes").s("menu-compare", "Compare");
    w.put("sheet-ref", &sheet_ref("3", menu));
    for count in 0..=compare::MAX_COMPARE {
        let note = t.count("sheet-line-note", "{{count}} home, {{date}}", "{{count}} homes, {{date}}", count);
        w.put(&format!("note-{count}"), &note);
    }
    w.put("unit-mi", t.s("unit-mi", "Miles"));
    w.put("unit-km", t.s("unit-km", "Kilometres"));
    w.put("place-label", t.s("place-label", "Measure distance to"));
    w.put("place-placeholder", t.s("place-placeholder", "Work, school or an address"));
    w.put("place-hint", t.s("place-hint", "Straight-line distance, not travel time. The place stays on this device."));
    w.put("unit-label", t.s("unit-label", "Distance unit"));
    w.put("page-title", t.s("page-title", "Compare saved homes"));
    w.put("signed-out", t.s("signed-out", "Sign in to compare your saved homes."));
    w.put("sign-in", t.s("sign-in", "Sign in"));
    w.put("empty-title", t.s("empty-title", "Nothing to compare yet"));
    w.put("empty-desc", t.s("empty-desc", "Tick up to {{max}} homes on your Saved tab, then choose Compare."));
    w.put("error-title", t.s("error-title", "Could not load your comparison"));
    w.put("none-saved-title", t.s("none-saved-title", "None of these are in your saved homes"));
    w.put("none-saved-desc", t.s("none-saved-desc", "Save a home first, then compare it here."));
    w.put("choose-homes", t.s("choose-homes", "Choose saved homes"));
    w.put("trait-cheapest", t.s("trait-cheapest", "cheapest"));
    w.put("trait-per-sqft", t.s("trait-per-sqft", "lowest per square foot"));
    w.put("trait-largest", t.s("trait-largest", "largest"));
    w.put("trait-nearest", t.s("trait-nearest", "nearest"));
    w.put("trait-nearest-to", t.s("trait-nearest-to", "nearest to {{place}}"));
    w.put("win-line", t.s("win-line", "Home {{n}} is {{traits}}"));
    w.put("type-apartment", t.s("type-apartment", "Apartment"));
    w.put("type-house", t.s("type-house", "House"));
    w.put("type-condo", t.s("type-condo", "Condo"));
    w.put("type-townhouse", t.s("type-townhouse", "Townhouse"));
    w.put("type-room", t.s("type-room", "Room"));
    w.put("type-other", t.s("type-other", "Other"));
    w.put("row-price", t.s("row-price", "Price"));
    w.put("row-per-sqft", t.s("row-per-sqft", "Per square foot"));
    w.put("row-last-change", t.s("row-last-change", "Last price change"));
    w.put("row-beds", t.s("row-beds", "Bedrooms"));
    w.put("row-baths", t.s("row-baths", "Bathrooms"));
    w.put("row-sqft", t.s("row-sqft", "Square feet"));
    w.put("row-type", t.s("row-type", "Type"));
    w.put("row-pets", t.s("row-pets", "Pets allowed"));
    w.put("row-available", t.s("row-available", "Available from"));
    w.put("row-distance-to", t.s("row-distance-to", "Distance to {{place}}, straight line"));
    w.put("row-distance", t.s("row-distance", "Distance, straight line"));
    w.put("row-afford", t.s("row-afford", "Against your budget"));
    w.put("row-note", t.s("row-note", "Your note"));
    w.put("cell-none", t.s("cell-none", "Not given"));
    w.put("cell-per-month", t.s("cell-per-month", "a month"));
    w.put("cell-yes", t.s("cell-yes", "Yes"));
    w.put("cell-no", t.s("cell-no", "No"));
    w.put("cell-within-budget", t.s("cell-within-budget", "Within your budget"));
    w.put("cell-over-budget", t.s("cell-over-budget", "{{amount}} over your budget"));
    w.put("cell-monthly-cost", t.s("cell-monthly-cost", "{{amount}} a month"));
    w.put("best-in-row", t.s("best-in-row", "Best in this row"));
    w.put("note-low", t.s("note-low", "lower is better"));
    w.put("note-high", t.s("note-high", "higher is better"));
    w.put("view-columns", t.s("view-columns", "By home"));
    w.put("view-rows", t.s("view-rows", "Row by row"));
    w.put("view-label", t.s("view-label", "How to read the sheet"));
    w.put("home-n", t.s("home-n", "Home {{n}}"));
    w.put("amenities", t.s("amenities", "Amenities"));
    w.put("table-region", t.s("table-region", "Saved homes side by side"));
    w.put("table-caption", t.s("table-caption", "Saved homes side by side"));
    w.put("col-fact", t.s("col-fact", "Fact"));
    w.put("remove-column", t.s("remove-column", "Remove {{title}} from the comparison"));
    w.put("no-longer-listed", t.s("no-longer-listed", "No longer listed"));
    w.put("amenity-yes", t.s("amenity-yes", "Has it"));
    w.put("amenity-no", t.s("amenity-no", "Does not have it"));
    w
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

const INPUT: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 h-11 ps-9 pe-9";

/// The place field and the unit strip, which need no data.
fn toolbar(w: &Words) -> String {
    let search = site_ui::icons::markup(
        site_ui::icons::Icon::Search,
        "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
    );
    format!(
        r#"<div class="cs-place"><p class="cs-label">{label}</p><div class="relative w-full" data-place><div class="relative">{search}<input data-slot="input" type="text" class="{input}" aria-label="{hint_in}" placeholder="{hint_in}" value=""></div></div><p class="cs-hint">{hint}</p></div><div class="cs-unit">{tabs}</div>"#,
        label = w.e("place-label"),
        input = esc(INPUT),
        hint_in = w.e("place-placeholder"),
        hint = w.e("place-hint"),
        tabs = compare::tabs("unit", w.get("unit-label"), [("mi", w.get("unit-mi")), ("km", w.get("unit-km"))], "mi"),
    )
}

fn compare_page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let lang = Locale::current().code;
    let w = compare_words();
    let (raw, ids) = asked(address);
    let member = use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()));
    let too_many = ids.len() > compare::MAX_COMPARE;

    let mut headline = w.get("page-title").to_owned();
    let mut count = 0;
    let mut sheet = None;
    let body = if !member {
        let back =
            if raw.is_empty() { "/homes/compare".to_owned() } else { format!("/homes/compare?ids={}", segment(&raw)) };
        let sign_in =
            format!(r#"<a href="/login?callbackURL={}" class="cs-btn">{}</a>"#, segment(&back), w.e("sign-in"));
        compare::ghost(&w, ids.len(), w.get("signed-out"), "", &sign_in)
    } else if ids.is_empty() {
        compare::empty(&w)
    } else if too_many {
        let said =
            use_t("errors").with("homeCompareTooMany", "Compare at most {{max}} homes at a time", &[("max", &"4")]);
        compare::ghost(&w, ids.len(), &said, "", &compare::choose_homes(&w))
    } else {
        // Any other failure has React's own way to say so and try again.
        let data: compare::Data = answers.found(0)?;
        if data.listings.is_empty() {
            compare::ghost(
                &w,
                ids.len(),
                w.get("none-saved-title"),
                w.get("none-saved-desc"),
                &compare::choose_homes(&w),
            )
        } else {
            let day = |iso: &str| Moment::read(iso).map_or_else(String::new, |m| m.day(Day::Medium));
            let model = compare::build(&data, None, compare::Income::default());
            count = model.columns.len();
            if let Some(said) = compare::summary(&w, lang, &model, None) {
                headline = said;
            }
            let missing = if data.missing > 0 {
                let said = use_t("homes-compare").count(
                    "missing",
                    "{{count}} listing is not in your saved homes",
                    "{{count}} listings are not in your saved homes",
                    data.missing,
                );
                format!(r#"<p class="cs-missing" role="status">{}</p>"#, esc(&said))
            } else {
                String::new()
            };
            let look = compare::Look { words: &w, lang, miles: true, place: None, day: &day };
            let out = format!(r#"<div class="cs-arrive">{missing}{}</div>"#, look.table(&model, None));
            sheet = Some(json(&data));
            out
        }
    };
    let inner = format!(
        r#"<p class="hm-ref hm-sheetref">{line}</p><h1 class="cs-headline">{headline}</h1><div class="cs-tools">{tools}</div>{body}"#,
        line = compare::sheet_line(&w, count, "…"),
        headline = esc(&headline),
        tools = toolbar(&w),
    );
    let words = json(&w.0);
    let ids = ids.join(",");
    let view = view! {
        <div class="hm-page hm-p-compare cs-page" data-reckon="compare" data-lang=lang data-ids=ids data-words=words data-sheet=sheet>
            <div class="cs-in" inner_html=inner></div>
        </div>
    }
    .into_any();
    let head = Head {
        title: "Compare saved homes | RMHHomes".into(),
        description: "Saved homes side by side, with price, size and the straight-line distance to a place you choose."
            .into(),
        path: "/homes/compare".into(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(crate::pages::shell::frame(view)).map(|d| d.with_head(head))
}

fn split_words() -> Words {
    let f = use_t("f-ladder-homes");
    let c = use_t("c-homes");
    let mut w = Words::default();
    w.put("rsp-page-intro", f.s("rsp-page-intro", "Rent = a shared part split evenly + a private part split by room points (area × feature multipliers). Change anything; the link updates so you can send it to your roommates."));
    w.put("rs-rent", f.s("rs-rent", "Total monthly rent ($)"));
    w.put("rs-shared", f.s("rs-shared", "Shared part, split evenly: {{pct}}%"));
    w.put(
        "rs-shared-hint",
        f.s("rs-shared-hint", "Kitchen, living room, the address: everyone gets the same of these."),
    );
    w.put("rs-room-name", f.s("rs-room-name", "Room name"));
    w.put("rs-remove", f.s("rs-remove", "Remove room"));
    w.put("rs-features", f.s("rs-features", "Room features"));
    w.put("rs-pays", f.s("rs-pays", "{{name}} pays {{amount}} / month"));
    w.put("rs-d-points", f.s("rs-d-points", "Points: {{area}} area {{factors}} = {{points}}"));
    w.put(
        "rs-d-shared",
        f.s("rs-d-shared", "Shared part: {{total}} ({{pct}}% of the rent) ÷ {{rooms}} rooms = {{amount}}"),
    );
    w.put("rs-d-private", f.s("rs-d-private", "Private part: {{total}} × {{points}} ÷ {{all}} points = {{amount}}"));
    w.put("rs-add", f.s("rs-add", "Add a room"));
    w.put(
        "rs-check",
        f.s("rs-check", "Amounts are rounded to whole cents so the rooms add up to exactly {{total}} (sum: {{sum}})."),
    );
    w.put("rs-copy", f.s("rs-copy", "Copy share link"));
    w.put("rs-f-bath", f.s("rs-f-bath", "Private bath"));
    w.put("rs-f-balcony", f.s("rs-f-balcony", "Balcony"));
    w.put("rs-f-closet", f.s("rs-f-closet", "Walk-in closet"));
    w.put("rs-f-nowindow", f.s("rs-f-nowindow", "No window"));
    w.put("rs-f-noise", f.s("rs-f-noise", "Noisy wall"));
    w.put("sp-plan-label", c.s("sp-plan-label", "Floor plan: a room is drawn as large as its private share of the rent; the hatched core is the shared part"));
    w.put("sp-plan-alt", c.s("sp-plan-alt", "A floor plan with {{count}} rooms and a hatched shared core"));
    w.put("sp-month", c.s("sp-month", "month"));
    w.put("sp-invalid", c.s("sp-invalid", "Enter a rent between $1 and $100,000."));
    w.put("sp-title", c.s("sp-title", "Rent split"));
    w.put("sp-scale", c.s("sp-scale", "Scale: 1 cell = {{amount}}"));
    w.put("sp-key", c.s("sp-key", "Key"));
    w.put("sp-key-core", c.s("sp-key-core", "Shared core, split evenly"));
    w.put("sp-ledger", c.s("sp-ledger", "Ledger"));
    w.put("sp-area", c.s("sp-area", "Area (ft²)"));
    w.put("sp-cent", c.s("sp-cent", "(includes a rounding cent)"));
    w.put("sp-total", c.s("sp-total", "Total"));
    w.put("sp-adds-up", c.s("sp-adds-up", "✓ adds up"));
    w.put("sp-core-1", c.s("sp-core-1", "Shared core · {{pct}}%"));
    w.put("sp-core-2", c.s("sp-core-2", "{{total}} ÷ {{count}} rooms = {{each}} each"));
    w.put("copied", use_t("c-ui").s("copied", "Copied"));
    w
}

fn split_page(address: &Address, _: &Answers) -> Option<Drawn> {
    let lang = Locale::current().code;
    let w = split_words();
    let value = |name: &str| address.query(name).map(split::plain);
    let state = split::parse(value("rent").as_deref(), value("shared").as_deref(), value("rooms").as_deref());
    let line = sheet_ref("6", use_t("c-homes").s("menu-split", "Rent split"));
    let inner = format!(
        r#"<p class="hm-ref hm-sheetref">{}</p>{}"#,
        esc(&line),
        split::sheet(&w, lang, &state, button::DEFAULT_SM)
    );
    let words = json(&w.0);
    let view = view! {
        <div class="hm-page hm-p-split sp" data-reckon="split" data-lang=lang data-words=words>
            <div class="sp-in" inner_html=inner></div>
        </div>
    }
    .into_any();
    let head = Head {
        title: "Fair Rent Split Calculator | RMHHomes".into(),
        description: "Split rent by room size and features, with every number explained and a link to share.".into(),
        path: "/homes/rent-split".into(),
        ..Head::default()
    };
    drawn(crate::pages::shell::frame(view)).map(|d| d.with_head(head))
}
