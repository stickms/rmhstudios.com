/**
 * Every `@keyframes` in the site and app tier is on a named list (redesign E4).
 *
 * Steel R5 and M6: nothing moves at rest and nothing else animates. The Plasmatic Jelly material's one keyframe
 * (`jelly-drift`) went with the material. Everything here is a pre-existing animation that has an owner — a spinner, a
 * skeleton, a live dot, a one-shot route/enter effect — and is listed with the reason it exists. A new
 * `@keyframes` therefore has to be added to {@link SANCTIONED} on purpose, in the diff, with a reason.
 *
 * One-directional like the other ratchets: an entry whose `@keyframes` is gone fails
 * ("the list stays honest"), so the list can only shrink or be added to deliberately. Many of these are
 * candidates for conversion to a CSS transition with `@starting-style` (enters/exits) — see
 * docs/plans/2026-11-09-ground-up-redesign-audit.md E4 ledger.
 *
 * Scope: `siteAppCssFiles()` (lib/__tests__/css-tiers.ts) — site-tier and app-tier stylesheets; the games and
 * standalone arms that keep their own scheme (and their own keyframes) are skipped.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { siteAppCssFiles } from './css-tiers';

const ROOT = process.cwd();

/** keyframe name -> why it exists (owner). */
export const SANCTIONED: Record<string, string> = {
  // --- app/globals.css: site-wide ---------------------------------------------------------------
  arrive:
    'Steel M9: content that arrives after the view has painted fades in, 160 ms opacity (components/ui/arrive.tsx)',
  'motion-presence': 'no-op presence animation so Radix keeps a [data-motion] node until its exit transition ends',
  'vinyl-spin': 'feed VinylRecord while playing (components/feed/VinylRecord.tsx)',
  // Game / arm effects whose classes live in the global sheet (owner is the game, not the site):
  'rainbow-shift': 'signal-forge title (.rainbow-text)',
  glitch: 'signal-forge title (.glitch-text)',
  'dr-title-glow': 'dream-rift title glow (game)',

  // --- components/ui ----------------------------------------------------------------------------
  'ui-sheet-presence': 'no-op presence animation so Radix keeps a Sheet mounted through its exit transition',
  'ui-dialog-presence': 'no-op presence animation so Radix keeps a Dialog mounted through its exit transition',

  // --- feature pages (site tier) ----------------------------------------------------------------
  'lib-rise': 'library card rise',
  'lib-spin': 'library spinner',
  'lib-details-in': 'library details enter',
  'lib-riffle':
    'library book hover: a one-shot there-and-back page flick, staggered per page (a transition has no way back without a second state change); under 360 ms, fires only on hover/focus (components/library/BookLeaves.tsx)',
  'sec-fade-down': 'security page banner enter',
  'kd-aura-spin': 'kaikai-debt aura',
  'kd-aura-spin-reverse': 'kaikai-debt aura (counter-rotating)',
  'kd-globe-turn': 'kaikai-debt globe',
  'kd-sweep-1': 'kaikai-debt sweep',
  'kd-sweep-2': 'kaikai-debt sweep',
  'kd-flash-in': 'kaikai-debt flash',
  'rmhcalc-pulse': 'RMHCalculator live indicator',
  'rmht-rise': 'RMHTech rise',
  'rmht-spin': 'RMHTech spin',
  'rmht-glow': 'RMHTech glow',
  'rmht-fade': 'RMHTech fade',
  'rmht-cue': 'RMHTech scroll cue',
  'rmht-metalflow': 'RMHTech metal flow',
  'rmht-metalblob': 'RMHTech metal blob',
  'rmht-metalsheen': 'RMHTech metal sheen',

  // --- app tier ---------------------------------------------------------------------------------
  'app-toast-in': 'app tier toast enter',
  'app-toast-out': 'app tier toast exit',
  'app-fade-in': 'app tier fade-in',
  'app-slide-up': 'app tier slide-up',
  'app-sheet-up': 'app tier bottom sheet enter',
  'app-spin': 'app tier <Spinner>',
  'vibe-rise': 'RMHVibe rise',
  'vibe-rise-soft': 'RMHVibe soft rise',
  'vibe-spin': 'RMHVibe spinner',
  'vibe-pulse': 'RMHVibe pulse',
  'rmhtype-blink': 'RMHType caret blink',
  'rmhtube-reaction-float': 'RMHTube floating reaction',

  // --- the flyover (docs/flyover.md) ---
  // Scroll-driven, not timed: each runs on `animation-timeline: view()`, so its progress IS the scroll position and it
  // cannot run at rest. A transition cannot be driven by a scroll timeline, so these must be keyframes.
  'flyover-arrive': 'flyover: a row tilts up into the page as it arrives at the bottom edge (scroll timeline)',
  'flyover-leave': 'flyover: a row lies back into the page as it leaves at the top edge (scroll timeline)',
  'flyover-rise': 'flyover: a section heading rises into place as it arrives (scroll timeline)',
  'flyover-title': "flyover: a flying page's display title sinks back as it leaves the top edge (scroll timeline)",
  'xi-arrive': "flyover: Explore's map straightens out of depth as it arrives (scroll timeline)",
  'xi-dive': "flyover: Explore's map dives toward the reader as it leaves the top edge (scroll timeline)",
  'fly-gate-plane': 'flyover: a plane of the constellation rushes past the reader through a section gate (scroll timeline)',
  'fly-gate-word': "flyover: a section's name comes out of the depth through its gate (scroll timeline)",
  'fly-gate-solid': "flyover: a section's name turns from outline to solid as it lands (scroll timeline)",
  'fly-sky-far': "flyover: the sky's far constellation drifts behind the page (root scroll timeline)",
  'fly-sky-near': "flyover: the sky's near constellation drifts behind the page (root scroll timeline)",
};

const FILES = siteAppCssFiles();

const found = new Map<string, string[]>();
for (const f of FILES) {
  const css = readFileSync(join(ROOT, f), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  for (const m of css.matchAll(/@keyframes\s+([\w-]+)/g)) {
    const name = m[1] as string;
    found.set(name, [...(found.get(name) ?? []), f]);
  }
}

describe('@keyframes are sanctioned (site + app tier)', () => {
  it('scans real stylesheets', () => {
    expect(FILES).toContain('app/globals.css');
    expect(FILES).toContain('components/shared/app-theme.css');
    expect(FILES).not.toContain('components/temple-of-joy/temple-of-joy.css');
  });

  it('every @keyframes name is on the SANCTIONED list', () => {
    const unknown = [...found].filter(([n]) => !(n in SANCTIONED)).map(([n, f]) => `${n} (${f.join(', ')})`);
    expect(
      unknown,
      'New @keyframes: prefer a CSS transition with @starting-style (CLAUDE.md "Never fake a law"). If a keyframe is truly needed, add it to SANCTIONED in lib/__tests__/keyframes-sanctioned.test.ts with a reason.',
    ).toEqual([]);
  });

  it('the list stays honest: every entry still has a @keyframes', () => {
    const stale = Object.keys(SANCTIONED).filter((n) => !found.has(n));
    expect(stale, 'Delete these entries; their @keyframes are gone.').toEqual([]);
  });

  it('each entry states a reason', () => {
    for (const [n, why] of Object.entries(SANCTIONED)) expect(why.length, n).toBeGreaterThan(8);
  });
});
