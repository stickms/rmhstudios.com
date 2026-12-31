/**
 * Charts made by the TypeScript `generateBeatmap`, for the Rust analyser to make again (`beatmap.rs`):
 * `pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/slice-it/tests/beatmap.ts`.
 *
 * The signals are made here and there by the same sums, in `+ - * /` alone, so that both have the same samples. Of each
 * chart a hash of every number and string is kept, with a few figures that say where to look when it differs.
 */
import { writeFileSync } from "node:fs";
import { generateBeatmap } from "../../../../features/slice-it/engine/beatmap";

/** name, sample rate, channels, seconds, BPM, how far the tempo drifts, loudness, BPM hint (0: none). */
const CASES = [
  ["drums and bass", 48000, 2, 24, 128, 0, 1, 64],
  ["a drifting band", 44100, 1, 20, 97, 0.08, 0.5, 0],
  ["noise", 8000, 1, 6, 150, 0, 0.001, 0],
  ["too short", 22050, 1, 0.5, 120, 0, 1, 0],
] as const;

function synth([
  ,
  rate,
  channels,
  seconds,
  bpm,
  drift,
  gain,
]: (typeof CASES)[number]): Float32Array[] {
  const length = Math.floor(rate * seconds);
  const mono = new Float64Array(length);
  let state = 7;
  const random = () => (state = (state * 75 + 74) % 65537) / 65537 - 0.5;
  // A square-ish wave that dies away as `(1 - s/long)^2`.
  const hit = (
    at: number,
    long: number,
    hz: number,
    level: number,
    noise: number,
    held: boolean,
  ) => {
    const from = Math.floor(at * rate);
    const count = Math.floor(long * rate);
    for (let i = 0; i < count && from + i < length; i++) {
      const phase = (i * hz) / rate;
      const wave = phase - Math.floor(phase) < 0.5 ? 1 : -1;
      const left = 1 - i / count;
      const shape = held ? 1 : left * left;
      mono[from + i] +=
        level * shape * (wave * (1 - noise) + random() * 2 * noise);
    }
  };
  let beat = 60 / bpm;
  for (let k = 0, at = 0.2; at < seconds; k++) {
    if (k % 2 === 0) hit(at, 0.15, 60, 0.8, 0, false);
    else hit(at, 0.12, 190, 0.5, 0.7, false);
    if (k % 3 !== 0) hit(at + beat / 2, 0.04, 5000, 0.25, 0.9, false);
    if (k % 7 === 3) hit(at + (beat * 3) / 4, 0.04, 5000, 0.2, 0.9, false);
    if (k % 8 === 0) hit(at, beat * 3, 82, 0.3, 0, true);
    if (k % 16 >= 8 && k % 4 === 1) hit(at, beat * 2, 660, 0.2, 0, true);
    at += beat;
    beat *= k % 24 < 12 ? 1 + drift / 12 : 1 - drift / 12;
  }
  return Array.from({ length: channels }, (_, c) =>
    Float32Array.from(mono, (v) => v * gain * (c ? 0.6 : 1)),
  );
}

/** FNV-1a over the chart: numbers by their bits, objects by their sorted keys. */
function hash(value: unknown): string {
  let h = 0x811c9dc5;
  const eat = (text: string) => {
    for (const byte of Buffer.from(text))
      h = Math.imul(h ^ byte, 0x01000193) >>> 0;
  };
  const walk = (v: unknown) => {
    if (typeof v === "number") {
      const bits = Buffer.alloc(8);
      bits.writeDoubleBE(v + 0);
      eat(`n${bits.toString("hex")}`);
    } else if (Array.isArray(v)) {
      eat("[");
      v.forEach(walk);
      eat("]");
    } else if (v !== null && typeof v === "object") {
      eat("{");
      for (const [key, item] of Object.entries(v).sort(([a], [b]) =>
        a < b ? -1 : 1,
      )) {
        eat(key);
        walk(item);
      }
      eat("}");
    } else eat(`${typeof v}:${String(v)}`);
  };
  walk(value);
  return h.toString(16).padStart(8, "0");
}

const charts = CASES.map((spec) => {
  const [name, rate, , , , , , hint] = spec;
  const channels = synth(spec);
  const map = generateBeatmap(
    {
      sampleRate: rate,
      length: channels[0].length,
      numberOfChannels: channels.length,
      getChannelData: (c) => channels[c],
    },
    { id: `case ${name}`, name, artist: "A", bpmHint: hint || undefined },
  );
  return {
    name,
    bpm: map.bpm,
    confidence: map.tempoConfidence,
    noteCounts: map.noteCounts,
    hash: hash(map),
  };
});
writeFileSync(
  new URL("beatmap.json", import.meta.url),
  `${JSON.stringify(charts, null, 2)}\n`,
);
