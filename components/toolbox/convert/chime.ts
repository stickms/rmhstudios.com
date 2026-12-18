import { getAudioContext } from '@/lib/shared/platform';

/**
 * The file tools' finish sounds (owner, 2026-12-18: "make any audio soft and pleasant to listen to"). Synthesised, so
 * there is no file to fetch or credit: sine tones with a quiet octave partial (a soft bell), a slow attack, a long
 * decay and a low-pass that takes the edge off, at a low level. Done is a rising major arpeggio (C5, E5, G5); a
 * failure is two low falling notes. Silent where the device has no audio.
 */

interface Note {
  freq: number;
  at: number;
  peak: number;
  decay: number;
}

function play(notes: readonly Note[]): void {
  const ctx = getAudioContext();
  if (!ctx) return;
  void ctx.resume().then(() => {
    const out = ctx.createBiquadFilter();
    out.type = 'lowpass';
    out.frequency.value = 2400;
    out.Q.value = 0.5;
    out.connect(ctx.destination);
    const now = ctx.currentTime + 0.02;
    for (const note of notes) {
      const start = now + note.at;
      for (const [mult, level] of [
        [1, 1],
        [2, 0.18],
      ] as const) {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = 'sine';
        osc.frequency.value = note.freq * mult;
        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.exponentialRampToValueAtTime(note.peak * level, start + 0.025);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + note.decay);
        osc.connect(gain).connect(out);
        osc.start(start);
        osc.stop(start + note.decay + 0.05);
      }
    }
  });
}

/** Everything in the queue has finished. */
export function chimeDone(): void {
  play([
    { freq: 523.25, at: 0, peak: 0.06, decay: 1.1 },
    { freq: 659.25, at: 0.12, peak: 0.055, decay: 1.1 },
    { freq: 783.99, at: 0.24, peak: 0.05, decay: 1.4 },
  ]);
}

/** The queue finished, and at least one file failed. */
export function chimeFailed(): void {
  play([
    { freq: 392, at: 0, peak: 0.05, decay: 0.9 },
    { freq: 311.13, at: 0.16, peak: 0.045, decay: 1.2 },
  ]);
}
