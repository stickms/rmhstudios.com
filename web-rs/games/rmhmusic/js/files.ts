/**
 * What the import and transcribe screens of the Rust app ask of a library: pdf.js, the canvas, Basic Pitch
 * (TensorFlow.js) and Demucs. A script of its own (`page.json`'s `chunk`), loaded when one of the two screens first
 * needs it. It is the TypeScript the React screens run, not a copy: the pages are cut into the same strips and a
 * recording makes the same draft. The screens, their words and what is sent to the server are Rust's
 * (`src/ui/songs/import.rs` and `transcribe.rs`; `src/device/files.rs` has these commands and events).
 */
import { ImportFileError, openSource, type Source } from '@/components/rmhmusic/import/rasterize';
import { notesToDraft, type HeardNote } from '@/lib/rmhmusic/audio/notes-to-score';
import { estimateTempo } from '@/lib/rmhmusic/audio/tempo';
import { AudioFileError, decodeAudio, selectSamples, SAMPLE_RATE, transcribe } from '@/lib/rmhmusic/audio/transcribe';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import type { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { orFallback } from '@/lib/errors/settle';

const DEFAULT_BPM = 100;

type Command =
  | 'Demucs'
  | 'Cancel'
  | { Sheet: { job: number; field: string } }
  | { Page: { job: number; index: number } }
  | { Audio: { job: number; field: string } }
  | { Notes: { job: number; start: number; length: number; stem: 'other' | 'vocals' | 'bass' | null } }
  | { Draft: { bpm: number | null; beats: number; instrument: (typeof INSTRUMENTS)[number] } };

type Emit = (event: string) => void;

let sheet: { job: number; source: Source | null } = { job: 0, source: null };
let audio: { job: number; file: File | null; samples: Float32Array | null } = { job: 0, file: null, samples: null };
let abort: AbortController | null = null;
let heard: HeardNote[] = [];

const picked = (field: string) => document.querySelector<HTMLInputElement>(field)?.files?.[0];

async function openSheet({ job, field }: { job: number; field: string }, say: (e: object) => void) {
  sheet.source?.close();
  sheet = { job, source: null };
  const file = picked(field);
  if (!file) return;
  try {
    const source = await openSource(file);
    if (sheet.job !== job) return source.close();
    sheet.source = source;
    say({ SheetOpened: { job, count: source.count } });
  } catch (error) {
    say({ SheetFailed: { job, message: error instanceof ImportFileError ? error.message : null } });
  }
}

async function page({ job, index }: { job: number; index: number }, say: (e: object) => void) {
  const source = sheet.job === job ? sheet.source : null;
  if (!source) return;
  try {
    const image = await source.page(index);
    say({ PageImage: { job, index, strips: image.strips, preview: image.preview } });
  } catch (error) {
    say({ PageFailed: { job, index, file: error instanceof ImportFileError } });
  }
}

async function openAudio({ job, field }: { job: number; field: string }, say: (e: object) => void) {
  abort?.abort();
  audio = { job, file: null, samples: null };
  heard = [];
  const file = picked(field);
  if (!file) return;
  try {
    const samples = await decodeAudio(file);
    if (audio.job !== job) return;
    audio = { job, file, samples };
    say({ AudioOpened: { job, duration: samples.length / SAMPLE_RATE } });
  } catch (error) {
    say({ AudioFailed: { job, message: error instanceof AudioFileError ? error.message : null } });
  }
}

/** `useTranscribe`'s `run`. */
async function notes(
  {
    job,
    start,
    length,
    stem,
  }: { job: number; start: number; length: number; stem: 'other' | 'vocals' | 'bass' | null },
  say: (e: object) => void,
) {
  const { samples: all, file, job: of } = audio;
  if (!all) return;
  const controller = new AbortController();
  abort = controller;
  const onProgress = (fraction: number) => {
    if (abort === controller && !controller.signal.aborted) say({ Progress: { job, fraction } });
  };
  let separating = false;
  try {
    let heardSamples = selectSamples(all, start, length);
    if (stem && file) {
      separating = true;
      say({ Stage: { job, stage: 'Download' } });
      const [model, { separate }, { decodeStereoStretch, toTranscribeRate }] = await Promise.all([
        import('@/lib/rmhmusic/audio/demucs/model'),
        import('@/lib/rmhmusic/audio/demucs/separate'),
        import('@/lib/rmhmusic/audio/demucs/audio'),
      ]);
      const net = await model.loadDemucs({ onDownload: onProgress, signal: controller.signal });
      try {
        say({ Stage: { job, stage: 'Separate' } });
        onProgress(0);
        const stretch = await decodeStereoStretch(file, start, length);
        const stems = await separate(stretch, net.run, { onProgress, signal: controller.signal });
        heardSamples = toTranscribeRate(stems[stem]);
      } finally {
        await orFallback(net.dispose(), undefined, { source: 'rmhmusic:demucs-dispose' });
      }
      separating = false;
    }
    say({ Stage: { job, stage: 'Notes' } });
    onProgress(0);
    const found = await transcribe(heardSamples, { onProgress, signal: controller.signal });
    // Another recording was chosen meanwhile.
    if (audio.job !== of) return;
    heard = found;
    say({ Found: { job, count: found.length } });
  } catch (error) {
    const cancelled = error instanceof DOMException && error.name === 'AbortError';
    say({ Stopped: { job, cancelled, separating } });
  }
}

function draft(
  { bpm, beats, instrument }: { bpm: number | null; beats: number; instrument: (typeof INSTRUMENTS)[number] },
  say: (e: object) => void,
) {
  const estimate = estimateTempo(heard);
  const used = bpm ?? estimate?.bpm ?? DEFAULT_BPM;
  const base = blankScore(instrument);
  const doc = notesToDraft(heard, { bpm: used, beats, beatType: 4, instrument, tuning: base.meta.tuning });
  say({ Drafted: { doc, bpm: used, heard: estimate?.bpm ?? null } });
}

async function demucs(say: (e: object) => void) {
  let available = false;
  try {
    const model = await import('@/lib/rmhmusic/audio/demucs/model');
    available = model.demucsSupported() && (await model.demucsAvailable());
  } catch {
    // As React's query that failed: only the whole recording is offered.
  }
  say({ Demucs: { available } });
}

function run(command: string, emit: Emit): void {
  const asked = JSON.parse(command) as Command;
  const say = (event: object) => emit(JSON.stringify(event));
  if (asked === 'Demucs') void demucs(say);
  else if (asked === 'Cancel') abort?.abort();
  else if ('Sheet' in asked) void openSheet(asked.Sheet, say);
  else if ('Page' in asked) void page(asked.Page, say);
  else if ('Audio' in asked) void openAudio(asked.Audio, say);
  else if ('Notes' in asked) void notes(asked.Notes, say);
  else draft(asked.Draft, say);
}

(window as unknown as { __rmhmusicFiles: { run: typeof run } }).__rmhmusicFiles = { run };
