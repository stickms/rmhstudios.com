import { describe, expect, it } from 'vitest';
import { toTranscribeRate } from '../audio';

describe('toTranscribeRate', () => {
  it('halves the rate and averages the channels', () => {
    const n = 4410;
    const left = Float32Array.from({ length: n }, () => 0.5);
    const right = Float32Array.from({ length: n }, () => -0.1);
    const out = toTranscribeRate({ left, right });
    expect(out.length).toBe(n / 2);
    expect(out[100]).toBeCloseTo(0.2, 6);
  });

  it('keeps a tone below the new Nyquist at the right pitch', () => {
    const rate = 44100;
    const f = 440;
    const x = Float32Array.from({ length: rate }, (_, i) => Math.sin((2 * Math.PI * f * i) / rate));
    const out = toTranscribeRate({ left: x, right: x });
    let crossings = 0;
    for (let i = 1; i < out.length; i++) if (out[i - 1]! < 0 && out[i]! >= 0) crossings++;
    expect(crossings).toBeGreaterThan(438);
    expect(crossings).toBeLessThan(442);
  });
});
