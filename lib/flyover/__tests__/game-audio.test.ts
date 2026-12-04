/**
 * Spine Run's sound (Sprint 16, 22, FR-4): nothing sounds, and no context is made, before the start press; the loop is
 * rendered deterministically into one buffer; the master gain is 30 % and mute and pause silence it.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => {
  const gains: Array<{ gain: { value: number; setTargetAtTime: ReturnType<typeof vi.fn> } }> = [];
  const ctx = {
    currentTime: 0,
    sampleRate: 8000,
    destination: {},
    createGain: vi.fn(() => {
      const node = {
        gain: { value: 1, setTargetAtTime: vi.fn(), setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() },
        connect: vi.fn(),
        disconnect: vi.fn(),
      };
      gains.push(node);
      return node;
    }),
    createBuffer: vi.fn((_c: number, length: number) => ({ length, copyToChannel: vi.fn() })),
    createBufferSource: vi.fn(() => ({
      buffer: null,
      loop: false,
      connect: vi.fn(),
      disconnect: vi.fn(),
      start: vi.fn(),
      stop: vi.fn(),
    })),
    createOscillator: vi.fn(() => ({
      type: '',
      frequency: { setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() },
      connect: vi.fn(),
      disconnect: vi.fn(),
      start: vi.fn(),
      stop: vi.fn(),
    })),
  };
  return { ctx, gains, getAudioContext: vi.fn(() => ctx), resumeAudioContext: vi.fn() };
});
vi.mock('@/lib/shared/platform', () => ({
  getAudioContext: h.getAudioContext,
  resumeAudioContext: h.resumeAudioContext,
}));

import { createAudio, EFFECTS, LOOP_SECONDS, MASTER_GAIN, midiHz, renderLoop } from '../game/audio';

beforeEach(() => {
  h.getAudioContext.mockClear();
  h.resumeAudioContext.mockClear();
  h.ctx.createOscillator.mockClear();
  h.ctx.createBufferSource.mockClear();
  h.gains.length = 0;
});

describe('before the start press', () => {
  it('makes no context and plays nothing', () => {
    const audio = createAudio();
    audio.effect('eat');
    audio.effect('finish');
    audio.setMuted(false);
    audio.setPaused(true);
    audio.setPaused(false);
    audio.stop();
    expect(h.getAudioContext).not.toHaveBeenCalled();
    expect(h.ctx.createOscillator).not.toHaveBeenCalled();
  });
  it('starts the loop, resumes the context and plays effects only from the start', () => {
    const audio = createAudio();
    audio.start();
    expect(h.getAudioContext).toHaveBeenCalledTimes(1);
    expect(h.resumeAudioContext).toHaveBeenCalledTimes(1);
    expect(h.ctx.createBufferSource).toHaveBeenCalledTimes(1);
    audio.effect('hop');
    expect(h.ctx.createOscillator).toHaveBeenCalledTimes(EFFECTS.hop.length);
    audio.effect('finish');
    expect(h.ctx.createOscillator).toHaveBeenCalledTimes(EFFECTS.hop.length + EFFECTS.finish.length);
  });
});

describe('the master gain', () => {
  it('is 30 %, and mute and pause take it to nothing', () => {
    expect(MASTER_GAIN).toBe(0.3);
    const audio = createAudio();
    audio.start();
    const master = h.gains[0];
    expect(master?.gain.value).toBe(0.3);
    audio.setMuted(true);
    expect(master?.gain.setTargetAtTime).toHaveBeenLastCalledWith(0, 0, 0.02);
    audio.effect('eat');
    expect(h.ctx.createOscillator).not.toHaveBeenCalled();
    audio.setMuted(false);
    expect(master?.gain.setTargetAtTime).toHaveBeenLastCalledWith(0.3, 0, 0.02);
    audio.setPaused(true);
    expect(master?.gain.setTargetAtTime).toHaveBeenLastCalledWith(0, 0, 0.02);
    audio.setPaused(false);
    expect(master?.gain.setTargetAtTime).toHaveBeenLastCalledWith(0.3, 0, 0.02);
    audio.setMuted(false);
  });
});

describe('the loop', () => {
  it('is four bars at 120 a minute, eight seconds, rendered the same each time and never clipping', () => {
    expect(LOOP_SECONDS).toBe(8);
    const a = renderLoop(8000);
    const b = renderLoop(8000);
    expect(a).toHaveLength(64000);
    expect(Array.from(a.slice(0, 2000))).toEqual(Array.from(b.slice(0, 2000)));
    let peak = 0;
    let energy = 0;
    for (const s of a) {
      peak = Math.max(peak, Math.abs(s));
      energy += s * s;
    }
    expect(peak).toBeLessThanOrEqual(0.95 + 1e-6);
    expect(energy).toBeGreaterThan(1);
  });
  it('tunes to concert pitch', () => {
    expect(midiHz(69)).toBeCloseTo(440, 9);
    expect(midiHz(57)).toBeCloseTo(220, 9);
  });
});
