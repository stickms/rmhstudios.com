# First-visit critical CSS

A visit that has nothing cached waits for the HTML, then for the render-blocking stylesheets, before anything is
painted. The server sends those stylesheets **inside** the HTML for that first visit, so the page paints from the bytes
it already has. Returning visitors, who have the sheets cached, get the normal page.

It is **on by default**; `INLINE_CRITICAL_CSS=0` turns it off. It needs [the cache rule](#the-cache-rule) below.

## What it measured

Cold phone (390px, 3x, slow 4G, 4x CPU), same server, cookie-less (inline) against cookie-holder (plain links), seven
interleaved runs per page, median first paint (= largest paint on these pages):

| Page           | Links | Inline | Gain   |
| -------------- | ----: | -----: | ------ |
| `/`            |  1120 |    764 | 356 ms |
| `/blog/<slug>` |  1136 |    796 | 340 ms |

Read these as an **upper bound**. The local HTTP/2 proxy ignores stream priorities, so the stylesheet and the preloaded
font split the link evenly; behind Cloudflare the stylesheet is scheduled first. The real gain is what `--by-css`
(below) reports from real visitors. A page rendered from the inline copy is pixel-identical to the normal one
(whole-page screenshots, phone and desktop, six routes: at most 0.11% of pixels differ, the noise between two loads of
the same page), and the repo's FOUC audit (`docs/fouc.md`) finds no late stylesheet, root restyle or ground flash on it.

## How it works

Pages drawn by React and pages drawn by Rust do the same thing. This section is the React side; `rmh-web` follows
[below](#on-pages-drawn-by-rust).

`app/server.ts` is the server entry (Start's default with one wrapper). `lib/critical-css/stream.server.ts` rewrites the
document's `<head>` as it streams, only when all of these hold:

- the flag is on, the request is a `GET`, the response is a 200 `text/html`;
- the page has the shared `site-tier-<hash>.css` sheet (the version), and the request has no `rmh-css=<hash>` cookie for
  it;
- the page boots the app (it has module preloads). A static document (`lib/static-document.ts`) has no script that could
  set the cookie, so it keeps its links.

For each `<link rel="stylesheet" href="/assets/x.css">` in the head it puts an inline
`<style data-rmh-css="/assets/x.css">` exactly where the link was (the cascade order is unchanged) and keeps the link as
`media="print" data-rmh-defer`: it no longer blocks first paint, it still downloads and fills the HTTP cache, and React
still finds the element it expects for a precedence stylesheet when it hydrates. One small nonce'd script then sets
`rmh-css=<hash>` (a year, `SameSite=Lax`) once every deferred sheet has loaded, so the cookie means "this browser has
the current CSS".

Safety, by construction:

- A stylesheet that cannot be read from the build output keeps its original link. A head with nothing to inline is
  returned unchanged. A failure inside the rewrite, a marker that does not appear within 256 KB, or any exception passes
  the original bytes through: it can lose the optimisation, never the page.
- The transform works on bytes up to an ASCII marker, so a multi-byte character split across chunks is never decoded in
  the middle (`lib/critical-css/__tests__/stream.test.ts` cuts the stream at every byte).
- Streaming is not delayed: the head is held until `</head>` and every later chunk passes straight through.
- Hydration does not wait on the deferred sheets (checked with the sheets held back four seconds past hydration).
- Nothing is inlined for the app-tier stylesheet (`app-tier-*.css`, about 370 KB): games and apps keep their links.

### On pages drawn by Rust

`web-rs/crates/server/src/document.rs` writes the same head, with the same cookie, script and flag: a page that loads
the script, asked for without the current `rmh-css` cookie, gets each sheet inline and its deferred link. The sheets are
read from the build once, when `rmh-web` starts, and one that is missing stops the start. A page's own sheet
(`crates/pages/sheets/`) is always in the document and has no part in this.

Where the whole page is drawn before its head is sent, the inline copy is cut to that page (`critical.rs`): a rule goes
when every one of its selectors names a class that the markup lacks. Classes that the prepaint and globe scripts add are
kept, and a selector that the reader does not understand is kept too. Such a sheet's deferred link carries
`data-rmh-part`, because a class that arrives later needs the rule that was cut. So once every deferred sheet is in, the
cookie script applies the whole ones and removes the parts in one step. If a sheet was lost, the parts stay and no
cookie is set. A move to another page waits for that step (`partsGone` in `crates/client/pages.js`).
A page whose head is sent before its body is drawn gets whole sheets.

`testing/e2e/first-visit-css.mjs` opens each page with only its parts and again with the whole sheets, and compares the
computed style of every element. Run it after a change to `critical.rs` or to how a script adds classes.

The first `<img fetchpriority="high">` in the markup gets a preload link ahead of the styles, made from that picture's
own `srcset` and `sizes`, so the two can't ask for different files.

## The cache rule

The two variants of an anonymous page are two renders of one URL and must not share a cached copy.
`deploy/apply-cloudflare-cache-rules.sh` bypasses the edge cache when the `rmh-css=` cookie is present (like `rmh-lang=`
and `rmh-fonts=`), because a cache key on a cookie is Enterprise-only. A first-time visitor (no cookie) is served the
inline page from the edge; a returning visitor goes to the origin and gets the plain-link page. The origin independently
refuses to mark such a response shareable (`server/nitro/anon-html-cache.ts`), so a stale edge rule cannot leak a
variant: at worst a returning visitor is handed the edge's inline copy, heavier and never wrong.

Read the result from real visitors:

```bash
node scripts/ci/rum-slo-report.mjs --by-css --min-samples=100 web.log
```

Every RUM sample carries `css: inline | link`. Compare FCP and LCP p75 by form factor; a returning visitor (`link`) must
not have got slower. Their HTML comes from the origin: if TTFB for `link` samples rises more than the first-visit gain,
the trade is not worth it for your traffic, so set `INLINE_CRITICAL_CSS=0`.

### By hand in the dashboard

The rules are managed by hand (the script is the written reference). Open **Caching > Cache Rules**, edit the rule named
**Cache anonymous default-locale public HTML**, and replace its expression with this one, as the script writes it:

```
(http.request.method eq "GET" and (http.request.uri.path in {"/" "/games" "/apps" "/news" "/library" "/rmh-research/reports/optimization" "/security" "/privacy" "/terms" "/cookies" "/copyright" "/zh" "/zh/games" "/zh/library" "/zh/privacy" "/zh/terms" "/zh/cookies" "/zh/copyright" "/ar" "/ar/games" "/ar/library" "/ar/privacy" "/ar/terms" "/ar/cookies" "/ar/copyright" "/hi" "/hi/games" "/hi/library" "/hi/privacy" "/hi/terms" "/hi/cookies" "/hi/copyright" "/es" "/es/games" "/es/library" "/es/privacy" "/es/terms" "/es/cookies" "/es/copyright" "/fr" "/fr/games" "/fr/library" "/fr/privacy" "/fr/terms" "/fr/cookies" "/fr/copyright" "/pt" "/pt/games" "/pt/library" "/pt/privacy" "/pt/terms" "/pt/cookies" "/pt/copyright" "/ru" "/ru/games" "/ru/library" "/ru/privacy" "/ru/terms" "/ru/cookies" "/ru/copyright" "/ja" "/ja/games" "/ja/library" "/ja/privacy" "/ja/terms" "/ja/cookies" "/ja/copyright"} or starts_with(http.request.uri.path, "/blog/") or starts_with(http.request.uri.path, "/news/")) and not (http.cookie contains "session_token") and not (http.cookie contains "rmh-lang=") and not (http.cookie contains "rmh-data-saver=on") and not any(http.request.headers["save-data"][*] eq "on")) and not (http.cookie contains "rmh-fonts=") and not (http.cookie contains "rmh-css=")
```

The addresses with a language (`/zh` to `/ja/copyright`) are `CACHEABLE_LOCALIZED_PATHS`
([translations.md](translations.md#a-url-for-each-language)). Until they are in the rule those pages come from the
origin, which is slower and never wrong. Everything else in the rule is unchanged: Cache eligibility **Eligible for
cache**, Edge TTL **Use cache-control header if present, bypass cache if not**, Browser TTL **Respect origin**.

Check it from outside after the deploy (a plain `curl` has no cookies, so it is a first visit):

```bash
# 1. A first visit, from the edge. The stylesheet is inside the page (a <style data-rmh-css=...> block).
curl -s https://rmhstudios.com/ | grep -c 'data-rmh-css='
# 2. A returning visitor must bypass the edge: expect cf-cache-status: BYPASS (or DYNAMIC), never HIT.
curl -sI -H 'Cookie: rmh-css=anything' https://rmhstudios.com/ | grep -i 'cf-cache-status'
# 3. The first-visit copy is the one the edge may store: a second plain request should report HIT.
curl -sI https://rmhstudios.com/ | grep -i 'cf-cache-status'
```

The same rule serves `STATIC_ARTICLES` ([static-articles.md](static-articles.md)): every condition that turns that
variant off is a cookie, a header or a language this rule already bypasses, so the edge only ever holds the anonymous
copy.

## Turning it off

Set `INLINE_CRITICAL_CSS=0`. A browser that still holds the cookie would keep bypassing the edge cache for a year, so
while the flag is off the Node server answers each such request's HTML with `Set-Cookie: rmh-css=; Max-Age=0`, retiring
it on the next page. The cache rule can stay.

## Limits

- Site tier only (`site-tier-*.css`). The app tier is larger and its pages load heavier assets anyway.
- First visits only, and only visits that can run the script. A browser with scripting off never gets the cookie and so
  always gets the inline page.
- Every deploy that changes the shared stylesheet changes its hash, so every cookie goes stale and the next visit gets
  the inline page again, which is correct: the new sheet is not cached.
- A deferred `media="print"` link is fetched at low priority. Chrome does not apply it to the screen, so it cannot
  restyle anything; the FOUC audit's `late-css` detector ignores sheets whose media does not match the screen for that
  reason (`testing/e2e/fouc-instrument.mjs`, `appliesToScreen`), and its `--self-test` still proves a real late
  stylesheet is caught.

## Tests

`lib/critical-css/__tests__/` (the transform and the byte-level stream), `lib/__tests__/anon-html-cache.test.ts` (the
cookie bypass at origin and in the Cloudflare rule), `lib/__tests__/rum-schema.test.ts` (the `css` field). For the Rust
pages, the tests in `web-rs/crates/server/src/document.rs` and `critical.rs`, and by hand
`testing/e2e/first-visit-css.mjs` against a built server.
