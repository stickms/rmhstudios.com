/**
 * The `?flyover-debug` panel (Sprint 16, 23): the rows and controls, rendered on the server (no jsdom), and the model's
 * snapshot reading. The panel is a developer surface; it still carries the one raised surface and a labelled control each.
 */
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { telemetryLabels } from '../labels-telemetry';
import { DebugPanelView, type DebugPanelViewProps } from '../DebugPanel';
import { EMPTY_SNAPSHOT, pendingList, readSnapshot, startDebug, type DebugSnapshot } from '@/lib/flyover/debug';
import type { EngineProbe } from '@/lib/flyover/telemetry';

const labels = telemetryLabels(((key: string, o?: { defaultValue?: string }) => o?.defaultValue ?? key) as never);

const SNAP: DebugSnapshot = {
  ...EMPTY_SNAPSHOT,
  state: 'active',
  tier: 2,
  ceiling: 3,
  planeCount: 41,
  families: ['ribbon', 'grid', 'slabs'],
  pending: ['frame', 'scroll'],
  p50: 3.2,
  p95: 9.7,
  planes: [{ kind: 'row', x: 10, y: 20, w: 300, h: 80 }],
  margins: [
    { family: 'rulers', side: 'start', granted: true, x: 4, y: 40, w: 60, h: 20 },
    { family: 'marks', side: 'end', granted: false, x: 700, y: 60, w: 50, h: 20 },
    { family: 'lost', side: 'end', granted: false, x: 0, y: 0, w: 0, h: 0 },
  ],
  hooked: true,
};

const props = (over: Partial<DebugPanelViewProps> = {}): DebugPanelViewProps => ({
  snap: SNAP,
  labels,
  outlines: true,
  seek: 100,
  idle: '',
  format: (n) => String(n),
  onSeek: () => {},
  onIdle: () => {},
  onOutlines: () => {},
  ...over,
});

describe('DebugPanelView', () => {
  const html = renderToStaticMarkup(<DebugPanelView {...props()} />);

  it('is one raised overlay, labelled, in the page', () => {
    expect(html.match(/surface-overlay/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Flyover debug"');
    expect(html).toContain('data-flyover-debug');
  });

  it('lists state, tier, planes, families, pending and the frame times', () => {
    for (const [name, value] of [
      ['State', 'active'],
      ['Tier', '2 / 3'],
      ['Driver', 'frame'],
      ['Planes', '41'],
      ['Families', 'ribbon, grid, slabs'],
      ['Pending', 'frame, scroll'],
      ['Frame p50', '3.2 ms'],
      ['Frame p95', '9.7 ms'],
    ] as const) {
      expect(html).toContain(`<dt>${name}</dt><dd dir="ltr">${value}</dd>`);
    }
    expect(html).toContain('<dt>Reason</dt><dd dir="ltr">none</dd>');
  });

  it('has the seek slider, the ambient idle field and the outlines toggle, each named', () => {
    expect(html).toContain('Seek transition');
    expect(html).toContain('role="slider"');
    expect(html).toContain('aria-labelledby="fly-debug-seek"');
    expect(html).toContain('Ambient idle (ms)');
    expect(html).toContain('type="number"');
    expect(html).toContain('aria-pressed="true"');
    // The shared Button wraps its label (`data-slot="button-label"`); the toggle is still a button named Outlines.
    expect(html).toMatch(/<button[^>]*aria-pressed="true"[^>]*>(<[^>]*>)*Outlines</);
  });

  it('outlines every plane and every granted or denied reservation, and not a loser with no width', () => {
    expect(html).toContain('data-debug-outlines');
    expect(html.match(/fly-debug__plane/g)).toHaveLength(1);
    expect(html.match(/fly-debug__slot"/g)).toHaveLength(1);
    expect(html.match(/fly-debug__slot--denied/g)).toHaveLength(1);
    expect(html).toMatch(/<svg[^>]*aria-hidden="true"/);
  });

  it('draws no outlines when they are off, and disables the controls when the engine has no debug hook', () => {
    const off = renderToStaticMarkup(
      <DebugPanelView {...props({ outlines: false, snap: { ...SNAP, hooked: false } })} />,
    );
    expect(off).not.toContain('data-debug-outlines');
    expect(off).toContain('aria-pressed="false"');
    expect(off).toMatch(/<input[^>]*disabled/);
  });

  it('reads nothing as "none", not as a blank', () => {
    const empty = renderToStaticMarkup(<DebugPanelView {...props({ snap: EMPTY_SNAPSHOT })} />);
    expect(empty).toContain('<dt>State</dt><dd dir="ltr">none</dd>');
    expect(empty).toContain('<dt>Pending</dt><dd dir="ltr">none</dd>');
  });
});

describe('readSnapshot', () => {
  const engine: EngineProbe = {
    status: () => ({ state: 'off', reason: 'still', cause: null, tier: null }),
    tier: () => null,
    onFrame: () => () => {},
  };

  it('falls back to the engine status where the debug hook is not installed', () => {
    expect(readSnapshot(undefined, engine)).toMatchObject({ state: 'off', reason: 'still', hooked: false });
  });

  it('reads the hook: counts, families, pending channels, the frame window and the outlines', () => {
    const snap = readSnapshot(
      {
        state: 'active',
        reason: null,
        tier: 1,
        planeCount: 12,
        families: ['ribbon'],
        pending: { frame: true, timer: false, channels: ['scroll'] },
        quality: { p50: 2, p95: 5, frames: 30, ceiling: 3, failCause: null },
        outlines: { planes: [{ kind: 'row', x: 1, y: 2, w: 3, h: 4 }], margins: [] },
      },
      engine,
    );
    expect(snap).toMatchObject({
      state: 'active',
      tier: 1,
      ceiling: 3,
      planeCount: 12,
      families: ['ribbon'],
      pending: ['frame', 'scroll'],
      p50: 2,
      p95: 5,
      hooked: true,
    });
    expect(snap.planes).toHaveLength(1);
  });

  it('lists nothing pending at rest', () => {
    expect(pendingList({ frame: false, timer: false, channels: [] })).toEqual([]);
    expect(pendingList(undefined)).toEqual([]);
  });
});

describe('startDebug', () => {
  it('drives the hook from the controls and refreshes on measured frames, at most every 120 ms', () => {
    const calls: unknown[] = [];
    const hook = {
      state: 'active' as const,
      seek: (t: number | null, dir?: string) => calls.push(['seek', t, dir]),
      setAmbientIdleMs: (ms: number) => calls.push(['idle', ms]),
    };
    const taps: Array<() => void> = [];
    let clock = 0;
    const snaps: DebugSnapshot[] = [];
    const engine: EngineProbe = {
      status: () => null,
      tier: () => null,
      onFrame: (fn) => {
        taps.push(() => fn(1));
        return () => {};
      },
    };
    const c = startDebug(
      engine,
      () => hook,
      () => clock,
      (snap) => snaps.push(snap),
    );
    const first = snaps.length;
    clock = 50;
    taps[0]?.();
    expect(snaps.length).toBe(first);
    clock = 200;
    taps[0]?.();
    expect(snaps.length).toBe(first + 1);
    c.seek(2);
    c.seek(null);
    c.setAmbientIdleMs(1500.4);
    c.setAmbientIdleMs(Number.NaN);
    expect(calls).toEqual([
      ['seek', 1, 'lift'],
      ['seek', null, 'lift'],
      ['idle', 1500],
    ]);
    c.stop();
  });
});
