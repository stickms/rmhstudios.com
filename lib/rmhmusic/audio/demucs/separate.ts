/**
 * Demucs (htdemucs) stem separation around an injected network runner. The network itself (the 180 MB ONNX file)
 * runs in `model.ts`; everything else is here and testable without it: cut the audio into the model's fixed 7.8 s
 * segments with overlap, build each segment's two inputs (the waveform and a complex spectrogram), turn the
 * network's two outputs (a spectrogram mask branch and a waveform branch) back into audio, and cross-fade the
 * segments. Mean/std normalisation happens inside the network, so none is needed here.
 */
import { istft, reflectPad, stft, type Spectrogram } from './dsp';

export const DEMUCS = {
  sampleRate: 44100,
  fft: 4096,
  hop: 1024,
  /** Samples per network call (7.8 s). */
  segment: 343980,
  bins: 2048,
  frames: 336,
  overlap: 0.25,
  stems: ['drums', 'bass', 'other', 'vocals'] as const,
} as const;

export type Stem = (typeof DEMUCS.stems)[number];
export interface Stereo {
  left: Float32Array;
  right: Float32Array;
}

/** What the network takes and gives for one segment (flat, row-major, batch 1). */
export interface SegmentRunner {
  (input: { waveform: Float32Array; spec: Float32Array }): Promise<{
    /** `[stems, 4, bins, frames]`: the spectrogram branch. */
    freq: Float32Array;
    /** `[stems, 2, segment]`: the waveform branch. */
    time: Float32Array;
  }>;
}

const { fft: NFFT, hop: HOP, segment: N, bins: BINS, frames: FRAMES } = DEMUCS;
const STEMS = DEMUCS.stems.length;

/** The two network inputs for one segment of exactly `DEMUCS.segment` samples per channel. */
export function prepareSegment(left: Float32Array, right: Float32Array) {
  const le = Math.ceil(N / HOP);
  const pad = Math.floor(HOP / 2) * 3;
  const padRight = pad + le * HOP - N;
  const spec = new Float32Array(4 * BINS * FRAMES);
  [left, right].forEach((channel, c) => {
    const centred = reflectPad(reflectPad(channel, pad, padRight), NFFT / 2, NFFT / 2);
    const s = stft(centred, NFFT, HOP);
    for (let f = 0; f < FRAMES; f++) {
      for (let b = 0; b < BINS; b++) {
        const src = (f + 2) * s.bins + b;
        spec[(c * 2 * BINS + b) * FRAMES + f] = s.re[src]!;
        spec[((c * 2 + 1) * BINS + b) * FRAMES + f] = s.im[src]!;
      }
    }
  });
  const waveform = new Float32Array(2 * N);
  waveform.set(left, 0);
  waveform.set(right, N);
  return { waveform, spec };
}

/** One stem of one segment: the waveform branch plus the inverse STFT of the spectrogram branch. */
export function stemOfSegment(freq: Float32Array, time: Float32Array, stem: number): Stereo {
  const out: Float32Array[] = [];
  for (let c = 0; c < 2; c++) {
    const paddedFrames = FRAMES + 4;
    const bins = BINS + 1;
    const s: Spectrogram = {
      re: new Float32Array(paddedFrames * bins),
      im: new Float32Array(paddedFrames * bins),
      frames: paddedFrames,
      bins,
    };
    for (let f = 0; f < FRAMES; f++) {
      for (let b = 0; b < BINS; b++) {
        s.re[(f + 2) * bins + b] = freq[((stem * 4 + c * 2) * BINS + b) * FRAMES + f]!;
        s.im[(f + 2) * bins + b] = freq[((stem * 4 + c * 2 + 1) * BINS + b) * FRAMES + f]!;
      }
    }
    const wave = istft(s, NFFT, HOP);
    const from = NFFT / 2 + Math.floor(HOP / 2) * 3;
    const result = new Float32Array(N);
    const base = (stem * 2 + c) * N;
    for (let i = 0; i < N; i++) result[i] = wave[from + i]! + time[base + i]!;
    out.push(result);
  }
  return { left: out[0]!, right: out[1]! };
}

/** Segment start offsets: every `stride`, the last one reaching the end of the audio. */
export function segmentStarts(total: number): number[] {
  const stride = Math.floor(N * (1 - DEMUCS.overlap));
  const starts = [0];
  while (starts[starts.length - 1]! + N < total) starts.push(starts[starts.length - 1]! + stride);
  return starts;
}

/** Samples at each segment's edges that are never used: the spectrogram path cannot rebuild them. */
export const EDGE = 2048;

function widen(x: Float32Array): Float32Array {
  if (x.length > EDGE) return reflectPad(x, EDGE, EDGE);
  const out = new Float32Array(x.length + 2 * EDGE);
  out.set(x, EDGE);
  return out;
}

/**
 * Separate stereo 44.1 kHz audio into its four stems. The audio is reflect-padded by `EDGE` samples so its own ends
 * are interior to a segment; segments overlap by a quarter, ignore their first and last `EDGE` samples, and are
 * cross-faded. Rejects with an `AbortError` when `signal` aborts.
 */
export async function separate(
  input: Stereo,
  run: SegmentRunner,
  opts: { onProgress?: (fraction: number) => void; signal?: AbortSignal } = {},
): Promise<Record<Stem, Stereo>> {
  const audio = { left: widen(input.left), right: widen(input.right) };
  const total = audio.left.length;
  const stride = Math.floor(N * (1 - DEMUCS.overlap));
  const fade = N - stride - EDGE;
  const starts = segmentStarts(total);
  const acc = DEMUCS.stems.map(() => ({ left: new Float64Array(total), right: new Float64Array(total) }));
  const weight = new Float64Array(total);

  for (let s = 0; s < starts.length; s++) {
    if (opts.signal?.aborted) throw new DOMException('Cancelled', 'AbortError');
    const start = starts[s]!;
    const len = Math.min(N, total - start);
    const left = new Float32Array(N);
    const right = new Float32Array(N);
    left.set(audio.left.subarray(start, start + len));
    right.set(audio.right.subarray(start, start + len));
    const { freq, time } = await run(prepareSegment(left, right));
    if (opts.signal?.aborted) throw new DOMException('Cancelled', 'AbortError');

    const first = s === 0;
    const last = s === starts.length - 1;
    const w = new Float64Array(len);
    for (let i = 0; i < len; i++) {
      const fadeIn = first ? 1 : i < EDGE ? 0 : Math.min(1, (i - EDGE + 1) / fade);
      const fadeOut = last ? 1 : len - 1 - i < EDGE ? 0 : Math.min(1, (len - i - EDGE) / fade);
      w[i] = Math.min(fadeIn, fadeOut);
      weight[start + i] = weight[start + i]! + w[i]!;
    }
    for (let k = 0; k < STEMS; k++) {
      const stem = stemOfSegment(freq, time, k);
      const a = acc[k]!;
      for (let i = 0; i < len; i++) {
        a.left[start + i] = a.left[start + i]! + stem.left[i]! * w[i]!;
        a.right[start + i] = a.right[start + i]! + stem.right[i]! * w[i]!;
      }
    }
    opts.onProgress?.((s + 1) / starts.length);
  }

  const n = input.left.length;
  const result = {} as Record<Stem, Stereo>;
  DEMUCS.stems.forEach((name, k) => {
    const left = new Float32Array(n);
    const right = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const d = weight[EDGE + i]! > 0 ? weight[EDGE + i]! : 1;
      left[i] = acc[k]!.left[EDGE + i]! / d;
      right[i] = acc[k]!.right[EDGE + i]! / d;
    }
    result[name] = { left, right };
  });
  return result;
}
