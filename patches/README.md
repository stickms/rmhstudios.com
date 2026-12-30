# Discord SDK validator backport

`@discord/embedded-app-sdk@2.5.0` ships its own Zod 3 runtime in both `output/lib/zod/lib/index.mjs` and `index.cjs`.
Changing a dependency resolution does not replace that embedded code.

The patch rejects oversized `.max()` / `.length()` arrays and `.max()` / `.size()` sets before iterating their elements.
This backports the upper-size rejection behavior of
[Zod's security fix](https://github.com/colinhacks/zod/commit/a0ebf970f2d752e5f58527cd2942ff48be4f46bd) for
[GHSA-mrhx-c7xc-m3w5](https://github.com/advisories/GHSA-mrhx-c7xc-m3w5). Zod 3 maps do not have size bounds. Valid
inputs, lower bounds, custom messages, paths, synchronous parsing and asynchronous parsing retain their existing APIs.

The SDK's external `zod` dependency is used by its declarations; its published JavaScript imports the embedded runtime.
The scoped override resolves that declaration dependency to Zod 4.6.7, and the patch explicitly imports `zod/v3` in
declarations to preserve the original type contract. The SDK's JavaScript continues to use its patched embedded
validator. The override alone would not fix the runtime vulnerability. No advisory is ignored and the production audit
threshold is unchanged.

`lib/__tests__/discord-sdk-security.test.ts` exercises the installed ESM and CommonJS runtimes, early rejection without
element visits, valid payloads and the SDK's response parser. Docker copies the patches before dependency installation,
and the node_modules cache key includes patch contents. Git keeps patch files in LF form so their lockfile hashes
survive Windows checkouts.

The SDK is pinned while the patch is needed. On an upstream SDK update, inspect both runtime formats and remove this
patch and the scoped override only after the runtime regression tests and `pnpm audit --prod --audit-level=high` pass.
Regenerate changes using `pnpm patch` / `pnpm patch-commit`; do not edit installed node_modules in place or replace the
SDK's v3 runtime with the v4 API.

# drei Html: deferred root unmount

`@react-three/drei@10.7.9` `Html` mounts its DOM content in its own `ReactDOM.createRoot` and unmounted it synchronously
in a layout-effect cleanup. R3F runs that cleanup inside react-dom's commit whenever a `Canvas` (or the Html's parent)
unmounts, so React logged "Attempted to synchronously unmount a root while React was already rendering" (seen on RMH
Farming Sim and Kowloon Knockout). The patch defers the unmount to a microtask and lets a re-run of the effect
(StrictMode) adopt the pending root instead of calling `createRoot` on the same container twice. Drop the patch once
upstream does the same.

# picomatch: single-branch repeated extglob ReDoS

`picomatch@4.0.7` (reached through `@tanstack/react-start > @tanstack/router-utils > tinyglobby`) is affected by
GHSA-fc5q-39xc-vjpf, ReDoS through single-branch repeated extglobs. 4.0.7 is the latest release and no patched version
exists. `analyzeRepeatedExtglob` in `lib/parse.js` only ran its risky-pattern checks when an extglob had more than one
branch, so `+(*)`, `+(*a)` or `*(?*)` compiled to a nested unbounded quantifier. The patch also treats a repeated `+(…)`
/ `*(…)` as risky when any branch, including a single one, is empty, only `*`/`?`, contains an unescaped `*`, or
contains a nested extglob. Risky extglobs fall back to the existing escaped-literal output. The `+(*(a)|*(b))`
char-class optimisation is unchanged.

`pnpm audit` only matches version ranges, so `pnpm-workspace.yaml` lists GHSA-fc5q-39xc-vjpf under
`auditConfig.ignoreGhsas`. When picomatch publishes a fixed release, remove the audit ignore and this patch together,
and confirm with `pnpm audit --prod --audit-level=high`. `lib/__tests__/picomatch-redos.test.ts` covers the behaviour.

The ignore hides every copy of picomatch, not only the patched one, so two things keep it honest: `anymatch>picomatch`
is overridden to 4.0.7 in `pnpm-workspace.yaml` (i18next-cli's chain used to pull an unpatched picomatch 2.3.2 that the
ignore was hiding), and `lib/__tests__/audit-ignores.test.ts` fails if an ignored advisory has no patch or if any
picomatch version in the lockfile is not the patched one.

# TanStack Router `<Script>`: nonce-hidden inline scripts ran again on every navigation

`@tanstack/react-router@1.171.0` `Asset.tsx` `Script` keeps a head script from running twice by looking for an inline
script in the document with the same text, type and nonce. It read the nonce with `getAttribute('nonce')`, but browsers
blank a connected element's `nonce` content attribute (nonce hiding; the value stays on the `.nonce` property), so on a
page served with a CSP nonce no script ever matched. Root `head()` returns new `attrs` objects on each navigation, so
the effect re-ran and appended the pre-paint script (`lib/prepaint`) again: every client navigation re-ran every
pre-paint step inside the view transition's update. Its `lang` and `dir` writes restyled the whole page, and the
media-reveal step added another pair of capture listeners on `document` each time. The patch compares `el.nonce`
(falling back to the attribute). Drop it once upstream reads the property.

# TanStack router plugin: `head` split out of the entry with the component

The route tree imports every route module, so whatever a route keeps outside its component is in the entry chunk that
every page loads. `@tanstack/router-plugin@1.170.1` can split `loader` and the four components, not `head`, so ~600
pages' titles, descriptions, JSON-LD and the helpers they call were in it. The patch adds `head` to the splitter's table
(the same `lazyFn` strategy `loader` has) and puts it in the default group with `component`: one chunk, no extra
request. The entry went from 224 to 192 KB brotli, and a page's own record from a median 255 to 88 bytes.

It costs no waiting. The router calls `head` after the loader and awaits it, and by then it has asked for the
component's chunk; on hydration it loads that chunk first anyway. A `head` that is an exported binding, or a method
(`head() {}`), stays in the entry. Tests read `Route.options.head` from source, where it is still the plain function.

The plugin also re-parsed a split call as plain JavaScript, which turns `definePage<Data>({ … })` into two comparisons
and the page into a server error; the patch parses it as TypeScript, as the rest of the file is.

`lib/__tests__/route-head-split.test.ts` compiles a route through the installed plugin, and the bundle budget
(`scripts/check-bundle-budget.ts`) holds the result. Drop the patch if upstream makes `head` splittable: then set
`codeSplittingOptions.defaultBehavior` instead.
