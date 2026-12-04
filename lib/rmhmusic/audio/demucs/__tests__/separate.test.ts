import { describe, expect, it } from 'vitest';
import { fft, istft, reflectPad, stft } from '../dsp';
import { DEMUCS, prepareSegment, segmentStarts, separate, type SegmentRunner } from '../separate';

/** Band-limited test audio (a handful of sines below Nyquist): Demucs drops the Nyquist bin, so white noise cannot be rebuilt. */
function noise(n: number, seed: number): Float32Array {
  let s = seed;
  const next = () => {
    s = (s * 1664525 + 1013904223) % 4294967296;
    return s / 4294967296;
  };
  const tones = Array.from({ length: 12 }, () => ({
    w: 0.02 + next() * 1.4,
    a: 0.05 + next() * 0.1,
    p: next() * 6.28,
  }));
  return Float32Array.from({ length: n }, (_, i) => tones.reduce((sum, t) => sum + t.a * Math.sin(t.w * i + t.p), 0));
}

describe('dsp', () => {
  it('fft matches a direct DFT', () => {
    const n = 16;
    const x = Array.from({ length: n }, (_, i) => Math.sin(i) + i / 10);
    const re = Float64Array.from(x);
    const im = new Float64Array(n);
    fft(re, im);
    for (let k = 0; k < n; k++) {
      let sr = 0;
      let si = 0;
      for (let t = 0; t < n; t++) {
        sr += x[t]! * Math.cos((2 * Math.PI * k * t) / n);
        si -= x[t]! * Math.sin((2 * Math.PI * k * t) / n);
      }
      expect(re[k]).toBeCloseTo(sr, 9);
      expect(im[k]).toBeCloseTo(si, 9);
    }
  });

  it('istft(stft(x)) returns x away from the edges', () => {
    const x = noise(8192, 1);
    const back = istft(stft(x, 1024, 256), 1024, 256);
    for (let i = 1024; i < 8192 - 1024; i++) expect(back[i]).toBeCloseTo(x[i]!, 4);
  });

  it('reflect-pads like torch', () => {
    expect(Array.from(reflectPad(Float32Array.from([1, 2, 3, 4]), 2, 3))).toEqual([3, 2, 1, 2, 3, 4, 3, 2, 1]);
  });
});

describe('separate', () => {
  /** A fake network that returns the mix as the first stem and silence for the rest. */
  const identity: SegmentRunner = async ({ waveform, spec }) => {
    const { bins, frames, segment, stems } = DEMUCS;
    const freq = new Float32Array(stems.length * 4 * bins * frames);
    freq.set(spec, 0); // stem 0 spectrogram = the mix spectrogram
    const time = new Float32Array(stems.length * 2 * segment);
    void waveform;
    return { freq, time };
  };

  it('plans segments that reach the end', () => {
    expect(segmentStarts(1000)).toEqual([0]);
    const total = DEMUCS.segment * 2;
    const starts = segmentStarts(total);
    expect(starts.at(-1)! + DEMUCS.segment).toBeGreaterThanOrEqual(total);
    expect(starts[1]! - starts[0]!).toBe(Math.floor(DEMUCS.segment * 0.75));
  });

  it('prepares a segment of the expected shape', () => {
    const l = noise(DEMUCS.segment, 2);
    const { waveform, spec } = prepareSegment(l, l);
    expect(waveform.length).toBe(2 * DEMUCS.segment);
    expect(spec.length).toBe(4 * DEMUCS.bins * DEMUCS.frames);
  });

  it('rebuilds the input through the whole STFT/ISTFT and overlap chain', async () => {
    const total = Math.round(DEMUCS.segment * 1.3);
    const audio = { left: noise(total, 3), right: noise(total, 4) };
    const calls: number[] = [];
    const out = await separate(audio, identity, { onProgress: (p) => calls.push(p) });
    let worst = 0;
    for (let i = 0; i < total; i++) {
      worst = Math.max(
        worst,
        Math.abs(out.drums.left[i]! - audio.left[i]!),
        Math.abs(out.drums.right[i]! - audio.right[i]!),
      );
    }
    expect(worst).toBeLessThan(2e-3);
    expect(out.vocals.left.every((v) => v === 0)).toBe(true);
    expect(calls.at(-1)).toBe(1);
    expect(calls.length).toBe(2);
  }, 30_000);

  it('adds the waveform branch to the spectrogram branch', async () => {
    const total = 5000;
    const audio = { left: noise(total, 5), right: noise(total, 6) };
    const run: SegmentRunner = async () => {
      const { bins, frames, segment, stems } = DEMUCS;
      const time = new Float32Array(stems.length * 2 * segment);
      time.fill(0.25, 3 * 2 * segment, 3 * 2 * segment + 2 * segment); // vocals: constant 0.25
      return { freq: new Float32Array(stems.length * 4 * bins * frames), time };
    };
    const out = await separate(audio, run);
    expect(out.vocals.left[100]).toBeCloseTo(0.25, 5);
    expect(out.vocals.right[total - 1]).toBeCloseTo(0.25, 5);
    expect(out.bass.left[100]).toBe(0);
  });

  it('stops when aborted', async () => {
    const controller = new AbortController();
    controller.abort();
    const audio = { left: noise(5000, 7), right: noise(5000, 8) };
    await expect(separate(audio, identity, { signal: controller.signal })).rejects.toMatchObject({
      name: 'AbortError',
    });
  });
});
