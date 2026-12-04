/**
 * The flyover bridge (Sprint 16 Wave 0): the site raises events before the engine exists and the engine raises its
 * state back. It is on the critical path, so it must stay dependency-free and tiny.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { emitFlyover, onFlyover } from '../bridge';

describe('flyover bridge', () => {
  it('delivers an event and its detail to every listener, in order', () => {
    const calls: string[] = [];
    const a = onFlyover('state', (d) => calls.push(`a:${String(d)}`));
    const b = onFlyover('state', (d) => calls.push(`b:${String(d)}`));
    emitFlyover('state', 'active');
    expect(calls).toEqual(['a:active', 'b:active']);
    a();
    b();
  });

  it('keeps events apart and is a no-op with no listener', () => {
    const fn = vi.fn();
    const off = onFlyover('globe', fn);
    expect(() => emitFlyover('theme')).not.toThrow();
    emitFlyover('globe-kick', 12);
    expect(fn).not.toHaveBeenCalled();
    emitFlyover('globe', true);
    expect(fn).toHaveBeenCalledWith(true);
    off();
  });

  it('stops delivering after unsubscribe, even from inside a listener', () => {
    const second = vi.fn();
    let offSecond = () => {};
    const offFirst = onFlyover('invalidate', () => offSecond());
    offSecond = onFlyover('invalidate', second);
    // The first listener removes the second while the event is being delivered: the snapshot still calls it once.
    emitFlyover('invalidate');
    expect(second).toHaveBeenCalledTimes(1);
    emitFlyover('invalidate');
    expect(second).toHaveBeenCalledTimes(1);
    offFirst();
    offFirst();
  });

  it('a listener registered twice is called once', () => {
    const fn = vi.fn();
    const off1 = onFlyover('route', fn);
    const off2 = onFlyover('route', fn);
    emitFlyover('route');
    expect(fn).toHaveBeenCalledTimes(1);
    off1();
    off2();
  });

  it('imports nothing and touches no DOM (critical path, under 300 B minified)', () => {
    const src = readFileSync(join(__dirname, '../bridge.ts'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    expect(src).not.toMatch(/^\s*import\s/m);
    expect(src).not.toMatch(/\b(document|window|addEventListener|CustomEvent)\b/);
  });
});
