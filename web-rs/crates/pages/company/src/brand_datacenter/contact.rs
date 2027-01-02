//! The capacity desk (`ContactPage.tsx`): a `mailto:` composed from the form, and the log book beside it. Writing the
//! log, the cord and the sending are `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, frame, panel_head};
use crate::i18n::use_t;

/// The desks, as the subject line carries them.
const INTENTS: [&str; 9] = [
    "Colocation",
    "Bare metal",
    "Accelerated compute",
    "Storage",
    "Resilience",
    "Site tour",
    "Peering",
    "Sustainability reporting",
    "Media",
];

fn board(intent: &'static str) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let names = [
        t.s("ct-j-colo", "Colocation"),
        t.s("ct-j-metal", "Bare metal"),
        t.s("ct-j-gpu", "Accelerated compute"),
        t.s("ct-j-storage", "Storage"),
        t.s("ct-j-dr", "Resilience"),
        t.s("ct-j-tour", "Site tour"),
        t.s("ct-j-peering", "Peering"),
        t.s("ct-j-sust", "Sustainability reporting"),
        t.s("ct-j-media", "Media"),
    ];
    let jacks = INTENTS
        .iter()
        .zip(names)
        .enumerate()
        .map(|(n, (&desk, name))| {
            view! {
                <label class="ct-jack" data-jack=desk data-on=(desk == intent).then_some("true")>
                    <input type="radio" name="intent" value=desk checked=desk == intent />
                    <span class="ct-hole" aria-hidden="true">
                        <i></i>
                    </span>
                    <span class="ct-jname">{name}</span>
                    <span class="ct-jno" aria-hidden="true">{format!("J{}", n + 1)}</span>
                </label>
            }
        })
        .collect_view();
    view! {
        <fieldset class="ct-board-set">
            <legend class="ct-label">{t.s("con-f-intent-2", "Pick a desk: plug in")}</legend>
            <div class="ct-board">
                <div class="ct-jacks" role="radiogroup" aria-label=t.s("con-f-intent", "Desk")>{jacks}</div>
                <p class="ct-shelf" aria-hidden="true">{t.s("con-shelf", "Your line")}</p>
            </div>
        </fieldset>
    }
}

fn field(id: &'static str, label: &'static str, class: &'static str, input: AnyView) -> impl IntoView {
    view! {
        <label class=class for=id>
            <span class="ct-label">{label}</span>
            {input}
        </label>
    }
}

fn fields() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let input = |id: &'static str,
                 name: &'static str,
                 kind: &'static str,
                 complete: Option<&'static str>,
                 required: bool,
                 hint: Option<&'static str>| {
        view! {
            <input id=id class="ct-input" name=name type=kind autocomplete=complete required=required placeholder=hint value="" />
        }
        .into_any()
    };
    view! {
        <div class="ct-fields">
            {field("dc-name", t.s("con-f-name", "Name"), "ct-field", input("dc-name", "name", "text", Some("name"), true, None))}
            {field("dc-org", t.s("con-f-org", "Organisation"), "ct-field", input("dc-org", "organisation", "text", Some("organization"), true, None))}
            {field("dc-email", t.s("con-f-email", "Work email"), "ct-field ct-wide", input("dc-email", "email", "email", Some("email"), true, None))}
            {field("dc-power", t.s("con-f-power", "Power envelope"), "ct-field", input("dc-power", "power", "text", None, false, Some("240 kW → 1 MW")))}
            {field("dc-region", t.s("con-f-region", "Regions of interest"), "ct-field", input("dc-region", "region", "text", None, false, Some("us-east + eu-west")))}
            {field(
                "dc-detail",
                t.s("con-f-detail", "What are you running?"),
                "ct-field ct-wide",
                view! {
                    <textarea
                        id="dc-detail"
                        class="ct-input"
                        name="detail"
                        rows="5"
                        required
                        placeholder=t.s("con-f-detail-ph", "Workload, cabinet count, density per cabinet, compliance obligations, and when you need the floor.")
                    ></textarea>
                }
                    .into_any(),
            )}
        </div>
    }
}

fn log(intent: &'static str) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    // The log's own labels are the mail's, which is written in English.
    let lines = [("Organisation", "…"), ("Contact", "…"), ("Desk", intent), ("Power envelope", "—"), ("Regions", "—")]
        .map(|(key, value)| {
            view! {
                <div data-empty=(key != "Desk").then_some("true")>
                    <dt>{key}</dt>
                    <dd>{value}</dd>
                </div>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <aside class="ct-right" aria-label=t.s("ct-log-label", "The operator’s log book")>
            <div class="ct-log">
                <p class="ct-log-head">
                    <span>{t.s("ct-log-title", "Capacity desk · log")}</span>
                    <span>{t.s("ct-log-line", "Line 1")}</span>
                </p>
                <p class="ct-log-subject">
                    <b>{t.s("ct-log-subject", "Subject")}</b>
                    <span>{format!("{intent} — …")}</span>
                </p>
                <dl class="ct-log-lines">
                    {lines}
                    <div class="ct-log-note" data-empty="true">
                        <dt>{t.s("ct-log-note", "Note")}</dt>
                        <dd>"…"</dd>
                    </div>
                </dl>
            </div>
            <div class="ct-send">
                <button type="submit" form="ct-form" class="ct-btn">{t.s("con-submit", "Compose request")}</button>
                <p class="ct-note">
                    {t.s("con-form-note", "Opens your own mail client with the request written out. Nothing is submitted to a server from this page.")}
                </p>
            </div>
            <template class="ct-sent-t">
                <div class="ct-sent" role="status">
                    <h2>{t.s("con-sent-heading", "Handed to your mail client")}</h2>
                    <p>
                        {t.s("con-sent-body", "Your enquiry was composed as an email to capacity@rmhdatacenter.com — send it from there and an engineer replies within two working days. If no mail window opened, your browser has no mail client registered: copy what you wrote to that address instead.")}
                    </p>
                    <button type="button" class="ct-copy" data-copied=t.s("ct-copied", "Address copied")>
                        {t.s("ct-copy", "Copy the address")}
                    </button>
                </div>
            </template>
        </aside>
    }
}

fn desks() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let desk = |name: &'static str, mail: &'static str, extra: Option<&'static str>| {
        view! {
            <div>
                <dt>{name}</dt>
                <dd>
                    <a href=format!("mailto:{mail}")>{mail}</a>
                    {extra.map(|extra| view! { <span>{format!(" · {extra}")}</span> })}
                </dd>
            </div>
        }
    };
    view! {
        <section class="ct-desks" aria-labelledby="ct-desks-h">
            <div class="ct-col">
                <h2 id="ct-desks-h" class="ct-h2">{t.s("con-desks-heading", "Who reads what")}</h2>
                <dl class="ct-addr">
                    {desk(t.s("con-desk-sales", "Capacity"), "capacity@rmhdatacenter.com", None)}
                    {desk(t.s("con-desk-noc", "NOC (24/7)"), "noc@rmhdatacenter.com", None)}
                    {desk(t.s("con-desk-peering", "Peering"), "peering@rmhdatacenter.com", Some("AS-RMHDC"))}
                    {desk(t.s("con-desk-abuse", "Abuse"), "abuse@rmhdatacenter.com", None)}
                </dl>
            </div>
            <div class="ct-col">
                <h2 class="ct-h2">{t.s("con-response-heading", "An engineer, not a queue")}</h2>
                <p class="ct-p">
                    {t.s("con-response-desc", "Capacity enquiries are answered within two working days with a named campus, an available power envelope and a delivery date we can hold. A P1 raised at the NOC address is acknowledged in fifteen minutes, at any hour.")}
                </p>
                <p class="ct-p">
                    {t.s("con-response-tour", "Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.")}
                </p>
            </div>
        </section>
    }
}

fn answers() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let rows = [
        (t.s("con-q1", "What is the smallest thing you sell?"), t.s("con-a1", "A quarter cabinet, or a single bare-metal server. There is no minimum commit on either, and no floor on the cross-connect count.")),
        (t.s("con-q2", "How long until we can rack?"), t.s("con-a2", "Standard density, two to three weeks from signature at any campus with committed capacity below 85%. Liquid-cooled rows are quoted individually because the manifold work is real.")),
        (t.s("con-q3", "Can we audit the facility?"), t.s("con-a3", "Yes. SOC 2 Type II and ISO 27001 reports are available under NDA, and customers above 100 kW may run their own on-site audit annually at their own cost.")),
        (t.s("con-q4", "Are you selling us RMH Studios too?"), t.s("con-a4", "No. RMH Datacenter is a separate company inside the group and the platform is simply its largest tenant. Nothing about buying floor space obliges you to use anything else the group makes.")),
    ]
    .map(|(q, a)| {
        view! {
            <div>
                <dt>{q}</dt>
                <dd>{a}</dd>
            </div>
        }
    })
    .into_iter()
    .collect_view();
    view! {
        <section class="ct-faq" aria-labelledby="ct-faq-h">
            <h2 id="ct-faq-h" class="ct-h2">{t.s("con-faq-heading", "Four answers before you write")}</h2>
            <dl class="ct-qa">{rows}</dl>
        </section>
    }
}

/// `asked` is `?intent=`; an unknown one is Colocation.
pub fn page(asked: Option<&str>) -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let intent = INTENTS.into_iter().find(|desk| Some(*desk) == asked).unwrap_or(INTENTS[0]);
    let main = view! {
        <div class="ct-page">
            <header class="ct-head">
                {panel_head("contact", None)}
                <h1 class="ct-h1">{t.s("con-headline", "Send a load, not a product name.")}</h1>
                <p class="ct-lede">
                    {t.s("con-lede", "Kilowatts, cabinets, where your users are and what you have to be compliant with. That is enough to answer with the halls that fit — and the ones that do not, which is usually the more useful half.")}
                </p>
            </header>
            <div class="ct-main">
                <div class="ct-left">
                    <form id="ct-form" class="ct-form">
                        {board(intent)}
                        {fields()}
                    </form>
                </div>
                {log(intent)}
            </div>
            {desks()}
            {answers()}
        </div>
    };
    frame("contact", &format!("{ROOT}/contact"), main)
}
