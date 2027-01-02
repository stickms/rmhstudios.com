# Translations

The site and the docs ship in the same 9 languages: `en` plus `zh`, `ar`, `hi`, `es`, `fr`, `pt`, `ru` and `ja`. That
list mirrors `LOCALES` in `lib/i18n/config.ts`; the app and the docs deliberately support the same set, so a reader who
uses the site in Japanese isn't dropped into English documentation. `ar` is right-to-left, matching `RTL_LOCALES` in the
same module.

English is authoritative. Everything is written in English first and translated from it.

`de`, `ko`, `it`, `id`, `tr`, `ur` and `vi` shipped until 2026-11-17 and were parked to cut translation spend. They sit
in `PENDING_LOCALES` with the other unshipped catalogs: their files on the `i18n/catalogs` branch and under
`docs/locale/` are kept, nothing serves them, and nothing translates them. Promoting one again pays only for the keys
added since it was parked.

## Site strings (`locales/`)

### Where the catalogs live

`main` holds English only (`locales/en`), because English is the source and is written in the same pull request as the
code that uses it. Every other locale, shipped and parked, lives on the **`i18n/catalogs`** branch:
`locales/<lng>/<ns>.json` plus `.sources.<ns>.json`, the English each translation was made from. That branch is data,
not code. It is never merged into `main`, and nothing on it goes through a pull request.

`pnpm i18n:pull` (`scripts/i18n-pull.sh`) copies the branch's `locales/` into a checkout and records the commit in
`locales/.catalogs-commit`; the copies are gitignored. It runs:

- in `pnpm dev`, where being offline is fine: it keeps what is already on disk;
- before the image build in `deploy.yml` and `candidate-image.yml`, where it is strict: a failed pull fails the job
  rather than shipping a site that is English everywhere (the build log prints the catalogs commit);
- in the job of `ci-checks.yml` that compares the site's own i18n runtime with the real one, on every catalog;
- at the start of the translate workflow.

`lib/i18n/resources.<locale>.ts` is a static `import.meta.glob('/locales/<lng>/*.json')`, so Vite builds each locale's
namespace map from whatever catalogs are on disk. A checkout without catalogs typechecks, tests and runs; every
non-English key falls back to English.

A pull request that changes English never touches another locale. The keys it adds are translated by its own checks and
committed after its merge, and a key it removes is pruned from the catalogs then. `i18n:extract` writes `locales/en`
only, and that is what the workflow starts on and translates from: it does not extract English itself. A `t()` key that
is in no English catalog fails `lib/__tests__/i18n-default-drift.test.ts`.

### Translating

The **i18n-translate** workflow (`.github/workflows/i18n-translate.yml`) and the pull request's checks are the only
things that machine-translate.

Translating starts twice, and nobody has to start it:

1. **On the pull request.** When it changes `locales/en`, a [correction](#fixing-a-translation-by-hand), the list of
   namespaces and locales, or the rules for what is due, the `translate` job of `candidate-image.yml` translates every
   shipped locale and runs the catalog tests. It commits nothing: the result is the artifact `pr-catalogs-<number>`,
   kept 30 days. The image build of the same run waits for it, for ten minutes at most, so the images that are tested
   hold the text and the merge ships them as they are. Each push to the pull request takes what the last one paid for
   and pays for the rest. A fork's pull request and Dependabot's are not translated.
2. **After the deploy of the merge.** `i18n-translate.yml` starts when a deploy of `main` ends, and stops at once unless
   one of the same files changed since the last run that finished (the ref `refs/i18n/translated`). It takes the
   translations out of the artifacts of the last merged pull requests, pays for what is missing, commits to
   `i18n/catalogs`, and compares the catalogs with what the live image was built with (its `io.rmh.catalogs-content`
   annotation). They are usually the same and it is done. Otherwise it deploys `main` once more. It waits for the deploy
   because a commit to `i18n/catalogs` beside it would stop the pull request's images from being promoted.

So new strings are on the site in every language with the merge. They ship in English first, and in the other languages
one deploy later, when the pull request was merged before its translations were done. A string that failed is tried
again by the next run. `scripts/ci/pr-catalogs.mjs` carries the translations from one to the other.

To run it by hand, use the Actions tab (**Run workflow**) with three inputs:

- `locales`: a comma-separated subset (empty means every shipped locale);
- `dry_run`: report what would be paid for, and stop;
- `deploy` (on by default): redeploy `main` afterwards so the new strings ship.

It uses the `DEEPSEEK_API_KEY` repository secret. It pulls the catalogs, translates, runs the catalog tests
(`lib/__tests__/i18n-catalogs.test.ts`, the gate for this branch now that pull requests do not touch it), and commits
straight to `i18n/catalogs`. That commit is kept even when the check fails, because it is paid for. A failed check skips
the deploy and fails the run instead. The push is leased on the commit the run started from, so a hand fix made
meanwhile is never overwritten (the run fails, and the next one picks the fix up).

A run pays for each string at most once:

- **Already current is skipped.** A key whose recorded English matches today's English is never sent again.
- **The model's own words are no translation.** Asked for one word, it has answered with an apology or an essay, and
  that was shipped as the word. `isModelTalking` (`lib/i18n/diff.ts`) recognises such an answer: it is not saved, and
  one saved earlier is removed and sent again. English shows until it is translated.
- **Neither are another language's letters.** Chinese has come back for an Arabic or a Russian word. `hasStrayScript`,
  in the same file, treats an answer in a script that neither the language nor the English uses in the same way.
- **Neither is a copy of the English.** A value equal to its English, with no `.sources` record, is asked for like a
  missing key. An answer that reads like the English, a name for instance, is recorded and not sent again.
- **Paid work from elsewhere can be adopted.** `translate-locales.ts` takes `I18N_REUSE_DIR` (a `locales/`-shaped
  directory) and keeps each translation in it whose recorded English is still today's.
- **Identical English is translated once.** Within a locale, a string that already has a current translation under any
  key (`Cancel`, `Save`, `{{count}} players`) is copied rather than sent, and a string that appears under several
  untranslated keys is sent once.
- **Strings without words are copied.** Numbers, symbols and bare placeholders (`10`, `—`, `{{done}}/{{total}}`) read
  the same everywhere and are never sent.
- **Plural forms follow the language.** English has `_one` and `_other`; Japanese and Chinese use only `_other`, Russian
  adds `_few` and `_many`, Arabic uses all six CLDR forms. The translator asks for exactly the forms each language uses
  (`Intl.PluralRules`), never writes the others, and writes a plural group whole or not at all: a group is always sent
  in one batch, a failed batch is tried again in halves down to the one string that fails, and a group still incomplete
  after that is left out so it falls back to English whole. A new namespace file that reuse alone filled only partly is
  not written. Replies are read in JSON mode, taking the first JSON object, so trailing text from the model no longer
  costs a batch.

### Fixing a translation by hand

**A wrong word** goes in `lib/i18n/corrections/<locale>.json`, in a pull request: under the English, what the catalog
says and what it should say (`"Close": { "قريب": "إغلاق" }`), or under `namespace:key` where only that place is wrong.
The run that the merge starts puts it over every such place, and over any later answer of the model that is wrong in the
same way. A lone word is where the model goes wrong, because it has several senses. A `namespace:key` entry wins over
one under the English.

**One long sentence** can be edited on the `i18n/catalogs` branch and committed there (directly, or through a pull
request into that branch). Leave its `.sources` entry as it is: a translation whose recorded English still matches
today's English is current, so the next run keeps it. When the English later changes, the key is translated again.

`I18N_LOCALES`, `I18N_DRY_RUN` and the other knobs at the top of `scripts/translate-locales.ts` are what the workflow
sets. Nobody runs it locally: the key is a repository secret, and a local run's output would reach nothing until someone
committed it to `i18n/catalogs` by hand.

### Words on a page drawn by Rust

A Rust page writes its English in the call, as React does: `t.s("key", "English")`, `.with(…)` for a value in the
sentence, `.count(…)` for one and many (`web-rs/crates/ui/src/i18n.rs`). Keep key and text literal. Two things differ:

- `pnpm i18n:extract` does not read Rust. A key that only a Rust page uses goes into `locales/en/<ns>.json` by hand, and
  extracting again does not remove it.
- Its namespace also goes in `web-rs/crates/ui/namespaces.json`, or the page has no translations of it.

`scripts/web-rs/__tests__/web-rs.test.ts` fails on a call that says something else than the catalog, and on a missing
namespace.

### A URL for each language

One URL cannot be indexed in nine languages, so the pages whose text is the site's own also have an address per
language: `/es/games`, `/fr/terms`. English has no prefix, and its URL still follows the reader's `rmh-lang` cookie or
browser language as every other page does.

- Every shipped language but English has them (`URL_LOCALES` in `lib/i18n/url-locale.ts`). `lib/i18n/localized-paths.ts`
  holds the pages: home, `/games`, the pages of the site's own games, `/library` and the four legal pages. A page made
  of what members write keeps one URL. A prefixed address for anything else redirects (307) to the page's own URL.
- The language of a document is decided once, from the address it was loaded at, and nothing overrides it: not the
  cookie, not the browser's language. `components/i18n/document-locale.ts` gives the router its `rewrite`, so routes,
  links and `navigate()` go on naming plain paths. A plain `<a href>` is not rewritten: use `Link` on these pages.
- Opening a prefixed page does not write the cookie. Choosing a language does, and goes to that language's address when
  the page has one (`components/i18n/switch-locale.ts`). Nothing redirects by `Accept-Language`.
- The title, description, canonical, `hreflang` set, `og:locale` and JSON-LD come from
  `components/i18n/localized-head.ts` for every page at once, and `lib/sitemap.server.ts` lists the same alternates.
- The response names the language it was rendered in (`Content-Language`). `server/nitro/anon-html-cache.ts` marks a
  prefixed page shareable only when that is the language in its address, and an unprefixed page only when it is English.

To add a page: list it in `localized-paths.ts` with the namespaces its server render uses, and give it its copy in
`localized-head.ts`. A language added to `LOCALES` goes in `URL_LOCALES` and `OG_LOCALE` too.
`web-rs/crates/ui/src/i18n.rs` has the same lists for the Rust pages (`LOCALIZED`, `URL_LOCALES`, `LOCALES`), and its
test fails until they agree. Either one changes `CACHEABLE_LOCALIZED_PATHS`, so update the expression in
`deploy/apply-cloudflare-cache-rules.sh` and the one in [critical-css.md](critical-css.md#by-hand-in-the-dashboard),
then in the dashboard; a test compares the script with the list.

## Docs pages (`docs/locale/`)

### How it works

Sphinx uses gettext. Catalogs live in `docs/locale/<lang>/LC_MESSAGES/`, one `.po` file per document
(`gettext_compact = False`), and fall back **per string**: an untranslated paragraph renders in English while the rest
of the page stays translated. A partially translated page is therefore usable rather than broken, which is what makes
incremental translation viable at all.

### Coverage

Translations are maintained for the reader-facing pages:

| Page                     | Why                                                                                                  |
| ------------------------ | ---------------------------------------------------------------------------------------------------- |
| `index`                  | The docs landing page.                                                                               |
| `site-reference/index`   | What the platform is.                                                                                |
| `developer-api/*` guides | Overview, authentication, scopes, rate limits, errors, pagination, idempotency, webhooks, changelog. |

Deliberately **not** translated:

- **`developer-api/endpoints/*`** — the generated endpoint reference. It is mostly HTTP verbs, paths, JSON bodies and
  one-line summaries; the translatable fraction is small, and it regenerates whenever the registry changes, which would
  invalidate the translations on every API change.
- **`developer-api/internals.md`** and the rest of `docs/` — ~190 dated design docs, plans, audits and per-game specs.
  These are internal working documents written for contributors, they churn constantly, and machine-translating them
  would add tens of thousands of catalog entries that nobody reads.

The subset lives in `TRANSLATED` in `scripts/docs-i18n.sh`. To start translating another page, add its docname there and
run `extract` then `update`.

### Workflow

```bash
pip install -r docs/requirements.txt sphinx-intl

scripts/docs-i18n.sh extract          # English sources → .pot
scripts/docs-i18n.sh update           # merge into every locale's .po
scripts/docs-i18n.sh build ja         # build one language locally
scripts/docs-i18n.sh stats            # per-locale translated/untranslated counts
```

`update` **merges**: a string whose English text changed is marked `fuzzy` with its old translation kept, rather than
silently discarded. Fuzzy entries are ignored at build time — the page falls back to English for that string until
someone re-translates it. So editing English prose degrades a translation gracefully instead of leaving a stale claim in
place, which is the failure mode that matters.

### Rules for translators

- Never touch `msgid`. Only fill in `msgstr`.
- Leave the contents of inline code spans in English — identifiers, file paths, HTTP header names, scope ids, error
  codes and route paths are part of the API, not prose. `` `read:profile` `` is a literal value a developer types.
- Preserve Markdown and MyST syntax exactly, including directive names (```{note}), roles, and link targets. Translate
  link _text_, never the target.
- Don't translate brand names or URLs.
- For `ar` (and any RTL locale promoted later), do not insert Unicode directional control marks. Pages render with
  `dir="rtl"` and the browser's bidi algorithm handles mixed-script runs; embedded control characters corrupt output and
  are invisible in review.

### Read the Docs setup

Read the Docs models translations as **separate projects linked to a parent**, not as one multilingual build. For each
language:

1. Create a project pointing at the same repository, named e.g. `rmhstudios-ja`.
2. Set its **Language** to that locale in the project's settings.
3. On the English project, add it under **Translations**.

RTD then passes `-D language=<code>` to Sphinx and serves the result at `/<code>/`, with the language switcher in the
flyout wired up automatically. `docs/conf.py` sets `language = "en"` and is otherwise identical across every project —
nothing per-language is committed except the catalogs.

When a language is parked (taken out of `LOCALES`), remove its project from the English project's **Translations** list
so the flyout stops offering it. The project itself can be deactivated rather than deleted; its catalogs stay in the
repository.
