/**
 * Audio → heard notes, in the browser only: nothing is uploaded and nothing is limited. The file is decoded and
 * resampled to Basic Pitch's 22.05 kHz mono with an `OfflineAudioContext`, then Basic Pitch (TensorFlow.js, loaded
 * on demand with its model from `/vendor/basic-pitch/`) finds the notes. `notes-to-score.ts` turns them into a draft.
 */
import type { HeardNote } from './notes-to-score';

export const SAMPLE_RATE = 22050;
const MODEL_URL = '/vendor/basic-pitch/model.json';

export class AudioFileError extends Error {}

/** The whole file as mono samples at 22.05 kHz. */
export async function decodeAudio(file: File): Promise<Float32Array> {
  const Offline =
    window.OfflineAudioContext ??
    (window as unknown as { webkitOfflineAudioContext?: typeof OfflineAudioContext }).webkitOfflineAudioContext;
  if (!Offline) throw new AudioFileError('This browser cannot read audio files.');
  let buffer: AudioBuffer;
  try {
    buffer = await new Offline(1, SAMPLE_RATE, SAMPLE_RATE).decodeAudioData(await file.arrayBuffer());
  } catch {
    throw new AudioFileError("That file couldn't be read as audio. Try an MP3, WAV, OGG or M4A file.");
  }
  const mono = new Float32Array(buffer.length);
  for (let c = 0; c < buffer.numberOfChannels; c++) {
    const data = buffer.getChannelData(c);
    for (let i = 0; i < mono.length; i++) mono[i]! += data[i]! / buffer.numberOfChannels;
  }
  return mono;
}

/** `[startSec, startSec + lengthSec)` of the samples. */
export function selectSamples(samples: Float32Array, startSec: number, lengthSec: number): Float32Array {
  const from = Math.max(0, Math.min(samples.length, Math.round(startSec * SAMPLE_RATE)));
  return samples.slice(from, Math.min(samples.length, from + Math.round(lengthSec * SAMPLE_RATE)));
}

/** Find the notes in mono 22.05 kHz samples. Rejects with an `AbortError` when `signal` aborts. */
export async function transcribe(
  samples: Float32Array,
  opts: { onProgress?: (fraction: number) => void; signal?: AbortSignal } = {},
): Promise<HeardNote[]> {
  const bp = await import('@spotify/basic-pitch');
  const frames: number[][] = [];
  const onsets: number[][] = [];
  const contours: number[][] = [];
  await new bp.BasicPitch(MODEL_URL).evaluateModel(
    samples,
    (f, o, c) => {
      frames.push(...f);
      onsets.push(...o);
      contours.push(...c);
    },
    (p) => {
      if (opts.signal?.aborted) throw new DOMException('Cancelled', 'AbortError');
      opts.onProgress?.(Math.max(0, Math.min(1, p)));
    },
  );
  if (opts.signal?.aborted) throw new DOMException('Cancelled', 'AbortError');
  return bp
    .noteFramesToTime(bp.addPitchBendsToNoteEvents(contours, bp.outputToNotesPoly(frames, onsets, 0.5, 0.3, 5)))
    .map((n) => ({ startSec: n.startTimeSeconds, durSec: n.durationSeconds, midi: n.pitchMidi, amp: n.amplitude }));
}
