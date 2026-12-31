//! The chain on the page (`ChainlinkGame.tsx`).

use daily::icons::Icon;
use daily::persist::{self, PuzzleResult, shapes};
use daily::seed::Day;
use daily::shell::{self, On, Page, Puzzle, Stat, Tone};
use daily::{leaderboard, leaderboard::Run, share};
use kit::{Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::{self, Wrong};

const MOST: usize = 6;

/// The links' fields, to put the keyboard in.
const FIELDS: [&str; MOST] = ["#link-0", "#link-1", "#link-2", "#link-3", "#link-4", "#link-5"];

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    Type(usize, String),
    Enter(usize),
    Add,
    Remove(usize),
    Submit,
    GiveUp,
}

#[derive(Debug)]
pub struct Chainlink {
    pub puzzle: engine::Puzzle,
    day: Day,
    pub chain: Vec<String>,
    errors: Vec<Option<Wrong>>,
    completed: bool,
    gave_up: bool,
    elsewhere: bool,
    score: f64,
}

impl Chainlink {
    fn length(&self) -> usize {
        self.chain.len() + 2
    }

    fn saved(&self) -> shapes::Chainlink {
        shapes::Chainlink {
            chain: self.chain.iter().map(|w| w.trim().to_owned()).collect(),
            completed: self.completed,
            gave_up: self.gave_up,
        }
    }

    fn add(&mut self, on: &mut On<Msg>) {
        if self.chain.len() >= MOST {
            return;
        }
        self.chain.push(String::new());
        self.errors.resize(self.chain.len(), None);
        on.cx.focus(FIELDS[self.chain.len() - 1]);
    }

    fn submit(&mut self, on: &mut On<Msg>) {
        self.errors = engine::check(&self.puzzle.start_word, &self.chain, &self.puzzle.end_word);
        if self.errors.iter().all(Option::is_none) {
            self.score = engine::score(self.length()) as f64;
            self.completed = true;
            on.finish(Self::MODE, self.score, None, &self.saved());
        }
    }
}

impl Puzzle for Chainlink {
    const MODE: &'static str = "chainlink";
    const NAME: &'static str = "Chainlink";
    const EMOJI: &'static str = "🔗";
    type Msg = Msg;

    fn new(day: Day, data: Option<&str>) -> Self {
        let puzzle = data
            .and_then(json::read::<engine::Puzzle>)
            .filter(|p| !p.start_word.is_empty())
            .unwrap_or_else(|| engine::generate(day));
        Self {
            puzzle,
            day,
            chain: vec![String::new()],
            errors: Vec::new(),
            completed: false,
            gave_up: false,
            elsewhere: false,
            score: 0.0,
        }
    }

    fn restore(&mut self, result: &PuzzleResult) -> bool {
        if shapes::Chainlink::has(&result.result_json) {
            let saved = shapes::Chainlink::read(&result.result_json);
            self.chain = saved.chain;
            self.completed = saved.completed;
            self.gave_up = saved.gave_up;
        } else {
            self.elsewhere = true;
            self.completed = true;
        }
        self.errors.clear();
        self.score = result.score;
        true
    }

    fn update(&mut self, msg: Msg, on: &mut On<Msg>) {
        if self.completed {
            return;
        }
        match msg {
            Msg::Type(i, value) => {
                if let Some(link) = self.chain.get_mut(i) {
                    *link = value;
                    if let Some(error) = self.errors.get_mut(i) {
                        *error = None;
                    }
                }
            }
            Msg::Enter(i) => {
                if self.chain.get(i).is_none_or(|w| w.trim().is_empty()) {
                    return;
                }
                if i + 1 == self.chain.len() && self.chain.len() < MOST {
                    self.add(on);
                } else if i + 1 < self.chain.len() {
                    on.cx.focus(FIELDS[i + 1]);
                } else {
                    self.submit(on);
                }
            }
            Msg::Add => self.add(on),
            Msg::Remove(i) => {
                if self.chain.len() > 1 && i < self.chain.len() {
                    self.chain.remove(i);
                    if i < self.errors.len() {
                        self.errors.remove(i);
                    }
                }
            }
            Msg::Submit => self.submit(on),
            Msg::GiveUp => {
                self.gave_up = true;
                self.completed = true;
                self.score = 0.0;
                on.finish(Self::MODE, 0.0, None, &self.saved());
            }
        }
    }

    fn view(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let subtitle = html! { (t.s("daily-puzzle", "Daily puzzle")) " · " (page.date) " · #" (page.number()) };
        let length = self.length();
        let next = engine::score(length);
        html! {
            (shell::header(Some(Icon::Link.draw("")), t.s("chainlink-title", "Chainlink"), Some(subtitle), html! {
                (shell::notice(Tone::Accent, Some(t.s("connect-words-instruction", "Connect the words through association")), Some(html! {
                    (t.s("build-chain-instruction", "Build a chain from start to end. Each adjacent pair must be associated."))
                })))
            }))
            (self.links())
            @if !self.completed {
                div data-key="actions" class="mt-6 flex flex-col gap-3" {
                    div class="flex flex-wrap items-center justify-center gap-2" {
                        @if self.chain.len() < MOST {
                            (shell::button(&shell::own(&Msg::Add), "default", "", false, html! {
                                (Icon::Plus.draw("size-4 shrink-0")) (t.s("add-link", "Add Link"))
                            }))
                        }
                        (shell::button(&shell::own(&Msg::Submit), "default", "", false, html! {
                            (Icon::Send.draw("size-4 shrink-0")) (t.s("submit-chain", "Submit Chain"))
                        }))
                        (shell::button(&shell::own(&Msg::GiveUp), "default", "", false, html! {
                            (Icon::X.draw("size-4 shrink-0")) (t.s("give-up", "Give Up"))
                        }))
                    }
                    p class="text-center text-xs text-site-text-muted" {
                        (t.count(
                            "chain-length-info",
                            "Chain length: {{length}} words · Par: {{par}} · Score if submitted: {{score}} pt",
                            "Chain length: {{length}} words · Par: {{par}} · Score if submitted: {{score}} pts",
                            next,
                        )
                        .replace("{{length}}", &length.to_string())
                        .replace("{{par}}", &self.puzzle.par_links.to_string())
                        .replace("{{score}}", &next.to_string()))
                    }
                }
            }
            @if self.completed {
                @if self.elsewhere {
                    (shell::played_elsewhere(self.score, None))
                } @else {
                    (self.result(page))
                }
            }
        }
    }

    fn run(&self) -> Option<Run> {
        self.completed.then(|| {
            let result = (!self.elsewhere).then(|| persist::raw(&self.saved()));
            shell::run(self.score, result, None)
        })
    }

    fn share(&self) -> String {
        share::chainlink(
            self.day.puzzle_number(),
            &self.puzzle.start_word,
            &self.puzzle.end_word,
            if self.gave_up { 0 } else { self.length() },
            self.score as i64,
            self.puzzle.par_links,
        )
    }
}

impl Chainlink {
    fn links(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let over = self.completed;
        let end = |n: usize, word: &str, label: &str| {
            html! {
                div class="flex items-center gap-3" {
                    span class="flex size-8 shrink-0 items-center justify-center rounded-full bg-site-bg-subtle text-xs font-bold text-site-accent" { (n) }
                    div class="surface-card flex flex-1 items-baseline gap-2 rounded-site-sm border border-site-accent/40 px-4 py-3" {
                        span class="text-lg font-bold tracking-wide text-site-text" { (word) }
                        span class="text-xs text-site-text-muted" { (label) }
                    }
                }
            }
        };
        html! {
            div data-key="links" class="flex flex-col gap-3" {
                (end(1, &self.puzzle.start_word, t.s("start-label", "start")))
                @for (i, word) in self.chain.iter().enumerate() {
                    @let error = self.errors.get(i).and_then(Option::as_ref).map(|wrong| match wrong {
                        Wrong::Empty => t.s("enter-a-word", "Enter a word").to_owned(),
                        Wrong::NoLink(a, b) => t.with("no-link-between", "No link between \"{{a}}\" and \"{{b}}\"", &[("a", a), ("b", b)]).into_owned(),
                    });
                    @let removable = !over && self.chain.len() > 1;
                    div data-key={ "link-" (i) } class="flex items-start gap-3" {
                        span class={ "mt-1.5 flex size-8 shrink-0 items-center justify-center rounded-full border text-xs font-bold "
                            (if error.is_some() { "border-site-danger/50 bg-site-danger/10 text-site-danger" } else { "border-site-border bg-site-surface text-site-text-muted" }) } { (i + 2) }
                        div class="flex min-w-0 flex-1 flex-col gap-1" {
                            div class="relative" {
                                form data-submit=(shell::own(&Msg::Enter(i))) {
                                    input data-slot="input" type="text" id=(&FIELDS.get(i).map_or("", |s| &s[1..])) value=(word)
                                        data-input=(shell::own(&Msg::Type(i, "$value".to_owned())))
                                        disabled[over]
                                        placeholder=(t.s("type-linking-word", "Type a linking word..."))
                                        aria-label=(t.with("link-word-label", "Link {{n}}", &[("n", &(i + 2))]))
                                        aria-invalid=[error.is_some().then_some("true")]
                                        aria-describedby=[error.is_some().then(|| format!("chainlink-err-{i}"))]
                                        autocomplete="off" spellcheck="false"
                                        class={ "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:h-11 "
                                            (if removable { "pe-12" } else { "" }) };
                                }
                                @if removable {
                                    button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm"
                                        data-do=(shell::own(&Msg::Remove(i))) aria-label=(t.s("remove-link", "Remove link"))
                                        class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::ICON) " absolute end-1 top-1/2 -translate-y-1/2 text-site-text-muted" } {
                                        (Icon::X.draw("size-4 shrink-0"))
                                    }
                                }
                            }
                            @if let Some(error) = &error {
                                p id={ "chainlink-err-" (i) } role="alert" class="text-xs text-site-danger" { (error) }
                            }
                        }
                    }
                }
                (end(self.chain.len() + 2, &self.puzzle.end_word, t.s("end-label", "end")))
            }
        }
    }

    fn result(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let gave_up = self.gave_up;
        let length = self.length();
        let p = &self.puzzle;
        let description = if gave_up {
            html! { (t.s("gave-up-message", "You gave up on today's puzzle.")) }
        } else {
            html! {
                (t.s("chain-complete-message-pre", "You connected")) " "
                span class="font-medium text-site-text" { (p.start_word) } " "
                (t.s("chain-complete-message-to", "to")) " "
                span class="font-medium text-site-text" { (p.end_word) } " "
                (t.s("chain-complete-message-in", "in")) " "
                (length) " " (t.s("links-label", "links."))
            }
        };
        let par = if !gave_up && length as i64 <= p.par_links { "🟢" } else { "🔴" };
        shell::stack(html! {
            (shell::result_card(
                if gave_up { Tone::Danger } else { Tone::Success },
                None,
                if gave_up { t.s("chain-broken", "Chain Broken") } else { t.s("chain-complete", "Chain Complete!") },
                Some(description),
                vec![
                    Stat::new(html! { (leaderboard::whole(self.score)) }, t.s("points-label", "points")).icon(Icon::Trophy.draw("")).tone(Tone::Warning),
                    Stat::new(html! { @if gave_up { "--" } @else { (length) } }, t.s("chain-length-label", "chain length")).icon(Icon::Link.draw("")),
                    Stat::new(html! { (p.par_links) }, t.s("par-label", "par")).icon(html! { (par) }),
                ],
            ))
            (shell::section(Some(Icon::Link.draw("")), Some(t.s("example-chain", "Example Chain")), html! {
                ol class="flex flex-col gap-2" {
                    @for (i, word) in p.example_chain.iter().enumerate() {
                        @let at_end = i == 0 || i + 1 == p.example_chain.len();
                        li class="flex flex-col gap-1" {
                            span class={ "self-start rounded-site-sm border px-3 py-1 text-sm font-medium text-site-text "
                                (if at_end { "border-site-accent/40 bg-site-bg-subtle" } else { "border-site-border bg-site-bg-subtle" }) } { (word) }
                            @if let Some(why) = p.explanations.get(i).filter(|w| i + 1 < p.example_chain.len() && !w.is_empty()) {
                                span class="ps-3 text-xs italic text-site-text-muted" {
                                    span aria-hidden="true" { "↓ " }
                                    (why)
                                }
                            }
                        }
                    }
                }
            }))
            (page.share_row(None))
            (shell::footnote(t.s("new-chain-tomorrow", "A new chain unlocks tomorrow — same for everyone worldwide.")))
        })
    }
}
