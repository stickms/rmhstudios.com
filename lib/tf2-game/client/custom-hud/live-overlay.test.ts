import { describe, expect, it } from 'vitest';
import type { LoadedHud } from './source';
import { LiveOverlay } from './live-overlay';

const F = 'resource/ui/a.res';
const hud = (text: string): LoadedHud['overlay'] => new Map([[F, { kind: 'text', text, sha1: text }]]);
const read = (o: LoadedHud['overlay']) => {
  const c = o.get(F);
  return c?.kind === 'text' ? c.text : undefined;
};
const GOOD = '"a.res"\n{\n\t"P"\n\t{\n\t\t"wide"\t"10"\n\t}\n}\n';
const HALF = '"a.res"\n{\n\t"P"\n\t{\n\t\t"wide"\t"10\n';

describe('a HUD while it is typed', () => {
  it('keeps a file’s last good version until its syntax reads well again', () => {
    const live = new LiveOverlay(() => GOOD);
    expect(live.take(hud(GOOD)).waiting).toEqual([]);
    const half = live.take(hud(HALF));
    expect(half.waiting).toEqual([F]);
    expect(read(half.overlay)).toBe(GOOD);
    const next = GOOD.replace('10', '20');
    const done = live.take(hud(next));
    expect(done.waiting).toEqual([]);
    expect(read(done.overlay)).toBe(next);
  });

  it('falls back to the base file for a first edit, and accepts a file that came broken', () => {
    expect(new LiveOverlay(() => GOOD).take(hud(HALF)).overlay.has(F)).toBe(false);
    const own = new LiveOverlay(() => undefined).take(hud(HALF));
    expect(own.waiting).toEqual([]);
    expect(read(own.overlay)).toBe(HALF);
  });
});
