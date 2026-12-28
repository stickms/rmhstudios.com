import { getAudioContext, resumeAudioContext } from '@/lib/shared/platform';
import { passes, pitch, type Hole } from './strip';

/** The partials of a steel tine: its own note, and two that die at once and make the pluck. */
const PARTIALS = [
  { ratio: 1, loud: 1, rings: 1.7 },
  { ratio: 3.98, loud: 0.22, rings: 0.42 },
  { ratio: 6.27, loud: 0.09, rings: 0.12 },
] as const;

/** Plays the holes as the strip meets the comb, from now. Returns the hand that stops it. */
export function playStrip(holes: readonly Hole[]): () => void {
  const ctx = getAudioContext();
  if (!ctx) return () => undefined;
  resumeAudioContext();
  const out = ctx.createGain();
  out.gain.value = 0.16;
  out.connect(ctx.destination);
  const start = ctx.currentTime + 0.02;
  const voices: OscillatorNode[] = [];
  for (const hole of holes) {
    const at = start + passes(hole.slot);
    const loud = Math.min(1, 0.55 + 0.15 * Math.log2(hole.count));
    for (const p of PARTIALS) {
      const voice = ctx.createOscillator();
      const gain = ctx.createGain();
      voice.frequency.value = pitch(hole) * p.ratio;
      gain.gain.setValueAtTime(0, at);
      gain.gain.linearRampToValueAtTime(loud * p.loud, at + 0.004);
      gain.gain.exponentialRampToValueAtTime(0.0001, at + p.rings);
      voice.connect(gain).connect(out);
      voice.start(at);
      voice.stop(at + p.rings);
      voices.push(voice);
    }
  }
  return () => {
    // A hand on the comb: the notes still ringing are damped, not cut.
    const now = ctx.currentTime;
    out.gain.setTargetAtTime(0, now, 0.03);
    for (const v of voices) v.stop(now + 0.2);
    window.setTimeout(() => out.disconnect(), 300);
  };
}
