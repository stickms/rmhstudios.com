//! /rmh-research/reports/optimization (`components/optimization/`): the report on how the site is kept fast.

use leptos::prelude::*;

use super::reports::{contents, contents_act};
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};

/// One part: its name in the margin, its typed note, its lede, its content.
fn op(
    id: &'static str,
    parts: &[(&'static str, &'static str)],
    note: &'static str,
    lede: &'static str,
    content: impl IntoView + 'static,
) -> AnyView {
    let title = parts.iter().find(|p| p.0 == id).map_or("", |p| p.1);
    let inner = view! {
        <p class="pp-opt-note">{note}</p>
        {(!lede.is_empty()).then(|| view! { <p class="pp-opt-intro">{lede}</p> })}
        {content}
    };
    kit::part(title, id, true, inner)
}

fn numbered(rows: impl IntoIterator<Item = (&'static str, &'static str, Option<&'static str>)>) -> AnyView {
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (title, body, tag))| {
            view! {
                <li>
                    <span class="pp-row-n">{kit::fig(i as i64 + 1)}</span>
                    <div>
                        <h3 class="pp-opt-h3">{title}</h3>
                        <p class="pp-opt-text">{body}</p>
                        {tag.map(|tag| view! { <p class="pp-opt-tag">{tag}</p> })}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <ol class="pp-rows pp-rows--numbered">{rows}</ol> }.into_any()
}

fn titled(rows: impl IntoIterator<Item = (&'static str, &'static str)>) -> AnyView {
    let rows = rows
        .into_iter()
        .map(|(title, body)| {
            view! {
                <li><div><h3 class="pp-opt-h3">{title}</h3><p class="pp-opt-text">{body}</p></div></li>
            }
        })
        .collect_view();
    view! { <ul class="pp-rows">{rows}</ul> }.into_any()
}

fn specs(rows: impl IntoIterator<Item = (&'static str, &'static str)>) -> impl IntoView {
    kit::facts(
        rows.into_iter()
            .map(|(term, desc)| kit::Fact {
                label: term.to_owned(),
                value: view! { <span class="pp-opt-text">{desc}</span> }.into_any(),
                copy: None,
                typed: false,
            })
            .collect(),
    )
}

fn glance(t: T, label: &str) -> AnyView {
    let stats = [
        ("292 KB", t.s("pp-opt-stat-payload", "Active-language client payload, down from 866 KB")),
        ("~40 s", t.s("pp-opt-stat-build", "Full production build across 7,830 modules")),
        ("50 ms", t.s("pp-opt-stat-intent", "Intent-preload, before you even click")),
        ("40–110 s", t.s("pp-opt-stat-deploy", "Trimmed from every changed deploy")),
    ];
    let rows = stats.into_iter().map(|(figure, label)| vec![figure.into_any(), label.into_any()]).collect();
    let columns = [t.s("pp-opt-glance-th-figure", "Figure"), t.s("pp-opt-glance-th-measure", "What it measures")];
    let payload = t.s("pp-opt-bars-payload", "Client language payload");
    let series =
        |name: &str, value| kit::Series { name: name.to_owned(), values: vec![(payload.to_owned(), value, None)] };
    let content = view! {
        <div class="pp-opt-glance">{kit::table(t.s("pp-opt-glance-caption", "The four headline figures, each as measured."), &columns, &[true, false], rows)}</div>
        <div class="pp-opt-bars">
            {kit::bars(
                false,
                vec![series(t.s("pp-opt-bars-before", "Before: all languages"), 866), series(t.s("pp-opt-bars-after", "After: your language only"), 292)],
                "KB",
                t.s("pp-opt-bars-caption", "The eager client payload in kilobytes, both bars on one scale."),
                "pp-opt-bars-table",
                Some(t.s("pp-opt-bars-heading", "Measure")),
            )}
        </div>
    };
    kit::part(label, "opt-glance", true, content)
}

fn runtime(t: T, parts: &[(&'static str, &'static str)]) -> AnyView {
    let runtime = [
        (t.s("pp-opt-rt-ssr-title", "Seeded, server-rendered first paint"), t.s("pp-opt-rt-ssr-body", "The server resolves your session and the page’s data in a single pass, so the app renders signed-in and populated on the very first paint, with no spinner, no flash of signed-out and no client-side waterfall."), Some(t.s("pp-opt-rt-ssr-tag", "SSR · Route loaders"))),
        (t.s("pp-opt-rt-prefetch-title", "Prefetched on intent"), t.s("pp-opt-rt-prefetch-body", "Hover or focus a link and we quietly preload its data 50 ms later. The real click then renders from a warm 30-second cache, so navigation feels instant because the work already happened."), Some(t.s("pp-opt-rt-prefetch-tag", "Intent preload"))),
        (t.s("pp-opt-rt-optimistic-title", "Optimistic everything"), t.s("pp-opt-rt-optimistic-body", "Likes, posts, comments, and bookmarks apply the instant you act, then reconcile with the authoritative server record, rolling back only if the write truly fails. One shared apply / commit / rollback primitive powers it all."), Some(t.s("pp-opt-rt-optimistic-tag", "Optimistic writes"))),
        (t.s("pp-opt-rt-needed-title", "Ship only what’s needed"), t.s("pp-opt-rt-needed-body", "Routes are code-split, heavy libraries (3D, editors, audio) are externalized from the main bundle, and we load only your language. The eager locale payload dropped from 866 KB to 292 KB."), Some(t.s("pp-opt-rt-needed-tag", "Code splitting"))),
        (t.s("pp-opt-rt-images-title", "Images that adapt"), t.s("pp-opt-rt-images-body", "Everything is re-encoded to WebP, sized down the wire with srcset, and blurred-up while it loads. Our image proxy is SSRF-guarded and cached immutably for a year."), Some(t.s("pp-opt-rt-images-tag", "WebP · srcset · blur-up"))),
        (t.s("pp-opt-rt-realtime-title", "Real-time without polling"), t.s("pp-opt-rt-realtime-body", "The feed streams over Server-Sent Events instead of hammering the API on a timer, and a service worker serves immutable assets instantly, which keeps the app usable even offline."), Some(t.s("pp-opt-rt-realtime-tag", "SSE · Service worker"))),
    ];
    let render = [
        (t.s("pp-opt-render-ssr-term", "Server-side render"), t.s("pp-opt-render-ssr-desc", "The first response is a finished page, not an empty shell waiting on JavaScript. TanStack Start renders on the server and sends HTML the browser can paint straight away.")),
        (t.s("pp-opt-render-session-term", "Session seeding"), t.s("pp-opt-render-session-desc", "The root loader resolves your session on the server, so the shell renders signed-in on the very first paint instead of flashing signed-out while a client request catches up.")),
        (t.s("pp-opt-render-loaders-term", "Route loaders"), t.s("pp-opt-render-loaders-desc", "Each route fetches its data on the server, or on intent-preload, through a shared server helper, so the page arrives already populated. There is no client-side request waterfall on mount.")),
        (t.s("pp-opt-render-lang-term", "Exact-language hydration"), t.s("pp-opt-render-lang-desc", "Only your active language is serialized into the render payload, so the client picks up in the right language synchronously, with no flash of English and no re-render to swap it.")),
        (t.s("pp-opt-render-discipline-term", "Render discipline"), t.s("pp-opt-render-discipline-desc", "Hot components are memoized and subscribe to only the slice of state they use, so a like or a new post re-renders the one card that changed, not the whole timeline.")),
    ];
    let bundle = [
        (t.s("pp-opt-bundle-split-term", "Code-split routes"), t.s("pp-opt-bundle-split-desc", "Every route is its own async chunk, so heavy screens, such as the 3D games and the code editor, never weigh down the entry bundle for someone who just opened the feed.")),
        (t.s("pp-opt-bundle-libs-term", "Externalized heavy libraries"), t.s("pp-opt-bundle-libs-desc", "three.js, Monaco, PixiJS, and Tone.js are split into their own vendor chunks (Monaco is even split by editor area), so you download them only when you reach a screen that actually needs them.")),
        (t.s("pp-opt-bundle-lang-term", "One language, not all"), t.s("pp-opt-bundle-lang-desc", "The eager locale payload dropped from 866 KB to 292 KB by shipping only the default language up front. The rest are code-split and load on demand.")),
        (t.s("pp-opt-bundle-weight-term", "Dead weight removed"), t.s("pp-opt-bundle-weight-desc", "console.log and debug calls are stripped from production, source maps and compressed-size reporting are off in CI, and tree-shaking prunes anything nothing references.")),
    ];
    let build = [
        (t.s("pp-opt-bt-graph-title", "One parallel build graph"), t.s("pp-opt-bt-graph-body", "Images build as a single BuildKit DAG (COMPOSE_BAKE), folding the server build under the client build’s shadow for 30–90 seconds off every changed build."), None),
        (t.s("pp-opt-bt-caches-title", "Caches that survive"), t.s("pp-opt-bt-caches-body", "The pnpm store, the Vite/Vinxi cache, and a shared BuildKit registry cache persist across builds, with disk-aware pruning that keeps the cache warm instead of nuking it."), None),
        (t.s("pp-opt-bt-context-title", "A lean build context"), t.s("pp-opt-bt-context-body", "Half a gigabyte of static PDFs is served off-host, shrinking the build context from ~520 MB to ~30 MB. Images are smaller, pulls are faster and cold builds are far fewer."), None),
        (t.s("pp-opt-bt-plugin-title", "A compiler plugin we wrote"), t.s("pp-opt-bt-plugin-body", "Our stub-server-files Vite plugin swaps server-only modules for stubs on the client, so Node-only dependency trees never reach the browser bundle. We also pre-filtered it to cut its own build cost."), None),
        (t.s("pp-opt-bt-measured-title", "Measured, never guessed"), t.s("pp-opt-bt-measured-body", "Every stage is profiled (client 16 s, SSR 12 s, Nitro 7 s), so we optimize against real numbers and record what worked, and what didn’t."), None),
    ];
    let pipeline = [
        (t.s("pp-opt-buildspec-vite-term", "Vite + Rolldown"), t.s("pp-opt-buildspec-vite-desc", "The production build runs three passes (client at ~16 s over 7,830 modules, SSR at ~12 s, and the Nitro server bundle at ~7 s) for roughly 40 seconds steady-state.")),
        (t.s("pp-opt-buildspec-stub-term", "stub-server-files"), t.s("pp-opt-buildspec-stub-desc", "A Vite plugin we wrote replaces every server-only module with a stub in the browser build, so Node-only trees never enter the client graph. We pre-filtered its resolver to skip ~99% of imports, cutting its own share of build time from 37% to 30%.")),
        (t.s("pp-opt-buildspec-traced-term", "Traced server deps"), t.s("pp-opt-buildspec-traced-desc", "Heavy native and server-only packages are externalized from the server bundle and traced into the output, so the bundler transforms far fewer modules per build.")),
        (t.s("pp-opt-buildspec-parallel-term", "Parallel service bundle"), t.s("pp-opt-buildspec-parallel-desc", "The standalone realtime services are bundled separately with esbuild, off the critical Vite path, so they never serialize behind the main build.")),
    ];
    view! {
        {op("opt-runtime", parts, t.s("pp-opt-note-runtime", "At runtime"), t.s("pp-opt-sub-runtime", "Perceived speed is engineered. These techniques make the app feel one step ahead of you."), numbered(runtime))}
        {op("opt-render", parts, t.s("pp-opt-note-render", "The rendering pipeline"), t.s("pp-opt-sub-render", "The path from a request to a usable screen is where perceived speed is won or lost. This is how ours is wired."), specs(render))}
        {op("opt-bundle", parts, t.s("pp-opt-note-bundle", "The bundle"), t.s("pp-opt-sub-bundle", "The cheapest byte is the one we never send, so we are strict about what reaches your browser."), specs(bundle))}
        {op("opt-build", parts, t.s("pp-opt-note-build", "At build & deploy"), t.s("pp-opt-sub-build", "Speed includes how quickly we can get a fix in front of you, so we profile and tune the pipeline too."), numbered(build))}
        {op("opt-buildpipe", parts, t.s("pp-opt-note-buildpipe", "Inside the build"), t.s("pp-opt-sub-buildpipe", "A fast build is a fast feedback loop. Every stage is understood, profiled, and tuned."), specs(pipeline))}
    }
    .into_any()
}

fn results(t: T, parts: &[(&'static str, &'static str)]) -> AnyView {
    let deploy = [
        (t.s("pp-opt-deploy-parallel-title", "Build in parallel"), t.s("pp-opt-deploy-parallel-body", "Images build as a single BuildKit DAG (COMPOSE_BAKE), so the server image builds under the client build’s shadow instead of after it. A changed build saves 30 to 90 seconds."), None),
        (t.s("pp-opt-deploy-cache-title", "Reuse the cache"), t.s("pp-opt-deploy-cache-body", "The pnpm store and the Vite cache persist across builds as cache mounts, and a shared BuildKit registry cache lets separate machines warm each other."), None),
        (t.s("pp-opt-deploy-warm-title", "Keep the cache warm"), t.s("pp-opt-deploy-warm-body", "When disk gets tight we trim stale cache mounts surgically instead of wiping everything, which avoids a minutes-long cold rebuild of three.js and native modules."), None),
        (t.s("pp-opt-deploy-lean-title", "Ship a lean image"), t.s("pp-opt-deploy-lean-body", "Half a gigabyte of static PDFs is served off-host, so the build context and runtime image are ~500 MB lighter. That means faster pulls, faster boots and fewer cold builds."), None),
        (t.s("pp-opt-deploy-boots-title", "Skip needless boots"), t.s("pp-opt-deploy-boots-body", "Per-deploy container steps that don’t apply to a given change are gated out, trimming another handful of seconds off every deploy."), None),
    ];
    let milestones = [
        (
            t.s("pp-opt-ms-lang-metric", "Client language payload"),
            t.s("pp-opt-ms-lang-before", "866 KB (all languages)"),
            t.s("pp-opt-ms-lang-after", "292 KB (yours only)"),
            t.s("pp-opt-ms-lang-result", "−66% eager JS; other locales load on demand"),
        ),
        (
            t.s("pp-opt-ms-docker-metric", "Docker build context"),
            t.s("pp-opt-ms-docker-before", "~520 MB"),
            t.s("pp-opt-ms-docker-after", "~30 MB"),
            t.s("pp-opt-ms-docker-result", "−94%; smaller images, fewer cold builds"),
        ),
        (
            t.s("pp-opt-ms-deploy-metric", "Deploy wall-clock"),
            t.s("pp-opt-ms-deploy-before", "serial build + boots"),
            t.s("pp-opt-ms-deploy-after", "parallel DAG + gated boots"),
            t.s("pp-opt-ms-deploy-result", "40–110 s faster per changed deploy"),
        ),
        (
            t.s("pp-opt-ms-convo-metric", "Opening a conversation"),
            t.s("pp-opt-ms-convo-before", "fetched the entire inbox"),
            t.s("pp-opt-ms-convo-after", "loader seeds one participant"),
            t.s("pp-opt-ms-convo-result", "a whole request eliminated"),
        ),
        (
            t.s("pp-opt-ms-plugin-metric", "Build-plugin overhead"),
            t.s("pp-opt-ms-plugin-before", "37% of build time"),
            t.s("pp-opt-ms-plugin-after", "30% of build time"),
            t.s("pp-opt-ms-plugin-result", "a one-line resolver pre-filter"),
        ),
    ];
    let milestones = milestones
        .into_iter()
        .map(|(metric, before, after, result)| {
            vec![metric.into_any(), before.into_any(), view! { <b>{after}</b> }.into_any(), result.into_any()]
        })
        .collect();
    let columns = [
        t.s("pp-opt-ms-th-metric", "Improvement"),
        t.s("pp-opt-ms-th-before", "Before"),
        t.s("pp-opt-ms-th-after", "After"),
        t.s("pp-opt-ms-th-result", "Result"),
    ];
    let table = kit::table(
        t.s("pp-opt-ms-caption", "Performance improvements with their before and after measurements."),
        &columns,
        &[false; 4],
        milestones,
    );
    let measures = [
        t.s("pp-opt-measure-vitals", "Real-user Core Web Vitals (LCP, CLS, INP) are collected from actual sessions, so “feels slow” becomes a number we can trend."),
        t.s("pp-opt-measure-errors", "Runtime errors and unhandled rejections are captured globally, so a regression surfaces in our logs instead of failing silently for users."),
        t.s("pp-opt-measure-profile", "Every build stage is profiled with wall-clock timing, so we spend effort on the real bottleneck rather than a guess."),
        t.s("pp-opt-measure-deadends", "When an idea doesn’t pan out, and some “obvious” wins don’t, we write down why, so we never chase the same dead end twice."),
    ];
    let measures =
        measures.into_iter().map(|text| view! { <li><div><p class="pp-opt-text">{text}</p></div></li> }).collect_view();
    view! {
        {op("opt-deploy", parts, t.s("pp-opt-note-deploy", "Getting it live"), t.s("pp-opt-sub-deploy", "Shipping a fix fast is part of performance too. The deploy is a cache-aware, mostly parallel pipeline."), numbered(deploy))}
        {op("opt-milestones", parts, t.s("pp-opt-note-milestones", "Measured over time"), t.s("pp-opt-sub-milestones", "We work from profiles. These are a few of the wins we’ve booked, with the before and after."), table)}
        {op("opt-measure", parts, t.s("pp-opt-note-measure", "How we know"), t.s("pp-opt-sub-measure", "You can’t improve what you don’t watch, so we watch, in production and in the pipeline."), view! { <ul class="pp-rows">{measures}</ul> })}
    }
    .into_any()
}

fn closing(t: T, parts: &[(&'static str, &'static str)]) -> AnyView {
    let advanced = [
        (t.s("pp-opt-adv-boundary-title", "A server/client compiler boundary"), t.s("pp-opt-adv-boundary-body", "The stub-server-files plugin rewrites every `*.server` import to a matching stub in the browser build, so heavy Node-only trees (Postgres, image codecs, auth) are physically absent from the client. The compiler enforces it, not convention.")),
        (t.s("pp-opt-adv-hydration-title", "SSR-exact language hydration"), t.s("pp-opt-adv-hydration-body", "Only your active non-English language is serialized into the server render payload, so the client hydrates synchronously in the right language with no flash and no mismatch. English needs nothing shipped at all.")),
        (t.s("pp-opt-adv-optimistic-title", "An optimistic-action primitive"), t.s("pp-opt-adv-optimistic-body", "A single apply / commit / rollback / reconcile hook drives every instant interaction, and de-duplicates its own optimistic item against the real-time event that later confirms it, so nothing ever double-renders.")),
        (t.s("pp-opt-adv-cache-title", "Disk-aware build caching"), t.s("pp-opt-adv-cache-body", "When disk gets tight, the deploy trims stale cache mounts surgically and keeps the expensive layers (three.js, native modules) warm, instead of wiping the cache and paying for a minutes-long cold build.")),
    ];
    let faq = [
        (t.s("pp-opt-faq-instant-q", "Why does the app feel instant even on a slow connection?"), t.s("pp-opt-faq-instant-a", "Because most of the work already happened before you asked. The page is rendered on the server, its data is prefetched the moment you show intent to click, your actions apply optimistically, and a service worker serves cached assets instantly. The network is rarely on your critical path.")),
        (t.s("pp-opt-faq-motion-q", "Do all the animations slow things down?"), t.s("pp-opt-faq-motion-a", "No. Motion is CSS-driven, runs on the compositor, and never blocks interaction. It is switched off entirely for anyone who prefers reduced motion, and the content is fully there without it.")),
        (t.s("pp-opt-faq-download-q", "How big is the initial download?"), t.s("pp-opt-faq-download-a", "The first screen needs only your language and the current route. Heavy libraries (3D engines, the editor, audio) are code-split and arrive lazily when you reach a screen that uses them, not up front.")),
        (t.s("pp-opt-faq-done-q", "Is “optimization” ever done?"), t.s("pp-opt-faq-done-a", "No. We keep the numbers honest, keep profiling, and keep trimming. The fastest version of RMH Studios is always the next one.")),
    ];
    let secure = view! {
        <div class="pp-opt-after">
            <div class="pp-actline">{kit::act("/security".to_owned(), t.s("pp-opt-close-act", "How we keep you secure"), false)}</div>
        </div>
    };
    view! {
        {op("opt-advanced", parts, t.s("pp-opt-note-advanced", "Under the hood"), t.s("pp-opt-sub-advanced", "A few techniques we built ourselves because nothing off the shelf did quite what we needed."), titled(advanced))}
        {op("opt-faq", parts, t.s("pp-opt-note-faq", "Questions, answered"), "", titled(faq))}
        {op("opt-close", parts, t.s("pp-opt-note-close", "Never finished"), t.s("pp-opt-sub-close", "Performance is a habit, not a milestone we passed. We keep profiling, keep trimming, and keep the numbers honest. The bar only moves one way."), secure)}
    }
    .into_any()
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = words();
    let parts = [
        ("opt-glance", t.s("pp-opt-part-glance", "Performance at a glance")),
        ("opt-philosophy", t.s("pp-opt-part-philosophy", "The philosophy")),
        ("opt-runtime", t.s("pp-opt-part-runtime", "Instant, on purpose.")),
        ("opt-render", t.s("pp-opt-part-render", "Painted before you blink.")),
        ("opt-bundle", t.s("pp-opt-part-bundle", "Download only what this screen needs.")),
        ("opt-build", t.s("pp-opt-part-build", "Fast to build. Fast to ship.")),
        ("opt-buildpipe", t.s("pp-opt-part-buildpipe", "Forty seconds, measured.")),
        ("opt-deploy", t.s("pp-opt-part-deploy", "From commit to production, quickly.")),
        ("opt-milestones", t.s("pp-opt-part-milestones", "We optimize against numbers.")),
        ("opt-measure", t.s("pp-opt-part-measure", "Measured, not guessed.")),
        ("opt-advanced", t.s("pp-opt-part-advanced", "The clever bits.")),
        ("opt-faq", t.s("pp-opt-part-faq", "The things people ask.")),
        ("opt-close", t.s("pp-opt-part-close", "The fastest version is the next one.")),
    ];
    // The title has a slanted word, which `kit::record` has no place for.
    let placard = view! {
        <header class="pp-record">
            <p class="pp-kind">{t.s("pp-report-kind", "Report")}</p>
            <h1 class="pp-title">{t.s("pp-opt-title-a", "Speed you can")}" "<em>{t.s("pp-opt-title-b", "feel.")}</em></h1>
            <p class="pp-line">{t.s("pp-opt-lede", "Speed comes from hundreds of small decisions, from the first byte the server sends to the last second of a deploy. This is how we keep RMH Studios quick.")}</p>
            <p class="pp-line pp-line--typed">{t.s("pp-opt-typed", "Speed & optimization")}</p>
            <div class="pp-actline">{contents_act()}</div>
        </header>
    };
    let statement = view! {
        <p class="pp-opt-statement">{t.s("pp-opt-statement-a", "Every millisecond")}" "<em>{t.s("pp-opt-statement-b", "is a decision.")}</em></p>
    };
    drawn(frame(
        Sheet::new("optimization"),
        kit::body((
            placard,
            contents(&parts),
            glance(t, parts[0].1),
            kit::part(parts[1].1, "opt-philosophy", false, statement),
            runtime(t, &parts),
            results(t, &parts),
            closing(t, &parts),
        )),
    ))
}
