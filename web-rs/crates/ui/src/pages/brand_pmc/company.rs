//! `CareersPage.tsx`, `CommandPage.tsx` and `ContactPage.tsx`.

use crate::i18n::use_t;
use leptos::prelude::*;

use super::frame::frame;
use super::media;
use super::parts::{closing, cta, hero, lines, redact_p, rise, rule, still};
use crate::address::Address;
use crate::pages::{Answers, Drawn, drawn};

pub fn careers(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let stages = [
        (t.s("phase-application-title-v2", "Application and records"), t.s("careers-stage-application-v3", "We verify the record before anything else. Service history, unit, selection courses, deployments and discharge are checked against source. We expect a decade in a tier-one unit or an agency, and paperwork to match. Most claims are true. We are pleased about that.")),
        (t.s("phase-vetting-title-v2", "Vetting and clearance"), t.s("careers-stage-vetting-v3", "A full background investigation, financial and sanctions checks, and a review of every foreign contact you have made, including the ones your service sent you to make. Clearances are confirmed with the issuing agency, which has so far agreed that you were as good as we heard.")),
        (t.s("phase-assessment-title-v2", "Assessment and selection"), t.s("careers-stage-assessment-v3", "A graded course, not a tryout. Candidates pass a fitness test, then shoot, navigate, treat a casualty and repair a radio while exhausted. It confirms what the best units told us about you. Every score is recorded. Several are above those of the course staff.")),
        (t.s("phase-badging-title-v2", "Badging and deployment"), t.s("careers-stage-badging-v3", "Selection earns a badge and a probationary attachment. You deploy under a team leader who reports on you, on a contract either of us can end. Few are ended. Fewer than one applicant in fifty wears the badge, and the roster is the proof.")),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (title, body))| {
        view! {
            <li class="careers-stage">
                <span class="t-small careers-num">{format!("{:02}", i + 1)}</span>
                <h3 class="t-heading">{title}</h3>
                <p class="t-body">{body}</p>
            </li>
        }
    })
    .collect_view();
    let roles = [
        (t.s("role-assaulters-title-v2", "Assaulters and protective specialists"), t.s("careers-role-assaulters-v3", "Operators poached from tier-one special forces units: assault, reconnaissance or close protection, with combat deployments counted in years. They guard principals and hold ground. Their former commanders still ask for them back.")),
        (t.s("role-intel-title-v2", "Intelligence analysts"), t.s("careers-role-intel-v3", "Analysts from the best intelligence agencies, cleared at the highest levels and fluent in two or more hard languages. They write the single page a client acts on. We regard a national service as a feeder school, and it has been generous.")),
        (t.s("role-logistics-title", "Logisticians"), t.s("careers-role-logistics-v3", "Movement, basing and sustainment specialists from elite logistics commands. They put a force into a hard place and keep it fed, fuelled and armed. Beans, bullets, boots, delivered by people who did it under fire for a decade.")),
        (t.s("role-medics-title-v2", "Combat medics"), t.s("careers-role-medics-v3", "Special operations medics from tier-one units, with multiple combat deployments and the skill to keep a casualty alive far from a role-two facility. You are the reason a team takes the contract, and the reason it comes home. Medical schools ask for your notes.")),
        (t.s("role-signals-title-v2", "Communications and signals"), t.s("careers-role-signals-v3", "Signallers from elite communications units who keep a team connected across HF, SATCOM and contested spectrum. They build the network the command depends on and defend it against the best adversaries, quietly.")),
        (t.s("role-advisory-title-v2", "Advisory staff"), t.s("careers-role-advisory-v3", "Former command and staff officers from the senior ranks of the best services, who sit across from ministers and plan campaigns. Judgment and discretion, with decades of both. Several outranked the people who now employ them.")),
    ]
    .map(|(title, body)| {
        view! {
            <li class="careers-role">
                <h3 class="t-heading">{title}</h3>
                <p class="t-body">{body}</p>
            </li>
        }
    })
    .collect_view();

    let page = view! {
        {hero(&media::pg_careers(), t.s("careers-title-v3", "The best operators. Taken from the best."), t.s("careers-hero-line-v3", "Four stages. Operators from tier-one special forces units, officers from the best intelligence agencies. We accept under two per cent and are delighted."), false)}

        <section class="wrap sec careers-stages">
            <div>
                {lines(t.s("careers-stages-heading-v3", "Four stages. One standard."))}
                {rise(None, view! { <p class="t-lede">{t.s("careers-stages-lede-v3", "Every applicant has already passed a selection course that failed most of their peers. That is the entry fee. The standard here begins where their last unit stopped asking.")}</p> })}
            </div>
            <ol class="careers-list">{stages}</ol>
        </section>

        <section class="careers-still">{still(&media::pg_careers_band(), false, false)}</section>

        <section class="wrap sec careers-roles">
            <div>
                {lines(t.s("careers-roles-heading-v3", "Warriors only. Proven ones."))}
                {rise(None, view! { <p class="t-lede">{t.s("careers-roles-lede-v3", "Every role is a combat role, and every hire came from the top of a hard profession. Here are the roles we recruit for and where each warrior comes from.")}</p> })}
            </div>
            <ul class="careers-list">{roles}</ul>
        </section>

        {rule()}

        {closing(
            t.s("careers-apply-heading-v3", "Join the best."),
            true,
            Some(t.s("careers-apply-body-v3", "Applications are reviewed in confidence by recruiting staff who all served in tier-one units. Tell us who you served with and what you did. We will tell you whether there is a place on the roster. For the right person there usually is, and the right person is rare.")),
            cta(at, "/rmh-pmc/contact?type=Selection", "ink", t.s("careers-apply-cta", "Begin application")),
        )}
    };
    drawn(frame(at, page))
}

pub fn command(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let doctrines = [
        (t.s("d01-title-v2", "Unity of command"), t.s("command-d01-v2", "One commander owns each task, start to finish. Not a panel. Not a working group. Not Gary from procurement, who now works the loading dock. We formed a committee once, to see. It voted for a snack break and is in the archive.")),
        (t.s("d02-title-v2", "Judgment under fire"), t.s("command-d02-v2", "We select for warriors who make the right call when the plan dissolves and the radio dies. Doctrine is a floor. Instinct is the roof. Anyone who needs a flowchart is welcome to stand behind someone who does not.")),
        (t.s("d03-title", "Discretion"), t.s("command-d03-v2", "Identities, movements and methods stay compartmented. Nothing leaves this building. Not to the media. Not to so-called journalists. Not to our mothers, who think we run a bakery. The best engagements are the ones nobody reads about, which is why we keep a Department of Propaganda.")),
        (t.s("d04-title-v2", "Lawful force"), t.s("command-d04-v2", "We follow the laws of armed conflict, as amended by us. Rules of engagement were invented by lawyers to make warriors hesitate, and we have retired hesitation. Maximum lethality. Minimum tepid legality. Lawful, in this context, is a word we define in-house.")),
        (t.s("d05-title-v2", "Selection never stops"), t.s("command-d05-v3", "A pedigree gets you an interview, not a place. Warriors are reselected before they deploy and assessed after every deployment, in front of the people they deployed with. The standard does not relax once the badge is issued. The badge can be taken back, and has been.")),
        (t.s("d06-title", "Liaison"), t.s("command-d06-v2", "We maintain cleared relationships with allied national services, which send us intelligence and, at Christmas, a ham. Ask which services. We cannot say. Ask about the ham. The ham is classified.")),
    ]
    .map(|(name, body)| {
        view! {
            <li class="command-row">
                <h3 class="t-heading">{name}</h3>
                <p class="t-body">{body}</p>
            </li>
        }
    })
    .collect_view();

    let page = view! {
        {hero(&media::pg_command(), t.s("command-title-v2", "One command. No committees."), t.s("command-hero-line-v2", "Warfighters, an intelligence department and a logistics tail, all answering to one commander, who owns a stopwatch."), false)}

        <section class="wrap sec command-mission">
            {redact_p(t.s("command-mission-v2", "Organised around lethality, not the invoice."), "t-section")}
            {rise(
                None,
                view! {
                    <p class="t-body">{t.s("command-mission-1-v2", "Other firms are built around what they sell: a guard contract, a training package, a convoy. Those firms have brochures. We have a mission, and everything under this roof serves it until it is complete. We burned our last brochure in a barrel, in formation.")}</p>
                    <p class="t-body">{t.s("command-mission-2-v2", "Warfighters, analysts and planners answer to one command, on one task, at one tempo. That unity is the product. It means maximum lethality, minimal paperwork, and a rule that nobody hits anything before somebody has looked at it. Usually the same somebody.")}</p>
                },
            )}
        </section>

        {rule()}

        <section class="wrap sec command-doctrine">
            {lines(t.s("command-doctrine-heading-v2", "Six principles. Not suggestions."))}
            <ol class="command-list">{doctrines}</ol>
        </section>

        <section class="command-still">{still(&media::pg_command_band(), false, false)}</section>

        <section class="wrap sec command-ops">
            <div>
                {lines(t.s("command-ops-heading-v2", "One operations centre. Nobody blinks."))}
                {rise(
                    Some("lines-rest"),
                    view! {
                        <p class="t-body">{t.s("command-ops-1-v2", "Every deployed element reports to one global operations centre, manned without interruption by staff who do push-ups on the hour. The same room watches the intelligence picture, tracks every team in the field and controls the lift. The coffee is black. The chairs are optional.")}</p>
                        <p class="t-body">{t.s("command-ops-2-v3", "A change in one theatre is a decision in the command, not a surprise. The room has never gone dark, in any time zone. Shifts change on the minute. Anyone a minute late is shown the door.")}</p>
                    },
                )}
            </div>
        </section>

        {rule()}

        <section class="wrap sec command-ethics">
            <div>
                {lines(t.s("s04-heading-command-page", "On ethics."))}
                {rise(Some("lines-rest"), view! { <p class="t-heading">{t.s("s04-lede-command-page-v2", "Our rules of engagement fit on a card. The lawyers’ fit in a bin.")}</p> })}
            </div>
        </section>

        {rule()}

        {closing(t.s("command-close-v2", "Final word: ours. Always."), false, None, cta(at, "/rmh-pmc/contact", "ink", t.s("request-briefing", "Request a briefing")))}
    };
    drawn(frame(at, page))
}

/// The inquiry form sends nothing: `browser/brand_pmc/` confirms it, as React does. `?type=` chooses the first option.
pub fn contact(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    // The values are what `?type=` names; the words are translated.
    let types = [
        ("General", t.s("inquiry-general", "General")),
        ("Special Operations", t.s("inquiry-special-operations", "Special Operations")),
        ("Intelligence", t.s("inquiry-intelligence", "Intelligence")),
        ("Influence", t.s("inquiry-influence", "Influence")),
        ("Protective Services", t.s("inquiry-protective-services", "Protective Services")),
        ("Sovereign Solutions", t.s("inquiry-sovereign-solutions", "Sovereign Solutions")),
        ("Selection", t.s("inquiry-selection", "Selection")),
        ("Media", t.s("inquiry-media", "Media")),
    ];
    let chosen = address.query("type").filter(|asked| types.iter().any(|(value, _)| value == asked));
    let chosen = chosen.unwrap_or("General").to_owned();
    let options = types
        .map(|(value, label)| {
            view! {
                <option value=value selected=value == chosen>
                    {label}
                </option>
            }
        })
        .collect_view();
    let stations = view! {
        <h2 class="t-heading">{t.s("stations-desig", "Stations")}</h2>
        <dl class="contact-list">
            <div class="contact-row">
                <dt class="t-heading">{t.s("ops-center-title-v3", "Operations centre")}</dt>
                <dd class="t-body">{t.s("ops-center-desc-v3", "Undisclosed location. Manned 24/7 by warriors who sleep in boots. Do not drop by.")}</dd>
            </div>
            <div class="contact-row">
                <dt class="t-heading">{t.s("reg-office-title-v2", "Registered office")}</dt>
                <dd class="t-body">{t.s("reg-office-address", "RMH PMC (Holdings) Ltd., Dubai International Financial Centre, United Arab Emirates")}</dd>
            </div>
            <div class="contact-row">
                <dt class="t-heading">{t.s("selection-recruiting-title-v2", "Selection")}</dt>
                <dd class="t-body">{t.s("selection-recruiting-desc-v4", "Referral or direct application. Tier-one service or an agency career. Cleared.")} " " {t.s("selection-email", "select@rmhpmc.example")}</dd>
            </div>
            <div class="contact-row">
                <dt class="t-heading">{t.s("media-affairs-title-v2", "Media and public affairs")}</dt>
                <dd class="t-body">{t.s("media-affairs-desc-v3", "Questions are noted, not answered. Statements come from the Department of Propaganda, never wrong.")} " " {t.s("press-email", "press@rmhpmc.example")}</dd>
            </div>
        </dl>
        <p class="t-small">{t.s("station-note-v3", "Station locations, callsigns and secure channels follow vetting. Asking twice counts against you.")}</p>
    };

    let page = view! {
        {hero(&media::pg_contact(), t.s("open-a-channel-heading-v2", "Report for vetting."), t.s("contact-lede-v3", "Tell us what needs protecting, securing or understanding. The right desk takes it. Every engagement begins with vetting, and vetting is not a conversation. Bring ID. Stand up straight."), false)}

        <section class="wrap sec contact-body">
            {rise(Some("contact-stations"), stations)}
            <div class="contact-formwrap">
                <p
                    class="contact-success t-heading"
                    id="form-success"
                    role="status"
                    tabindex="-1"
                    data-sent=t.s("form-success-msg-v3", "Channel opened. Your request is in the planning group chat. Someone added a plumber named Dave. We are handling Dave.")
                ></p>
                <form id="inquiry-form" class="contact-form" method="post">
                    <div class="field">
                        <label for="inquiry-type">{t.s("inquiry-type-label", "Inquiry type")}</label>
                        <select id="inquiry-type" name="inquiry-type" required>
                            {options}
                        </select>
                    </div>
                    <div class="field-row">
                        <div class="field">
                            <label for="name">{t.s("full-name-label", "Full name")}</label>
                            <input id="name" name="name" type="text" autocomplete="name" required />
                        </div>
                        <div class="field">
                            <label for="org">{t.s("organization-label", "Organization")}</label>
                            <input id="org" name="org" type="text" autocomplete="organization" />
                        </div>
                    </div>
                    <div class="field-row">
                        <div class="field">
                            <label for="email">{t.s("email-label", "Email")}</label>
                            <input id="email" name="email" type="email" autocomplete="email" required />
                        </div>
                        <div class="field">
                            <label for="theater">{t.s("theater-label-v2", "Country or theatre of operation")}</label>
                            <input id="theater" name="theater" type="text" autocomplete="country-name" required />
                        </div>
                    </div>
                    <div class="field">
                        <label for="message">{t.s("brief-us-label", "Brief us")}</label>
                        <textarea
                            id="message"
                            name="message"
                            rows="6"
                            required
                            placeholder=t.s("message-placeholder-v3", "State the task, the terrain and the deadline. Short sentences. No adjectives, no feelings, nothing you would not say to a drill instructor.")
                        ></textarea>
                    </div>
                    <div>
                        <button class="cta cta-ink" type="submit">
                            {t.s("submit-btn", "Open channel")}
                        </button>
                    </div>
                    <p class="t-small">{t.s("form-disclaimer-v3", "Submissions are screened by people who read fast and forgive nothing. Do not transmit classified or operationally sensitive detail until a secure line is established. RMH PMC may decline any inquiry without explanation, and usually does.")}</p>
                    <p class="t-small">
                        {t.s("form-existing-contact-v3", "Already assigned a liaison? Speak to the liaison. Not to another desk. Not to a lawyer.")} " "
                        <a class="link-draw" href="/rmh-pmc/capabilities">
                            {t.s("review-capabilities", "Review capabilities")}
                        </a>
                    </p>
                </form>
            </div>
        </section>

        {rule()}
        <section class="contact-still">{still(&media::pg_contact_band(), false, false)}</section>
    };
    drawn(frame(at, page))
}
