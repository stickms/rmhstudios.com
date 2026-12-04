/**
 * useTranscribe — one audio import: decode the picked file, transcribe the chosen stretch on this device (with
 * progress and cancel), then turn the heard notes into a draft score that follows the tempo and meter as the member
 * changes them (no second transcription). Saved only on `save`, as a private song.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { notesToDraft, type HeardNote } from '@/lib/rmhmusic/audio/notes-to-score';
import { AudioFileError, decodeAudio, selectSamples, SAMPLE_RATE, transcribe } from '@/lib/rmhmusic/audio/transcribe';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { createSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import type { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';

export type Instrument = (typeof INSTRUMENTS)[number];
export type Phase = 'idle' | 'decoding' | 'ready' | 'working' | 'done' | 'error';
export const LENGTHS = [30, 60, 120] as const;

export function useTranscribe() {
  const queryClient = useQueryClient();
  const samples = useRef<Float32Array | null>(null);
  const abort = useRef<AbortController | null>(null);
  const [phase, setPhase] = useState<Phase>('idle');
  const [error, setError] = useState('');
  const [name, setName] = useState('');
  const [duration, setDuration] = useState(0);
  const [start, setStart] = useState(0);
  const [length, setLength] = useState<(typeof LENGTHS)[number]>(30);
  const [progress, setProgress] = useState(0);
  const [heard, setHeard] = useState<HeardNote[]>([]);
  const [instrument, setInstrument] = useState<Instrument>('guitar');
  const [bpm, setBpm] = useState(100);
  const [beats, setBeats] = useState(4);

  useEffect(() => () => abort.current?.abort(), []);

  const open = useCallback(async (file: File | undefined) => {
    abort.current?.abort();
    samples.current = null;
    setHeard([]);
    setError('');
    setPhase('idle');
    if (!file) return;
    setPhase('decoding');
    try {
      const s = await decodeAudio(file);
      samples.current = s;
      setName(file.name);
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
    try {
      const notes = await transcribe(selectSamples(all, start, length), {
        onProgress: setProgress,
        signal: controller.signal,
      });
      setHeard(notes);
      setPhase('done');
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        setPhase('ready');
        return;
      }
      setError('transcribe-failed');
      setPhase('error');
    }
  }, [length, start]);

  const cancel = useCallback(() => abort.current?.abort(), []);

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
    instrument,
    setInstrument,
    bpm,
    setBpm,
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
