/**
 * Flyover telemetry (Sprint 16, 23): the exact field set of every sample, once per view, Do Not Track, no account data,
 * the p95 over the first 10 s of activity, the setting-off sample, and the console note's pieces. The engine is not
 * loaded: the telemetry is driven through its own seam, and the real beacon body is read from a stubbed `sendBeacon`.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ACTIVE_WINDOW_MS,
  bendPath,
  createTelemetry,
  histogramP95,
  noteSvg,
  printConsoleNote,
  REPORTED_OFF,
  type TelemetryDeps,
} from '../telemetry';
import type { RumFlyover, RumSample } from '@/lib/rum';
import type { FlyoverStatus } from '../engine';

interface Sent {
  sample: RumSample;
  flyover: RumFlyover;
}

function rig(over: Partial<TelemetryDeps> = {}) {
  const sent: Sent[] = [];
  const deps: TelemetryDeps = {
    send: (sample, attribution) => sent.push({ sample, flyover: attribution.flyover }),
    dnt: () => false,
    path: () => '/feed',
    driver: () => 'frame',
    ...over,
  };
  return { sent, tel: createTelemetry(deps) };
}

const status = (over: Partial<FlyoverStatus>): FlyoverStatus => ({
  state: 'active',
  reason: null,
  cause: null,
  tier: 3,
  ...over,
});

/** The anonymous field set: nothing but these, whatever the event. */
const SAMPLE_KEYS = ['name', 'path', 'value'];
const FLYOVER_KEYS = ['driver', 'event', 'reason', 'tier'];

describe('the field set', () => {
  it('an active sample carries the event, the tier and the driver, and the p95 as its value', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'active' }));
    for (let i = 0; i < 20; i += 1) tel.frame(i < 19 ? 4 : 9, 1000 + i * 16, 3);
    tel.frame(5, 1000 + ACTIVE_WINDOW_MS, 3);
    expect(sent).toHaveLength(1);
    const [only] = sent as [Sent];
    expect(Object.keys(only.sample).sort()).toEqual(SAMPLE_KEYS);
    expect(only.sample).toMatchObject({ name: 'FLYOVER', path: '/feed', value: 5 });
    expect(only.flyover).toEqual({ event: 'active', tier: 3, driver: 'frame' });
  });

  it('every event stays inside the allowed keys and carries no identifying field', () => {
    const events: Array<(t: ReturnType<typeof rig>['tel']) => void> = [
      (t) => {
        t.state(status({ state: 'active' }));
        t.hide();
      },
      (t) => t.state(status({ state: 'off', reason: 'reduced-motion', tier: null })),
      (t) => t.state(status({ state: 'failed', reason: 'failed', cause: 'first-frame', tier: 2 })),
      (t) => {
        t.state(status({ state: 'active' }));
        t.hide();
        t.frame(3, 1, 2);
      },
      (t) => t.settingOff(),
    ];
    for (const run of events) {
      const { sent, tel } = rig();
      run(tel);
      expect(sent.length).toBeGreaterThan(0);
      for (const s of sent) {
        expect(Object.keys(s.sample).every((k) => SAMPLE_KEYS.includes(k))).toBe(true);
        expect(Object.keys(s.flyover).every((k) => FLYOVER_KEYS.includes(k))).toBe(true);
        expect(Number.isInteger(s.sample.value)).toBe(true);
        expect(s.sample.path).toMatch(/^\/[a-z0-9-]*$/);
        const json = JSON.stringify(s);
        expect(json).not.toMatch(/user|account|handle|email|session|id"/i);
      }
    }
  });

  it('a fallback names its cause and sends no frame time', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'active' }));
    tel.frame(30, 10, 3);
    tel.state(status({ state: 'failed', reason: 'failed', cause: 'budget', tier: 0 }));
    expect(sent).toHaveLength(1);
    expect(sent[0]?.flyover).toEqual({ event: 'fallback', reason: 'budget', tier: 0, driver: 'frame' });
    expect(sent[0]?.sample.value).toBe(0);
  });

  it('an off page reports its reason and a value of 0', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'off', reason: 'reduced-motion', tier: null }));
    expect(sent[0]?.flyover).toEqual({ event: 'off', reason: 'reduced-motion', driver: 'frame' });
    expect(sent[0]?.sample.value).toBe(0);
  });

  it('only a reason a reader or their device chose is reported', () => {
    expect([...REPORTED_OFF].sort()).toEqual([
      'forced-colors',
      'page-toggle',
      'reduced-motion',
      'setting',
      'still',
      'unsupported',
    ]);
    const { sent, tel } = rig();
    tel.state(status({ state: 'off', reason: 'not-a-surface', tier: null }));
    tel.state(status({ state: 'off', reason: 'app-route', tier: null }));
    tel.state(status({ state: 'off', reason: null, tier: null }));
    expect(sent).toHaveLength(0);
  });
});

describe('once per view', () => {
  it('sends each kind once however often the engine says it', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'off', reason: 'still', tier: null }));
    tel.state(status({ state: 'off', reason: 'still', tier: null }));
    tel.state(status({ state: 'active' }));
    tel.hide();
    tel.hide();
    tel.state(status({ state: 'active' }));
    tel.hide();
    expect(sent.map((s) => s.flyover.event)).toEqual(['off', 'active']);
  });

  it('the setting-off sample goes once, and is its own reason beside another off', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'off', reason: 'page-toggle', tier: null }));
    tel.settingOff();
    tel.settingOff();
    expect(sent.map((s) => s.flyover.reason)).toEqual(['page-toggle', 'setting']);
  });

  it('a page that is hidden before 10 s sends what it has, once', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'active' }));
    tel.frame(6, 100, 3);
    tel.hide();
    tel.frame(6, ACTIVE_WINDOW_MS * 2, 3);
    expect(sent).toHaveLength(1);
    expect(sent[0]?.sample.value).toBe(6);
  });

  it('nothing is sent until the flyover has been active', () => {
    const { sent, tel } = rig();
    tel.frame(6, 100, 3);
    tel.hide();
    expect(sent).toHaveLength(0);
  });

  it('a tier that moves after the active sample sends one tier sample; before it, the active one carries it', () => {
    const early = rig();
    early.tel.state(status({ state: 'active', tier: 3 }));
    early.tel.frame(5, 10, 3);
    early.tel.frame(5, 20, 2);
    early.tel.hide();
    expect(early.sent.map((s) => [s.flyover.event, s.flyover.tier])).toEqual([['active', 2]]);

    const late = rig();
    late.tel.state(status({ state: 'active', tier: 3 }));
    late.tel.frame(5, 10, 3);
    late.tel.hide();
    late.tel.frame(5, 20, 2);
    late.tel.frame(5, 30, 1);
    expect(late.sent.map((s) => [s.flyover.event, s.flyover.tier])).toEqual([
      ['active', 3],
      ['tier', 2],
    ]);
  });

  it('turning the flyover off after it ran sends the active sample first', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'active' }));
    tel.frame(7, 10, 3);
    tel.state(status({ state: 'off', reason: 'page-toggle', tier: null }));
    expect(sent.map((s) => s.flyover.event)).toEqual(['active', 'off']);
  });
});

describe('Do Not Track', () => {
  it('sends nothing for any event', () => {
    const { sent, tel } = rig({ dnt: () => true });
    tel.state(status({ state: 'active' }));
    tel.frame(5, 10, 3);
    tel.hide();
    tel.state(status({ state: 'off', reason: 'still', tier: null }));
    tel.state(status({ state: 'failed', reason: 'failed', cause: 'coverage' }));
    tel.settingOff();
    expect(sent).toHaveLength(0);
  });
});

describe('the p95', () => {
  it('is the nearest rank of whole-millisecond bins', () => {
    const bins = new Array<number>(201).fill(0);
    bins[2] = 90;
    bins[11] = 9;
    bins[40] = 1;
    expect(histogramP95(bins)).toBe(11);
    expect(histogramP95(new Array<number>(201).fill(0))).toBe(0);
  });
  it('rounds a fractional cost to a whole millisecond and caps a runaway one', () => {
    const { sent, tel } = rig();
    tel.state(status({ state: 'active' }));
    tel.frame(2.6, 1, 3);
    tel.frame(9999, 2, 3);
    tel.hide();
    expect(sent[0]?.sample.value).toBe(200);
  });
});

describe('the real beacon', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.resetModules();
  });

  async function setup(doNotTrack: string | null) {
    const beacons: Blob[] = [];
    vi.stubGlobal('window', {
      location: { pathname: '/feed/some-post-id', search: '' },
      innerWidth: 1280,
      devicePixelRatio: 2,
      matchMedia: () => ({ matches: false }),
    });
    vi.stubGlobal('navigator', {
      sendBeacon: (_url: string, blob: Blob) => {
        beacons.push(blob);
        return true;
      },
      doNotTrack,
      hardwareConcurrency: 8,
    });
    vi.resetModules();
    const mod = await import('../telemetry');
    return { beacons, mod };
  }

  it('reportSettingOff sends one FLYOVER beacon with exactly the allowed fields, and only once', async () => {
    const { beacons, mod } = await setup(null);
    mod.reportSettingOff();
    mod.reportSettingOff();
    expect(beacons).toHaveLength(1);
    const body = JSON.parse(await (beacons[0] as Blob).text()) as Record<string, unknown>;
    expect(body).toMatchObject({
      name: 'FLYOVER',
      value: 0,
      path: '/feed',
      flyover: { event: 'off', reason: 'setting' },
    });
    const allowed = new Set([
      'name',
      'value',
      'path',
      'ts',
      'traceId',
      'flyover',
      // the bucketed device context every beacon carries (lib/rum.ts): never a raw identifier
      'formFactor',
      'vw',
      'dpr',
      'mem',
      'cores',
      'net',
      'saveData',
      'css',
    ]);
    for (const key of Object.keys(body)) expect(allowed.has(key), key).toBe(true);
    expect(JSON.stringify(body)).not.toContain('some-post-id');
  });

  it('reportSettingOff sends nothing under Do Not Track', async () => {
    const { beacons, mod } = await setup('1');
    mod.reportSettingOff();
    expect(beacons).toHaveLength(0);
  });
});

describe('the console note', () => {
  const ink = { text: 'rgb(1, 2, 3)', muted: 'rgb(4, 5, 6)' };

  it('draws the bend curve from corner to corner', () => {
    const d = bendPath();
    expect(d.startsWith('M4.0 44.0')).toBe(true);
    expect(d.endsWith('L92.0 4.0')).toBe(true);
  });

  it('rides the dot along the curve with SMIL, or leaves it still', () => {
    expect(noteSvg(ink, true)).toContain('<animateMotion');
    expect(noteSvg(ink, false)).not.toContain('<animateMotion');
    expect(noteSvg(ink, true)).toContain(ink.text);
  });

  it('prints the translated line after the image, and falls back to the English one', () => {
    const log = vi.spyOn(console, 'log').mockImplementation(() => {});
    expect(printConsoleNote({ 'telemetry-note': 'Hola' }, ink, true)).toBe(true);
    expect(log.mock.calls[0]?.[0]).toBe('%c %cHola');
    expect(String(log.mock.calls[0]?.[1])).toContain('data:image/svg+xml');
    printConsoleNote({}, ink, false);
    expect(String(log.mock.calls[1]?.[0])).toContain('This page is the Flyover. Turn it off in Settings, Appearance');
    log.mockRestore();
  });
});
