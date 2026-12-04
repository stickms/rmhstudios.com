/**
 * useTranscribe — one audio import: decode the picked file, transcribe the chosen stretch on this device (with
 * progress and cancel), then turn the heard notes into a draft score that follows the tempo and meter as the member
 * changes them (no second transcription). Saved only on `save`, as a private song.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { orFallback } from '@/lib/errors/settle';
import { notesToDraft, type HeardNote } from '@/lib/rmhmusic/audio/notes-to-score';
import { estimateTempo } from '@/lib/rmhmusic/audio/tempo';
import { AudioFileError, decodeAudio, selectSamples, SAMPLE_RATE, transcribe } from '@/lib/rmhmusic/audio/transcribe';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { createSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import type { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';

export type Instrument = (typeof INSTRUMENTS)[number];
/** What to listen to: the whole recording, or one stem Demucs pulls out of it first. */
export type Source = 'mix' | 'other' | 'vocals' | 'bass';
export type Stage = 'download' | 'separate' | 'notes';
export type Phase = 'idle' | 'decoding' | 'ready' | 'working' | 'done' | 'error';
const DEFAULT_BPM = 100;
export const LENGTHS = [30, 60, 120] as const;

export function useTranscribe() {
  const queryClient = useQueryClient();
  const samples = useRef<Float32Array | null>(null);
  const file = useRef<File | null>(null);
  const abort = useRef<AbortController | null>(null);
  const [phase, setPhase] = useState<Phase>('idle');
  const [error, setError] = useState('');
  const [name, setName] = useState('');
  const [duration, setDuration] = useState(0);
  const [start, setStart] = useState(0);
  const [length, setLength] = useState<(typeof LENGTHS)[number]>(30);
  const [progress, setProgress] = useState(0);
  const [source, setSource] = useState<Source>('mix');
  const [stage, setStage] = useState<Stage>('notes');
  const [heard, setHeard] = useState<HeardNote[]>([]);
  const [instrument, setInstrument] = useState<Instrument>('guitar');
  /** The tempo the member typed; until they do, the draft follows the tempo heard in the recording. */
  const [typedBpm, setBpm] = useState<number | null>(null);
  const [beats, setBeats] = useState(4);

  useEffect(() => () => abort.current?.abort(), []);

  // Stem separation needs a capable browser and the model file on the server; otherwise only "whole recording".
  const separation = useQuery({
    queryKey: ['rmhmusic', 'demucs-available'],
    queryFn: async () => {
      const model = await import('@/lib/rmhmusic/audio/demucs/model');
      return model.demucsSupported() && (await model.demucsAvailable());
    },
    staleTime: 5 * 60_000,
    retry: false,
  });

  const open = useCallback(async (picked: File | undefined) => {
    abort.current?.abort();
    samples.current = null;
    file.current = null;
    setHeard([]);
    setBpm(null);
    setError('');
    setPhase('idle');
    if (!picked) return;
    setPhase('decoding');
    try {
      const s = await decodeAudio(picked);
      samples.current = s;
      file.current = picked;
      setName(picked.name);
      setDuration(s.length / SAMPLE_RATE);
      setStart(0);
      setPhase('ready');
    } catch (err) {
      setError(err instanceof AudioFileError ? err.message : "Couldn't open that file.");
      setPhase('error');
    }
  }, []);

  const run = useCallback(async () => {
    const all = samples.current;
    if (!all) return;
    const controller = new AbortController();
    abort.current = controller;
    setPhase('working');
    setProgress(0);
    setError('');
    let failure = 'transcribe-failed';
    try {
      let heardSamples = selectSamples(all, start, length);
      const stem = source === 'mix' ? null : source;
      const picked = file.current;
      if (stem && picked) {
        failure = 'separate-failed';
        setStage('download');
        const [model, { separate }, { decodeStereoStretch, toTranscribeRate }] = await Promise.all([
          import('@/lib/rmhmusic/audio/demucs/model'),
          import('@/lib/rmhmusic/audio/demucs/separate'),
          import('@/lib/rmhmusic/audio/demucs/audio'),
        ]);
        const net = await model.loadDemucs({ onDownload: setProgress, signal: controller.signal });
        try {
          setStage('separate');
          setProgress(0);
          const stretch = await decodeStereoStretch(picked, start, length);
          const stems = await separate(stretch, net.run, { onProgress: setProgress, signal: controller.signal });
          heardSamples = toTranscribeRate(stems[stem]);
        } finally {
          await orFallback(net.dispose(), undefined, { source: 'rmhmusic:demucs-dispose' });
        }
        failure = 'transcribe-failed';
      }
      setStage('notes');
      setProgress(0);
      const notes = await transcribe(heardSamples, { onProgress: setProgress, signal: controller.signal });
      setHeard(notes);
      setPhase('done');
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        setPhase('ready');
        return;
      }
      setError(failure);
      setPhase('error');
    }
  }, [length, source, start]);

  const cancel = useCallback(() => abort.current?.abort(), []);

  const estimate = useMemo(() => estimateTempo(heard), [heard]);
  const bpm = typedBpm ?? estimate?.bpm ?? DEFAULT_BPM;

  const draft = useMemo(() => {
    if (phase !== 'done') return null;
    const base = blankScore(instrument);
    return notesToDraft(heard, { bpm, beats, beatType: 4, instrument, tuning: base.meta.tuning });
  }, [beats, bpm, heard, instrument, phase]);

  const save = useCallback(
    async (meta: { title: string; composer: string }) => {
      if (!draft) return null;
      const song = await api(createSongApi, { body: { ...meta, tags: [], instrument, score: draft, source: 'audio' } });
      await queryClient.invalidateQueries({ queryKey: ['rmhmusic', 'songbook'] });
      return song.id;
    },
    [draft, instrument, queryClient],
  );

  return {
    phase,
    error,
    name,
    duration,
    start,
    setStart,
    length,
    setLength,
    progress,
    source,
    setSource,
    stage,
    canSeparate: separation.data === true,
    instrument,
    setInstrument,
    bpm,
    setBpm,
    /** The tempo heard in the recording, or null when it keeps none. */
    heardBpm: estimate?.bpm ?? null,
    /** True while the draft uses a tempo the member typed rather than the one heard. */
    bpmTyped: typedBpm !== null,
    useHeardBpm: () => setBpm(null),
    beats,
    setBeats,
    draft,
    heardCount: heard.length,
    open,
    run,
    cancel,
    save,
  };
}
