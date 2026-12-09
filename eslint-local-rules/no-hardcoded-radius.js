/**
 * `local/no-hardcoded-radius` — site-tier UI takes its radii from tokens
 * (design.md §2; docs/design-language.md §13 rule 6).
 *
 * The shared radii are `--site-radius` (8px: controls, pictures) and `--site-radius-sm` (4px: tags, small chips), as
 * `rounded-site` / `rounded-site-sm`; Meniscus adds `--site-radius-pool` (28px: pools, sheets) and `--site-radius-pill`
 * (999px: pills, capsules), read as `rounded-[var(--site-radius-pool)]` (no Tailwind name, so the site sheet does not
 * grow by two utilities nobody writes yet; `rounded-full` is the pill in markup). `rounded-lg` and friends are fixed sizes that ignore them, and an arbitrary value
 * with a literal length (`rounded-[3px]`, `rounded-[44%_56%…]`) is a radius no token names. A design that needs another
 * radius adds a token and reads it (`rounded-[var(--token)]`). Flagged: `rounded-sm|md|lg|xl|2xl|3xl`
 * (and the side variants) and any arbitrary `rounded-[…]` that does not read a token (`var(--…)`) or `inherit`.
 * `rounded-full` and `rounded-none` are shapes, not radii, and stay fine.
 *
 * Scope: same site tier as `no-raw-palette-color` (login.tsx is NOT exempt here), minus the named, shrinking
 * `PALETTE_BASELINE`.
 */
import { createPatternRule } from './class-strings.js';

export const PATTERN =
  /(?<![\w:-])rounded(?:-(?:[tblrse]|tl|tr|bl|br|ss|se|es|ee))?-(?:(?:sm|md|lg|xl|2xl|3xl)(?![\w-])|\[(?![^\]]*(?:var\(|inherit))[^\]]*\])/g;

export default createPatternRule({
  description:
    'Use rounded-site / rounded-site-sm or a radius token, not a fixed Tailwind radius or a literal arbitrary radius (design.md §2)',
  message:
    'Hardcoded radius `{{match}}`: radii come from tokens. Use rounded-site (8px) / rounded-site-sm (4px), or add a token and read it with `rounded-[var(--token)]`. rounded-full and rounded-none are fine.',
  pattern: PATTERN,
});
