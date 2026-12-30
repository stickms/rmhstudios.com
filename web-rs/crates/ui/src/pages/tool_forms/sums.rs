//! `components/toolbox/{health,home,paper,recipe}`.

use crate::pages::tool::*;

/// An area of words rather than code.
fn words(area: String) -> String {
    area.replacen(" font-mono\"", "\"", 1)
}

pub fn health(f: &mut Form) -> String {
    f.say("weight-metric", f.t.s("health-weight-kg", "Weight (kg)"));
    f.say("weight-imperial", f.t.s("health-weight-lb", "Weight (lb)"));
    f.say("height-metric", f.t.s("health-height-cm", "Height (cm)"));
    f.say("height-imperial", f.t.s("health-height-in", "Height (inches)"));
    f.say("unit-metric", f.t.s("health-kg", "kg"));
    f.say("unit-imperial", f.t.s("health-lb", "lb"));
    f.say("cat-0", f.t.s("health-cat-under", "Underweight"));
    f.say("cat-1", f.t.s("health-cat-normal", "Healthy range"));
    f.say("cat-2", f.t.s("health-cat-over", "Overweight"));
    f.say("cat-3", f.t.s("health-cat-obese", "Obese range"));
    let tab = [
        ("metric", f.s("health-metric", "Metric (kg, cm)")),
        ("imperial", f.s("health-imperial", "Imperial (lb, in)")),
    ];
    let own = |key: &str, english| f.t.s(key, english).to_owned();
    let sexes = [("female", own("health-female", "Female formula")), ("male", own("health-male", "Male formula"))];
    let activities = [
        ("sedentary", own("health-act-sedentary", "Little or no exercise")),
        ("light", own("health-act-light", "Light, 1 to 3 days a week")),
        ("moderate", own("health-act-moderate", "Moderate, 3 to 5 days a week")),
        ("active", own("health-act-active", "Hard, 6 to 7 days a week")),
        ("very-active", own("health-act-very", "Very hard, physical job or twice a day")),
    ];
    let fields = grid(
        2,
        &[
            number("weight", &f.s("health-weight-kg", "Weight (kg)"), "70", r#"min="0""#),
            number("height", &f.s("health-height-cm", "Height (cm)"), "175", r#"min="0""#),
            input(
                "age",
                &f.s("health-age", "Age"),
                "number",
                "30",
                r#"min="15" max="120" step="1" inputmode="numeric""#,
            ),
            select("sex", &f.s("health-sex", "For the calorie estimate"), "female", &sexes),
            select("activity", &f.s("health-activity", "Activity"), "light", &activities),
        ]
        .concat(),
    );
    let body = section(
        &f.s("health-bmi", "Body mass index"),
        "",
        &[
            r#"<p class="tl-big" aria-live="polite"><bdi data-o="bmi">—</bdi></p><p class="t-body text-site-text-muted" data-o="category"></p>"#.to_owned(),
            row(&f.s("health-range", "Healthy range at this height"), "range", ""),
        ]
        .concat(),
    );
    let energy = section(
        &f.s("health-energy", "Daily calories"),
        "",
        &format!(
            "<div>{}{}{}{}</div>",
            row(&f.s("health-bmr", "At rest"), "rest", ""),
            row(&f.s("health-maintain", "To stay the same weight"), "keep", ""),
            row(&f.s("health-lose", "To lose about 0.5 kg (1 lb) a week"), "lose", ""),
            row(&f.s("health-gain", "To gain about 0.5 kg (1 lb) a week"), "gain", ""),
        ),
    );
    let note = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("health-note", "These are screening estimates for adults, not medical advice. BMI ignores muscle and build; talk to a professional about your own goals.")
    );
    [
        tabs("units", &f.s("health-units", "Units"), "metric", &tab),
        io(
            &fields,
            &[
                error("error", &f.s("health-error", "Enter a weight and a height in a realistic range.")),
                when("result", &[body, when("energy", &energy), note].concat()),
            ]
            .concat(),
        ),
    ]
    .concat()
}

pub fn home(f: &mut Form) -> String {
    f.say("limit-front", f.t.s("home-limit-front", "Housing at 28% of income"));
    f.say("limit-back", f.t.s("home-limit-back", "All debt at 36% of income"));
    f.say("after", f.t.s("home-rent-result", "After {{years}} years"));
    f.say("buying", f.t.s("home-buying-ahead", "Buying comes out ahead by {{amount}}"));
    f.say("renting", f.t.s("home-renting-ahead", "Renting comes out ahead by {{amount}}"));
    f.say("never", f.t.s("home-never", "Not within {{years}} years"));
    f.say("year", f.t.s("home-year", "Year {{year}}"));
    let at = |name: &str, label: String, value: &str, attrs: &str| number(name, &label, value, attrs);
    let afford = |body: String| when("afford", &body);
    let rent = |body: String| when("rent", &body).replacen(" hidden>", r#" data-mode="rent" hidden>"#, 1);
    let both = |body: String| when("assume", &body);
    let fields = grid(
        2,
        &[
            afford(at("income", f.s("home-income", "Yearly income before tax"), "120000", r#"min="0""#)),
            afford(at("debts", f.s("home-debts", "Other debt payments each month"), "400", r#"min="0""#)),
            afford(at("down", f.s("home-down", "Down payment"), "60000", r#"min="0""#)),
            rent(at("price", f.s("home-price", "Home price"), "400000", r#"min="0""#)),
            rent(at("down-pct", f.s("home-down-pct", "Down payment (%)"), "20", r#"min="0" max="100""#)),
            rent(at("rent", f.s("home-rent", "Rent each month"), "2200", r#"min="0""#)),
            rent(at("horizon", f.s("home-horizon", "How many years you will stay"), "10", r#"min="1" max="40""#)),
            at("rate", f.s("home-rate", "Mortgage rate (%)"), "6.5", r#"min="0""#),
            at("years", f.s("home-years", "Loan term (years)"), "30", r#"min="1""#),
            rent(switch("detail", &f.s("home-more", "More assumptions"), false, "")),
            both(at("tax", f.s("home-tax", "Property tax (% of price a year)"), "1.2", r#"min="0""#)),
            both(at("insurance", f.s("home-insurance", "Insurance and dues each month"), "150", r#"min="0""#)),
            when("detail", &at("appreciation", f.s("home-appreciation", "Home value growth a year (%)"), "3", "")),
            when("detail", &at("invest", f.s("home-invest", "Return on savings a year (%)"), "5", "")),
        ]
        .concat(),
    );
    let afford_result = section(
        &f.s("home-afford-result", "A home up to"),
        "",
        &format!(
            r#"{}<div>{}{}{}{}</div><p class="t-meta">{}</p>"#,
            big("max-price", ""),
            row(&f.s("home-max-payment", "Most you can pay each month"), "max-payment", ""),
            row(&f.s("home-max-loan", "Largest loan"), "max-loan", ""),
            row(&f.s("home-principal-interest", "Loan payment, principal and interest"), "loan-payment", ""),
            row(&f.s("home-limit", "Set by"), "limit", ""),
            f.s(
                "home-afford-note",
                "A common lender rule of thumb. Lenders also weigh credit, savings and the type of loan."
            ),
        ),
    );
    let rent_result = format!(
        r#"<section class="tl-part"><h2 class="t-label" data-o="after"></h2><p class="t-title" aria-live="polite" data-o="ahead"></p><div>{}{}{}{}</div><p class="t-meta">{}</p></section>"#,
        row(&f.s("home-buy-worth", "Owning leaves you with"), "buy-worth", ""),
        row(&f.s("home-rent-worth", "Renting leaves you with"), "rent-worth", ""),
        row(&f.s("home-own-monthly", "Owning costs each month at first"), "own-monthly", ""),
        row(&f.s("home-breakeven", "Buying pulls ahead in"), "breakeven", ""),
        f.s("home-rent-note", "Assumes 3% buying costs, 6% selling costs, 1% upkeep a year and 3% rent increases. The renter invests the down payment and any monthly difference."),
    );
    let tab = [("afford", f.s("home-tab-afford", "What can I afford")), ("rent", f.s("home-tab-rent", "Rent or buy"))];
    let results = [
        error(
            "error",
            &f.s("home-error", "Enter an income above zero, a rate of zero or more and a term of at least a year."),
        ),
        error(
            "rent-error",
            &f.s("home-rent-error", "Enter a price and a rent above zero, and a down payment from 0 to 100 percent."),
        ),
        when("afford-result", &afford_result),
        when("rent-result", &rent_result),
    ]
    .concat();
    [
        tabs("mode", &f.s("home-mode", "What to work out"), "afford", &tab),
        section("", "", &fields.replace(r#"data-columns="2""#, r#"data-columns="3""#)),
        results,
    ]
    .concat()
}

pub fn paper(f: &mut Form) -> String {
    let ratio = section(
        &f.s("paper-ratio", "Aspect ratio"),
        "",
        &[
            grid(
                2,
                &[
                    number("w", &f.s("paper-width", "Width"), "1920", r#"min="0""#),
                    number("h", &f.s("paper-height", "Height"), "1080", r#"min="0""#),
                ]
                .concat(),
            ),
            row(&f.s("paper-ratio-result", "Ratio"), "ratio", &copy_button(f, "ratio")),
            grid(
                2,
                &[
                    number("new-w", &f.s("paper-new-width", "Resize to width"), "1280", r#"min="0""#),
                    number("new-h", &f.s("paper-new-height", "Resize to height"), "", r#"min="0""#),
                ]
                .concat(),
            ),
            when("new-height", &row(&f.s("paper-height-result", "New height"), "height", &copy_button(f, "height"))),
            when("new-width", &row(&f.s("paper-width-result", "New width"), "width", &copy_button(f, "width"))),
        ]
        .concat(),
    );
    let dpis: Vec<(&str, String)> = ["72", "96", "150", "300", "600"].iter().map(|d| (*d, (*d).to_owned())).collect();
    let heads = [
        f.s("paper-col-size", "Size"),
        f.s("paper-col-mm", "Millimetres"),
        f.s("paper-col-in", "Inches"),
        f.s("paper-col-px", "Pixels"),
    ];
    let sizes = section(
        &f.s("paper-sizes", "Paper sizes"),
        "",
        &[select("dpi", &f.s("paper-dpi", "Pixels per inch (dpi)"), "300", &dpis), table("sizes", &heads)].concat(),
    );
    io(&ratio, &sizes)
}

pub fn recipe(f: &mut Form) -> String {
    let sample =
        "2 cups flour\n1 1/2 tsp baking powder\n1/2 tsp salt\n3 tbsp sugar\n1 1/4 cups milk\n1 egg\nButter for the pan";
    [
        section(
            "",
            "",
            &grid(
                2,
                &[
                    number("original", &f.s("recipe-original", "The recipe serves"), "4", r#"min="0""#),
                    number("wanted", &f.s("recipe-wanted", "You want to serve"), "6", r#"min="0""#),
                ]
                .concat(),
            ),
        ),
        io(
            &words(area(f, "text", &f.s("recipe-ingredients", "Ingredients, one per line"), sample, 9, "", "")),
            &section("", "", &words(area(f, "scaled", &f.s("recipe-scaled", "Scaled"), "", 9, "readonly", ""))),
        ),
    ]
    .concat()
}
