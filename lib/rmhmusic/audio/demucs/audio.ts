/**
 * Audio plumbing around separation: a stereo 44.1 kHz decode of the stretch to separate, and turning a stem into the
 * mono 22.05 kHz samples Basic Pitch wants. The decode is client only; the resampling is pure.
 */
import type { Stereo } from './separate';

export const STEM_RATE = 44100;
const OUT_RATE = 22050;

/** Decode `file` to stereo 44.1 kHz and keep `[startSec, startSec + lengthSec)`. */
export async function decodeStereoStretch(file: File, startSec: number, lengthSec: number): Promise<Stereo> {
  const Offline =
    window.OfflineAudioContext ??
    (window as unknown as { webkitOfflineAudioContext?: typeof OfflineAudioContext }).webkitOfflineAudioContext;
  const buffer = await new Offline(2, STEM_RATE, STEM_RATE).decodeAudioData(await file.arrayBuffer());
  const from = Math.max(0, Math.min(buffer.length, Math.round(startSec * STEM_RATE)));
  const to = Math.min(buffer.length, from + Math.round(lengthSec * STEM_RATE));
  const left = buffer.getChannelData(0).slice(from, to);
  const right = (buffer.numberOfChannels > 1 ? buffer.getChannelData(1) : buffer.getChannelData(0)).slice(from, to);
  return { left, right };
}

/** Stereo 44.1 kHz → mono 22.05 kHz: average the channels, low-pass with [1 2 1]/4, keep every second sample. */
export function toTranscribeRate(stem: Stereo): Float32Array {
  const n = Math.floor(stem.left.length / 2);
  const mono = (i: number) => {
    const j = Math.max(0, Math.min(stem.left.length - 1, i));
    return (stem.left[j]! + stem.right[j]!) / 2;
  };
  const out = new Float32Array(n);
  for (let i = 0; i < n; i++) out[i] = (mono(2 * i - 1) + 2 * mono(2 * i) + mono(2 * i + 1)) / 4;
  return out;
}

export { OUT_RATE };
