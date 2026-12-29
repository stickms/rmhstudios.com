/**
 * Every `@keyframes` in the site and app tier is on a named list (redesign E4).
 *
 * Every animation here has an owner (a spinner, a skeleton, a live dot, a one-shot route or enter effect, a
 * designed motion) and is listed with the reason it exists. A new `@keyframes` is added to {@link SANCTIONED} on
 * purpose, in the diff, with a reason. This is a register, not a ban: Steel R5 and M6 ("nothing moves at rest",
 * "nothing else animates"), which this list once served, were retired by the owner on 2026-12-06. What an animation
 * still owes is a still path under the Globe motion setting Still, and no loop left running when nothing
 * can see it (docs/design-sources.md SR3).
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
  'door-open':
    '/follows (web-rs/crates/ui/sheets/follows.css): the two counts, the sides of the door, grow once on arrival; off under Still',
  'pass-hang':
    'Profile (web-rs/crates/ui/sheets/profile.css): the pass swings once on its strap as the page arrives. Off under Still',
  'pass-spin': "Profile: the picture of the person's song turns while it plays, and only then. Off under Still",
  'pass-turn': 'Profile: the pass turns to its back when the reader asks, on a phone. Off under Still',
  // --- components/hubs/ventures.css: the Ventures hub ---------------------------------------------
  'hv-stand':
    "the front folder's papers stand up out of it once on arrival, 640ms; there is no state before the page exists for a transition to start from; off under Still",
  // --- components/today/today.css: the Streaks tab of /progress ------------------------------------
  'td-stack':
    'the piles of check-in sheets build once, a sheet a step, 0.3 to 0.9s, staggered 70ms a pile; there is no state before the tab opens for a transition to start from; off under Still and reduced motion',
  // --- components/journey/journey.css: the Progress and Year tabs of /progress ----------------------
  'jy-ink':
    'the bark of the level rings is inked round to the XP earned once on arrival, 0.9s; there is no state before the tab opens for a transition to start from; off under Still',
  'jy-punch':
    'the hole in a ticket opens once as its reward is claimed, 220ms, on an element that is new; off under Still',
  'jy-chad':
    'the piece punched out of a ticket falls once, 620ms, on an element that is new and leaves nothing behind; off under Still',
  'jy-stand':
    "the year's twelve sheets stand up once on arrival, 760ms, staggered 42ms; there is no state before the tab opens for a transition to start from; off under Still",
  // --- app/globals.css: site-wide ---------------------------------------------------------------
  arrive: 'content that arrives after the view has painted fades in, 160 ms opacity (components/ui/arrive.tsx)',
  'route-arrive':
    'a page arriving takes one fade, 160 ms opacity from 40% so the swap frame is never blank (components/ui/arrive.tsx, markRouteArrival)',
  'lq-arrive':
    'Meniscus feed arrivals: a row landing after paint rises 10px and fades in once, 340ms on the spring, staggered 24ms (components/feed/feed.css, spec decision 14)',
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
  'home-ink':
    "Home's title card: the line is written once in ink on arrival, a mask sliding over one line of text for 1.4s; a transition cannot start a server-rendered element from a hidden state on first paint. Off under Still (components/home/home-orbit.css)",
  'home-ink-rtl': 'home-ink from the right, for a right-to-left page (components/home/home-orbit.css)',
  'home-glint':
    "Home's title card: a light runs once along the line after it is written. Off under Still (components/home/home-orbit.css)",
  'home-rod':
    "Home's arrival: the rod the page unrolls from draws itself under the title and runs down the page once, 1.5s, transform and opacity. Off under Still (components/home/home-orbit.css)",
  'home-unroll':
    "Home's arrival: the updates and the first posts swing down from their top edges one after another as the rod passes, 720ms each, once, transform and opacity. Off under Still (components/home/home-orbit.css)",
  'home-wait':
    "Home's loading rows stay unseen for 260ms, so a page that has its posts at once never shows them (components/home/home-orbit.css)",
  'xn-shove':
    "Explore's nebula, the supernova's blast reaching the page's head and controls: a shove away from the core that rings back and forth as it dies (8px, 0.8s, once per opening, translate only); a transition cannot overshoot and return. The opening never plays under Still, reduced motion or a low-end device (components/explore/nebula/nebula.css)",
  'orbit-away':
    "Orbit transition, the column a reader leaves: it swings away round the planet's axis (rotateY, opacity) in a typed view transition between two places; view-transition pseudo-elements are animated only by keyframes. Never under Still or reduced motion, where no transition starts (components/shell/orbit-signature.css, lib/orbit-transition.ts)",
  'orbit-toward':
    'Orbit transition, the column a reader arrives at: it swings in from the other side, for the same view-transition reason and on the same conditions (components/shell/orbit-signature.css)',
  'orbit-sink':
    'Orbit transition within a place: the page left for a deeper (or shallower) one scales a little and fades, a view-transition pseudo-element, same conditions (components/shell/orbit-signature.css)',
  'orbit-hold':
    "Orbit transition, the wait: the new page's live snapshot is held hidden while the router commits under the turn (lib/orbit-turn.ts), and its never-ending animation keeps the view transition open until it can swing in (in Firefox it is one paused frame, for a page with its own entrance); a view-transition pseudo-element, animated only by keyframes. Same conditions as the turn (components/shell/orbit-signature.css)",
  'orbit-surface':
    'Orbit transition within a place: the page arrived at rises (or settles) 20px into place, same conditions (components/shell/orbit-signature.css)',
  'lib-rise': 'library card rise',
  'lib-spin': 'library spinner',
  'lib-details-in': 'library details enter',
  'sec-fade-down': 'security page banner enter',
  'kd-aura-spin': 'kaikai-debt aura',
  'kd-aura-spin-reverse': 'kaikai-debt aura (counter-rotating)',
  'kd-globe-turn': 'kaikai-debt globe',
  'kd-sweep-1': 'kaikai-debt sweep',
  'kd-sweep-2': 'kaikai-debt sweep',
  'kd-flash-in': 'kaikai-debt flash',
  // RMH Calculator, the plotting bench (docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 6.2). All
  // eight are in components/rmhcalculator/styles/base.css; every use is gated off under Still and reduce-motion.
  'rmhcalc-land':
    'RMHCalculator: a new answer line, ledger row, tab panel or (transform only) keypad row lands; one-shot; off under Still',
  'rmhcalc-leave': 'RMHCalculator: the old answer leaves before the new one lands; one-shot; off under Still',
  'rmhcalc-draw':
    'RMHCalculator: the plotter pen draws a returned curve, an axis, a registration mark; one-shot; drawn at once under Still',
  'rmhcalc-wipe': "RMHCalculator: the answer's value is revealed left to right; one-shot; off under Still",
  'rmhcalc-wash':
    'RMHCalculator: the newest tape row and a changed notebook result light, then cool; one-shot; off under Still',
  'rmhcalc-blink':
    'RMHCalculator: the live dot (floor 0, 1.6s) and the caret (floor 0.15, 1.1s) while a run streams; stops with the run, offscreen and under Still',
  'rmhcalc-travel':
    "RMHCalculator: a pulse travels along the plot's guides or previous curves while a graph is computed; stops with the run, offscreen and under Still",
  'rmhcalc-dots':
    'RMHCalculator: the three-dot working mark before the first token and for Chat; stops with the run, offscreen and under Still',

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
