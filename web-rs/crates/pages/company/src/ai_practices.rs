use leptos::prelude::*;

use crate::i18n::use_t;
use crate::layout::PageLayout;
use crate::link::Link;

#[component]
fn Section(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="space-y-3">
            <h2 class="text-xl font-semibold text-site-text">{title}</h2>
            {children()}
        </section>
    }
}

#[component]
fn Code(children: Children) -> impl IntoView {
    view! {
        <pre class="surface-field overflow-x-auto rounded-site p-4 font-mono text-sm leading-relaxed text-site-text">
            {children()}
        </pre>
    }
}

#[component]
fn P(children: Children) -> impl IntoView {
    view! { <p class="leading-relaxed text-site-text-muted">{children()}</p> }
}

#[component]
fn List<T: IntoView + 'static>(items: Vec<T>, #[prop(optional)] ordered: bool) -> impl IntoView {
    let items = items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view();
    if ordered {
        view! { <ol class="space-y-2 pl-5 leading-relaxed text-site-text-muted list-decimal">{items}</ol> }.into_any()
    } else {
        view! { <ul class="space-y-2 pl-5 leading-relaxed text-site-text-muted list-disc">{items}</ul> }.into_any()
    }
}

#[component]
pub fn AiPracticesPage() -> impl IntoView {
    let t = use_t("f-dev-ai");
    view! {
        <PageLayout title=t.s("title", "Coding with AI") back_to="/developer">
            <article class="max-w-[68ch] space-y-8 pb-12">
                <p class="text-lg leading-relaxed text-site-text">
                    {t
                        .s(
                            "lede",
                            "AI coding tools write a lot of our code. They are fast and confident, and they are wrong often enough that every line still needs an owner. That owner is you: the model writes a draft, you decide what ships.",
                        )}
                </p>
                <Section title=t.s("fails-title", "How AI gets code wrong")>
                    <P>
                        {t
                            .s(
                                "fails-body",
                                "Knowing the failure modes is most of the skill. Expect these and look for them every time:",
                            )}
                    </P>
                    <List items=vec![
                        t
                            .s(
                                "fails-1",
                                "It invents things that look real: functions, props, env vars, API options and file paths that do not exist in this repo.",
                            ),
                        t
                            .s(
                                "fails-2",
                                "It writes code that works but does not match ours: a hand-rolled fetch instead of our helper, a raw colour instead of a theme token, a new pattern next to an existing one.",
                            ),
                        t
                            .s(
                                "fails-3",
                                "It \"fixes\" a failing test by weakening the test, or a failing check by disabling it.",
                            ),
                        t
                            .s(
                                "fails-4",
                                "It says \"done\" or \"all tests pass\" without having run anything. Believe output you saw, not claims.",
                            ),
                        t
                            .s(
                                "fails-5",
                                "It quietly changes more than you asked: reformatting files, renaming things, touching unrelated code.",
                            ),
                    ] />
                </Section>
                <Section title=t.s("loop-title", "The loop for every change")>
                    <P>{t.s("loop-body", "These steps are in order. Skipping one is how most bad changes ship.")}</P>
                    <List
                        ordered=true
                        items=vec![
                            t
                                .s(
                                    "loop-1",
                                    "Start the session by pointing the tool at CLAUDE.md (the repo root) and the CLAUDE.md in the directory you are working in. They hold the rules below and the map of the codebase. Claude Code reads them automatically; other tools need to be told.",
                                ),
                            t
                                .s(
                                    "loop-2",
                                    "Describe the task precisely: what should change, where, and what \"done\" looks like. \"Fix the bug\" gets a guess; \"the check-in cards on /admin/alarms overlap at 1000px wide, fix the layout without changing their content\" gets a fix.",
                                ),
                            t
                                .s(
                                    "loop-3",
                                    "Ask for a plan before code for anything bigger than a few lines. Read it, push back, then let it write.",
                                ),
                            t
                                .s(
                                    "loop-4",
                                    "Keep changes small: one concern per change. A 40-file diff cannot be reviewed, so it will not be.",
                                ),
                            t
                                .s(
                                    "loop-5",
                                    "Run it yourself: the dev server, the page, the test. Then run the commit gate (below).",
                                ),
                            t
                                .s(
                                    "loop-6",
                                    "Read the whole diff (git diff) before committing, using the review checklist at the end of this page.",
                                ),
                            t
                                .s(
                                    "loop-7",
                                    "Commit with a message that says why, push a branch, open a pull request, wait for CI.",
                                ),
                        ]
                    />
                </Section>
                <Section title=t.s("rules-title", "Repo rules AI tools break most")>
                    <P>
                        {t
                            .s(
                                "rules-body",
                                "CLAUDE.md is the full list. These are the ones to check by hand in anything a model writes:",
                            )}
                    </P>
                    <List items=vec![
                        t
                            .s(
                                "rules-1",
                                "API routes are wrapped in defineHandler (from lib/api/handler.server). It does the session check, rate limit and input validation in the right order. A handler that does those itself is wrong even if it works.",
                            ),
                        t
                            .s(
                                "rules-2",
                                "Server-only code lives in files named *.server.ts and is never imported from client code. Getting this wrong fails at runtime, not at build time.",
                            ),
                        t
                            .s(
                                "rules-3",
                                "Every user-facing string goes through the t() function with a defaultValue, then pnpm i18n:extract. Changing the wording of a shipped string means a new key.",
                            ),
                        t
                            .s(
                                "rules-4",
                                "Colours, radii, shadows and fonts come from the theme tokens (bg-site-surface, rounded-site, …) and shared components in components/ui. No raw colours or hardcoded radii; CI rejects them.",
                            ),
                        t
                            .s(
                                "rules-5",
                                "Code under server/ imports lib/ with relative paths, never \"@/\". A wrong import there can ship a service that crashes on start.",
                            ),
                        t
                            .s(
                                "rules-6",
                                "Never hand-edit generated files (app/routeTree.gen.ts, lib/i18n/resources.*.ts). Regenerate them with their tools.",
                            ),
                        t
                            .s(
                                "rules-7b",
                                "Database changes come with a migration. Edit lib/db/schema and run pnpm db:migration to write it. Production applies migrations on deploy, and pnpm db:migrate applies them to your local database.",
                            ),
                        t
                            .s(
                                "rules-8",
                                "Validate all input with zod, rate-limit writes, and fetch user-supplied URLs only through lib/ssrf-guard.server.",
                            ),
                    ] />
                </Section>
                <Section title=t.s("gate-title", "The commit gate")>
                    <P>
                        {t
                            .s(
                                "gate-body",
                                "One command checks a change against the rules CI enforces: the design rules on the lines you added, the consistency tests, lint, the typechecker and the generated docs. Run it before every commit:",
                            )}
                    </P>
                    <Code>
                        {"pnpm hooks:install            # once per clone: runs the gate on git commit\npnpm check:consistency        # the staged change\npnpm check:consistency --base main   # the whole branch, before a PR\npnpm test                     # the test suite"}
                    </Code>
                    <P>
                        {t
                            .s(
                                "gate-rule",
                                "A failing gate is fixed, not bypassed. If a model suggests --no-verify or a skip variable to get past it, say no. If a rule is genuinely wrong for your change, change the rule in the same commit and say why in the message.",
                            )}
                    </P>
                </Section>
                <Section title=t.s("cicd-title", "What CI/CD does with your change")>
                    <List items=vec![
                        t
                            .s(
                                "cicd-1",
                                "Opening a pull request runs CI: typecheck, lint, the tests, a production build, a dependency audit, an integration suite, and the Go tests when Go code changed. Do not merge until all of them are green.",
                            )
                            .into_any(),
                        t
                            .s(
                                "cicd-2",
                                "Some pull requests also get an automated LLM \"senior engineer\" review that can block the merge. Treat its comments like a reviewer’s: fix them or reply with why not.",
                            )
                            .into_any(),
                        view! {
                            <strong class="text-site-text">
                                {t
                                    .s(
                                        "cicd-3",
                                        "Merging to main deploys to production. There is no staging step in between: merge only what you would ship right now.",
                                    )}
                            </strong>
                        }
                            .into_any(),
                        t
                            .s(
                                "cicd-4",
                                "The deploy runs the tests again, builds the images, migrates the database, then swaps the web servers one colour at a time and watches them for five minutes. If the new version fails its checks, it rolls back on its own and the deploy channel says so.",
                            )
                            .into_any(),
                        t
                            .s(
                                "cicd-5",
                                "A failed deploy or a failed rollback pages whoever is on call. If yours did, say so in the on-call channel and help fix it; the runbooks in docs/runbooks/oncall explain each alarm.",
                            )
                            .into_any(),
                        t
                            .s(
                                "cicd-6",
                                "Never commit to main directly, and never force-push to it. Work on a branch; if several AI sessions share one checkout, give each its own git worktree so they cannot switch each other’s branch.",
                            )
                            .into_any(),
                    ] />
                </Section>
                <Section title=t.s("secrets-title", "Secrets and AI tools")>
                    <List items=vec![
                        t
                            .s(
                                "secrets-1",
                                "Never paste a token, password, key or webhook URL into an AI chat, a Discord channel or an issue. Chats are logged, and channels are read by everyone in them.",
                            ),
                        t
                            .s(
                                "secrets-2",
                                "Secrets live in environment files on the server and in the GitHub and Cloudflare secret stores, never in the repo (it is public). When a tool needs a secret, have it read it from a file or prompt for it, without printing it.",
                            ),
                        t
                            .s(
                                "secrets-3",
                                "If a secret leaks anyway, rotate it: make a new one, put it where the old one was, delete the old one. Deleting the message is not enough.",
                            ),
                    ] />
                </Section>
                <Section title=t.s("review-title", "Reviewing what the model wrote")>
                    <P>{t.s("review-body", "Before you commit, every one of these should be a yes:")}</P>
                    <List items=vec![
                        t.s("review-1", "I have read every line of the diff and can explain it."),
                        t
                            .s(
                                "review-2",
                                "Every function, import and option it uses exists. I searched for it, I did not assume.",
                            ),
                        t
                            .s(
                                "review-3",
                                "It reuses our helpers and components instead of adding a second way to do the same thing.",
                            ),
                        t
                            .s(
                                "review-4",
                                "I ran it: the page renders, the endpoint answers, the test fails without the fix and passes with it.",
                            ),
                        t
                            .s(
                                "review-5",
                                "Input is validated, writes are rate-limited, and nothing new is reachable without the right sign-in.",
                            ),
                        t.s("review-6", "No test was weakened, skipped or deleted to make it pass."),
                        t.s("review-7", "Nothing outside the task changed."),
                        t.s("review-8", "The commit gate passes, and the commit message says why the change exists."),
                    ] />
                </Section>
                <Section title=t.s("stuck-title", "When you are stuck")>
                    <P>
                        {t
                            .s(
                                "stuck-body",
                                "Ask the model to explain the code or the error before asking it to fix anything, and check its explanation against the code. If a fix has not worked twice, stop and read the error yourself; the third guess is rarely better. Then ask a person.",
                            )}
                    </P>
                    <P>
                        {t
                            .s(
                                "stuck-links",
                                "The repo’s CLAUDE.md, CONTRIBUTING.md and docs/testing.md go deeper on everything here.",
                            )} {" "} <Link to="/developer" class="text-site-accent hover:underline">
                            {t.s("back-link", "Back to Developer")}
                        </Link>
                    </P>
                </Section>
            </article>
        </PageLayout>
    }
}
