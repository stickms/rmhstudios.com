import { describe, expect, it } from 'vitest';
import { runPrepaint } from '@/lib/__tests__/prepaint-harness';
import { buildPrepaintConfig } from '../config';
import { PREPAINT_CODE } from '../generated';
import { PREPAINT_STEPS } from '../index';

/** The generated script's steps, run end to end in a fake DOM (see prepaint-harness). */
describe('pre-paint steps', () => {
  it('locale: cookie → lang/dir, unknown falls back to en, RTL for ar', () => {
    expect(runPrepaint({ cookie: 'a=b; rmh-lang=ar' }).attrs.get('dir')).toBe('rtl');
    const ja = runPrepaint({ cookie: 'rmh-lang=ja' });
    expect(ja.html.lang).toBe('ja');
    expect(ja.attrs.get('dir')).toBe('ltr');
    // A parked locale (no longer in LOCALES) falls back like any unknown one.
    expect(runPrepaint({ cookie: 'rmh-lang=de' }).html.lang).toBe('en');
    expect(runPrepaint({ cookie: 'rmh-lang=xx' }).html.lang).toBe('en');
    expect(runPrepaint().html.lang).toBe('en');
  });

  it('platform: marks iOS WebKit, not iOS Chrome or desktop', () => {
    const safari =
      'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1';
    expect(runPrepaint({ userAgent: safari }).classes.has('ios-webkit')).toBe(true);
    expect(
      runPrepaint({ userAgent: safari + ' CriOS/120 Chrome/120' }).classes.has('ios-webkit'),
    ).toBe(false);
    expect(
      runPrepaint({
        userAgent: 'Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 Version/17 Safari/605.1.15',
        platform: 'MacIntel',
        maxTouchPoints: 5,
      }).classes.has('ios-webkit'),
    ).toBe(true);
  });

  it('access: text spacing, caption style and bedtime from rmh-access', () => {
    const run = runPrepaint({
      storage: {
        'rmh-access': JSON.stringify({
          spacing: 'wide',
          captionSize: 'xl',
          captionBg: 'solid',
          bedtime: true,
        }),
        'rmh-quiet-hours': '0,1440',
      },
      now: new Date(2026, 5, 15, 12, 0),
    });
    expect(run.attrs.get('data-text-spacing')).toBe('wide');
    expect(run.props.get('--rmh-ts-lh')).toBe('1.8');
    expect(run.props.get('--rmh-cue-scale')).toBe('1.7');
    expect(run.props.get('--rmh-cue-bg')).toBe('rgb(0 0 0 / 0.95)');
    expect(run.attrs.get('data-bedtime')).toBe('1');
  });

  it('account seed: writes land before the theme step reads them; null removes', () => {
    const run = runPrepaint({
      storage: { 'rmh-style': 'default', 'rmh-density': 'compact' },
      config: buildPrepaintConfig({ seed: { 'rmh-style': 'graphite', 'rmh-density': null } }),
    });
    expect(run.classes.has('style-graphite')).toBe(true);
    expect(run.html.style.backgroundColor).toBe('#0b0d10');
    expect(run.attrs.has('data-density')).toBe(false);
  });

  it('cookie consent: stamps the class for an answered notice; media-reveal is installed', () => {
    expect(
      runPrepaint({ storage: { 'rmh-cookie-consent': 'all' } }).classes.has('cookie-consented'),
    ).toBe(true);
    expect(runPrepaint().classes.has('cookie-consented')).toBe(false);
    const run = runPrepaint();
    expect(run.classes.has('media-reveal')).toBe(true);
    expect(run.listeners).toEqual(['load', 'error']);
  });

  it('the Discord head never ran media-reveal or cookie-consent, and still does not', () => {
    const run = runPrepaint({
      storage: { 'rmh-cookie-consent': 'all' },
      config: buildPrepaintConfig({ discord: true }),
      // The theme step still runs there: a dark device gets Night.
      prefersDark: true,
    });
    expect(run.classes.has('media-reveal')).toBe(false);
    expect(run.classes.has('cookie-consented')).toBe(false);
    expect(run.classes.has('style-graphite')).toBe(true);
  });

  it('app route: grounds from the per-page table and the body script paints the body', () => {
    const run = runPrepaint({ path: '/slice-it', storage: {} });
    expect(run.classes.has('app-route')).toBe(true);
    expect(run.attrs.get('data-app-dark')).toBe('1');
    expect(run.html.style.backgroundColor).toBe('#0b1241');
    expect(run.runBody().style.backgroundColor).toBe('#0b1241');
    // A site page leaves the body transparent.
    expect(runPrepaint({ path: '/' }).runBody().style.backgroundColor).toBe('');
  });

  it('flyover: off before paint for the setting, reduced motion or Globe motion Still; never for On', () => {
    expect(runPrepaint().attrs.has('data-flyover')).toBe(false);
    expect(runPrepaint({ storage: { 'rmh-flyover': 'off' } }).attrs.get('data-flyover')).toBe('off');
    expect(runPrepaint({ reducedMotion: true }).attrs.get('data-flyover')).toBe('off');
    expect(runPrepaint({ storage: { 'rmh-jelly-motion': 'still' } }).attrs.get('data-flyover')).toBe('off');
    // The Discord head ran the theme step and runs this one: the page there is just as flat for reduced motion.
    const discord = runPrepaint({ config: buildPrepaintConfig({ discord: true }), reducedMotion: true });
    expect(discord.attrs.get('data-flyover')).toBe('off');
  });

  it('flyover: runs after the theme step (which stamps Globe motion) and after the account seed', () => {
    // The account seed writes the member's Off into storage first, and the step then stamps it on the same load.
    const seeded = runPrepaint({ config: buildPrepaintConfig({ seed: { 'rmh-flyover': 'off' } }) });
    expect(seeded.attrs.get('data-flyover')).toBe('off');
    // A seeded On (null removes the key) clears a stale device value.
    const cleared = runPrepaint({
      storage: { 'rmh-flyover': 'off' },
      config: buildPrepaintConfig({ seed: { 'rmh-flyover': null } }),
    });
    expect(cleared.attrs.has('data-flyover')).toBe(false);
    const order = PREPAINT_STEPS.map((s) => s.name);
    expect(order.indexOf('flyover')).toBeGreaterThan(order.indexOf('theme'));
    expect(order.indexOf('flyover')).toBeGreaterThan(order.indexOf('account-seed'));
    expect(PREPAINT_STEPS.find((s) => s.name === 'flyover')?.discord).toBe(true);
  });

  it('flyover: never throws with storage blocked, and still honours the signals that need none', () => {
    expect(() => runPrepaint({ brokenStorage: true })).not.toThrow();
    expect(runPrepaint({ brokenStorage: true }).attrs.has('data-flyover')).toBe(false);
    // The step catches its own storage error, so a device asking for reduced motion is still flat.
    expect(runPrepaint({ brokenStorage: true, reducedMotion: true }).attrs.get('data-flyover')).toBe('off');
  });

  it('the flyover step stays under 300 B minified', () => {
    const code = PREPAINT_CODE;
    const at = code.indexOf('data-flyover');
    const start = code.lastIndexOf('function', at);
    const end = code.indexOf('}function', at) + 1;
    // The generated file stores the code as an escaped string literal: unescape the quotes before counting.
    expect(code.slice(start, end).replace(/\\"/g, '"').length).toBeLessThanOrEqual(300);
  });

  it('one failing step never blocks the others', () => {
    // No config block: theme/seed skip themselves, the rest still run.
    const noCfg = runPrepaint({ noConfigBlock: true, cookie: 'rmh-lang=ja' });
    expect(noCfg.html.lang).toBe('ja');
    expect(noCfg.classes.has('media-reveal')).toBe(true);
    // Blocked storage: everything that needs it skips; platform/locale/media-reveal run.
    const broken = runPrepaint({ brokenStorage: true, cookie: 'rmh-lang=ar' });
    expect(broken.attrs.get('dir')).toBe('rtl');
    expect(broken.classes.has('media-reveal')).toBe(true);
  });
});
