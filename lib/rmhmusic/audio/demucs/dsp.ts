/**
 * The signal maths Demucs needs around its network, in plain TypeScript: a radix-2 FFT, a Hann-windowed STFT and its
 * inverse, and reflect padding. They match `torch.stft(..., normalized=True)` / `torch.istft` for the shapes htdemucs
 * uses. Double precision inside, `Float32Array` at the edges. No DOM, so it runs in node tests.
 */

const tables = new Map<number, { cos: Float64Array; sin: Float64Array; rev: Uint32Array }>();

function plan(n: number) {
  let t = tables.get(n);
  if (t) return t;
  if (n < 2 || (n & (n - 1)) !== 0) throw new RangeError('FFT size must be a power of two');
  const cos = new Float64Array(n / 2);
  const sin = new Float64Array(n / 2);
  for (let k = 0; k < n / 2; k++) {
    cos[k] = Math.cos((2 * Math.PI * k) / n);
    sin[k] = Math.sin((2 * Math.PI * k) / n);
  }
  const bits = Math.log2(n);
  const rev = new Uint32Array(n);
  for (let i = 0; i < n; i++) {
    let r = 0;
    for (let b = 0; b < bits; b++) r |= ((i >> b) & 1) << (bits - 1 - b);
    rev[i] = r;
  }
  t = { cos, sin, rev };
  tables.set(n, t);
  return t;
}

/** In-place complex FFT (`inverse` also divides by n). */
export function fft(re: Float64Array, im: Float64Array, inverse = false): void {
  const n = re.length;
  const { cos, sin, rev } = plan(n);
  for (let i = 0; i < n; i++) {
    const j = rev[i]!;
    if (j > i) {
      const tr = re[i]!;
      const ti = im[i]!;
      re[i] = re[j]!;
      im[i] = im[j]!;
      re[j] = tr;
      im[j] = ti;
    }
  }
  const sign = inverse ? 1 : -1;
  for (let size = 2; size <= n; size *= 2) {
    const half = size / 2;
    const step = n / size;
    for (let i = 0; i < n; i += size) {
      for (let j = 0; j < half; j++) {
        const wr = cos[j * step]!;
        const wi = sign * sin[j * step]!;
        const a = i + j;
        const b = a + half;
        const xr = re[b]! * wr - im[b]! * wi;
        const xi = re[b]! * wi + im[b]! * wr;
        re[b] = re[a]! - xr;
        im[b] = im[a]! - xi;
        re[a] = re[a]! + xr;
        im[a] = im[a]! + xi;
      }
    }
  }
  if (inverse) {
    for (let i = 0; i < n; i++) {
      re[i] = re[i]! / n;
      im[i] = im[i]! / n;
    }
  }
}

const windows = new Map<number, Float64Array>();
/** Periodic Hann window (torch's default). */
export function hann(n: number): Float64Array {
  let w = windows.get(n);
  if (!w) {
    w = new Float64Array(n);
    for (let i = 0; i < n; i++) w[i] = 0.5 * (1 - Math.cos((2 * Math.PI * i) / n));
    windows.set(n, w);
  }
  return w;
}

/** `torch.nn.functional.pad(x, (left, right), mode='reflect')` for one channel. */
export function reflectPad(x: Float32Array, left: number, right: number): Float32Array {
  const n = x.length;
  if (n < 2 || left >= n || right >= n) throw new RangeError('Signal too short to reflect-pad');
  const out = new Float32Array(left + n + right);
  for (let i = 0; i < left; i++) out[i] = x[left - i]!;
  out.set(x, left);
  for (let i = 0; i < right; i++) out[left + n + i] = x[n - 2 - i]!;
  return out;
}

export interface Spectrogram {
  /** frames × bins, row-major. */
  re: Float32Array;
  im: Float32Array;
  frames: number;
  bins: number;
}

/** Hann STFT, no centring, scaled by 1/sqrt(n) (torch `normalized=True`). Frame count is `floor((len-n)/hop)+1`. */
export function stft(x: Float32Array, n: number, hop: number): Spectrogram {
  const frames = Math.floor((x.length - n) / hop) + 1;
  const bins = n / 2 + 1;
  const w = hann(n);
  const scale = 1 / Math.sqrt(n);
  const re = new Float32Array(frames * bins);
  const im = new Float32Array(frames * bins);
  const fr = new Float64Array(n);
  const fi = new Float64Array(n);
  for (let f = 0; f < frames; f++) {
    for (let i = 0; i < n; i++) {
      fr[i] = x[f * hop + i]! * w[i]!;
      fi[i] = 0;
    }
    fft(fr, fi);
    for (let k = 0; k < bins; k++) {
      re[f * bins + k] = fr[k]! * scale;
      im[f * bins + k] = fi[k]! * scale;
    }
  }
  return { re, im, frames, bins };
}

/** Inverse of `stft`: weighted overlap-add, divided by the summed squared window. Length `(frames-1)*hop + n`. */
export function istft(spec: Spectrogram, n: number, hop: number): Float32Array {
  const { frames, bins } = spec;
  const length = (frames - 1) * hop + n;
  const out = new Float64Array(length);
  const norm = new Float64Array(length);
  const w = hann(n);
  const scale = Math.sqrt(n);
  const fr = new Float64Array(n);
  const fi = new Float64Array(n);
  for (let f = 0; f < frames; f++) {
    fr.fill(0);
    fi.fill(0);
    for (let k = 0; k < bins; k++) {
      fr[k] = spec.re[f * bins + k]!;
      fi[k] = spec.im[f * bins + k]!;
    }
    for (let k = 1; k < bins - 1; k++) {
      fr[n - k] = fr[k]!;
      fi[n - k] = -fi[k]!;
    }
    fft(fr, fi, true);
    for (let i = 0; i < n; i++) {
      out[f * hop + i] = out[f * hop + i]! + fr[i]! * w[i]! * scale;
      norm[f * hop + i] = norm[f * hop + i]! + w[i]! * w[i]!;
    }
  }
  const result = new Float32Array(length);
  for (let i = 0; i < length; i++) result[i] = norm[i]! > 1e-8 ? out[i]! / norm[i]! : 0;
  return result;
}
