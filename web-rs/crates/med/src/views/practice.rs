//! `/med/practice`: general interview questions by program, with practice mode (`ui/PracticePage.tsx`,
//! `engine/general-questions.ts`). A static set, readable signed out.

use leptos::prelude::*;
use site_ui::address::Address;
use site_ui::i18n::use_t;

#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::ui::PageHead;
use crate::ui::practice::{OptionGroup, PracticePanel, PracticeQuestion};

pub const READY: bool = true;

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    Vec::new()
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "Interview practice | RMH Med Schools".into(),
        description: "General medical school interview questions by program, with a practice timer.".into(),
        path: "/med/practice".into(),
        hidden: true,
        ..Default::default()
    })
}

#[derive(Clone, Copy)]
struct General {
    id: &'static str,
    /// `REG` is MD or DO, `PHD` is MD-PhD or DO-PhD.
    program: &'static str,
    category: &'static str,
    text: &'static str,
}

fn q(id: &'static str, program: &'static str, category: &'static str, text: &'static str) -> General {
    General { id, program, category, text }
}

/// The set, in the page's language. A reworded question needs a new id.
fn questions() -> Vec<General> {
    let t = use_t("medschools");
    vec![
        q("reg-why-medicine", "REG", "motivation", t.s("gq-reg-why-medicine", "Why do you want to practise medicine?")),
        q("reg-why-not-other", "REG", "motivation", t.s("gq-reg-why-not-other", "What other careers did you consider, and why did you choose medicine over them?")),
        q("reg-moment", "REG", "motivation", t.s("gq-reg-moment", "Describe one moment that made you sure this is the right path.")),
        q("reg-why-here-type", "REG", "motivation", t.s("gq-reg-why-here-type", "What are you looking for in a medical school, and what kind of training will suit you best?")),
        q("reg-tell-me", "REG", "about-you", t.s("gq-reg-tell-me", "Tell me about yourself.")),
        q("reg-strengths", "REG", "about-you", t.s("gq-reg-strengths", "What are your two greatest strengths, and how have they shown up in your work with other people?")),
        q("reg-weakness", "REG", "about-you", t.s("gq-reg-weakness", "Name a weakness you are working on. What have you done about it so far?")),
        q("reg-other-applicant", "REG", "about-you", t.s("gq-reg-other-applicant", "What would you want the committee to know about you that is not in your application?")),
        q("reg-ten-years", "REG", "about-you", t.s("gq-reg-ten-years", "Where do you picture yourself ten years after graduating?")),
        q("reg-ethics-refuse", "REG", "ethics", t.s("gq-reg-ethics-refuse", "A competent patient refuses a treatment you believe would help them. What do you do, and why?")),
        q("reg-ethics-error", "REG", "ethics", t.s("gq-reg-ethics-error", "You notice a teammate made a medication error that has not yet reached the patient. Walk me through your next steps.")),
        q("reg-ethics-family", "REG", "ethics", t.s("gq-reg-ethics-family", "A family asks you to keep a serious diagnosis from the patient. How do you respond?")),
        q("reg-ethics-resources", "REG", "ethics", t.s("gq-reg-ethics-resources", "Two patients need the same scarce resource and only one can have it. How would you think about the decision?")),
        q("reg-team-conflict", "REG", "teamwork", t.s("gq-reg-team-conflict", "Tell me about a disagreement with someone you worked with. How did it end, and what would you change?")),
        q("reg-team-lead", "REG", "teamwork", t.s("gq-reg-team-lead", "Describe a time you led without having the title. What did you do?")),
        q("reg-team-feedback", "REG", "teamwork", t.s("gq-reg-team-feedback", "Tell me about feedback that was hard to hear. What did you do with it?")),
        q("reg-fail", "REG", "resilience", t.s("gq-reg-fail", "Describe a time you failed at something that mattered to you. What came next?")),
        q("reg-stress", "REG", "resilience", t.s("gq-reg-stress", "Medical school is demanding. How do you keep going when the workload and the stress are both high?")),
        q("reg-gap", "REG", "resilience", t.s("gq-reg-gap", "Is there anything in your record, such as a grade, a gap or a retake, that you would like to explain?")),
        q("reg-health-system", "REG", "healthcare", t.s("gq-reg-health-system", "Which problem in how healthcare is delivered concerns you most, and what could a physician do about it?")),
        q("reg-health-access", "REG", "healthcare", t.s("gq-reg-health-access", "Why do some communities have worse access to care than others, and what part could you play in that?")),
        q("reg-health-patient", "REG", "healthcare", t.s("gq-reg-health-patient", "Tell me about a patient or a person you met in a clinical setting who stayed with you. Why?")),
        q("phd-why-mdphd", "PHD", "motivation", t.s("gq-phd-why-mdphd", "Why an MD-PhD and not just one of the two?")),
        q("phd-why-not-phd", "PHD", "motivation", t.s("gq-phd-why-not-phd", "Why not a PhD alone and a research career without the clinical training?")),
        q("phd-why-not-md", "PHD", "motivation", t.s("gq-phd-why-not-md", "Why not an MD alone, with research on the side?")),
        q("phd-years", "PHD", "motivation", t.s("gq-phd-years", "The training takes eight years or more. What will keep you committed through all of it?")),
        q("phd-research", "PHD", "research", t.s("gq-phd-research", "Describe your research to someone outside your field.")),
        q("phd-hypothesis", "PHD", "research", t.s("gq-phd-hypothesis", "What was the hypothesis of your main project, and how did you test it?")),
        q("phd-role", "PHD", "research", t.s("gq-phd-role", "Which parts of that project were your own idea or your own work, and which belonged to others?")),
        q("phd-failed-experiment", "PHD", "research", t.s("gq-phd-failed-experiment", "Tell me about an experiment that did not work. What did you conclude, and what did you try next?")),
        q("phd-next-step", "PHD", "research", t.s("gq-phd-next-step", "If your project continued for another year, what question would you ask next and how would you design it?")),
        q("phd-paper", "PHD", "research", t.s("gq-phd-paper", "Pick a paper you read recently. What did you find convincing, and what would you question?")),
        q("phd-career", "PHD", "career", t.s("gq-phd-career", "What would your working week look like after training, between the clinic and the laboratory?")),
        q("phd-translate", "PHD", "career", t.s("gq-phd-translate", "How would seeing patients change the research questions you choose to ask?")),
        q("phd-mentor", "PHD", "teamwork", t.s("gq-phd-mentor", "Describe the working relationship you want with a research mentor, and one you have had that taught you something.")),
        q("phd-clinic-exposure", "PHD", "healthcare", t.s("gq-phd-clinic-exposure", "What have you done to learn what clinical medicine is actually like, and what did it show you?")),
    ]
}

fn category(name: &str) -> &'static str {
    let t = use_t("medschools");
    match name {
        "motivation" => t.s("gq-cat-motivation", "Motivation"),
        "about-you" => t.s("gq-cat-about-you", "About you"),
        "ethics" => t.s("gq-cat-ethics", "Ethics"),
        "teamwork" => t.s("gq-cat-teamwork", "Teamwork"),
        "resilience" => t.s("gq-cat-resilience", "Resilience"),
        "healthcare" => t.s("gq-cat-healthcare", "Healthcare"),
        "research" => t.s("gq-cat-research", "Research"),
        _ => t.s("gq-cat-career", "Career"),
    }
}

#[component]
pub fn PracticePage() -> impl IntoView {
    let t = use_t("medschools");
    let all = StoredValue::new(questions());
    let program = RwSignal::new("REG".to_owned());
    let selected = RwSignal::new(None::<String>);
    let of_program = move || {
        let program = program.get();
        all.with_value(|all| all.iter().filter(|q| q.program == program).copied().collect::<Vec<_>>())
    };
    let rows = Memo::new(move |_| {
        of_program()
            .into_iter()
            .map(|q| PracticeQuestion { key: q.id.to_owned(), text: q.text.to_owned() })
            .collect::<Vec<_>>()
    });
    // The panel hears a new choice, not the same one again.
    let chosen = Memo::new(move |_| selected.get());
    let sub = view! {
        {t.s(
            "practice-page-intro",
            "Questions an interviewer may ask at any school. Choose one, set a timer and answer out loud. For a \
             school\u{2019}s own reported questions, open its Interviews tab.",
        )}
        " "
        <a href="/med" class="medapp-link">
            {t.s("ask-browse", "Browse schools")}
        </a>
    }
    .into_any();
    view! {
        <PageHead title=t.s("practice-page-title", "Interview practice") sub=sub />
        <div class="medapp-block">
            <div>
                <OptionGroup
                    label=t.s("practice-program-label", "Program")
                    value=program
                    options=vec![
                        ("REG".to_owned(), t.s("practice-program-reg", "MD or DO").to_owned()),
                        ("PHD".to_owned(), t.s("practice-program-phd", "MD-PhD or DO-PhD").to_owned()),
                    ]
                    on_change=Callback::new(move |next: String| {
                        program.set(next);
                        selected.set(None);
                    })
                />
            </div>
            <PracticePanel questions=rows select_key=chosen />
        </div>
        <div class="medapp-panel">
            <ul class="medapp-rows" aria-label=t.s("practice-list-label", "All questions")>
                {move || {
                    of_program()
                        .into_iter()
                        .map(|q| {
                            view! {
                                <li class="medapp-row items-center justify-between gap-4">
                                    <div class="medapp-row__body">
                                        <p class="medapp-text break-words">{q.text}</p>
                                        <p class="medapp-row__meta">{category(q.category)}</p>
                                    </div>
                                    <button
                                        type="button"
                                        data-slot="med-button"
                                        data-variant="tertiary"
                                        class="medapp-btn medapp-btn--tertiary"
                                        on:click=move |_| selected.set(Some(q.id.to_owned()))
                                    >
                                        {t.s("practice-this", "Practise this")}
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>
        </div>
    }
}
