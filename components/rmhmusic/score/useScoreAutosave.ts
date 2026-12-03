/**
 * useScoreAutosave — saves the editor's score when it has changed. A change waits 5 seconds after the last
 * edit (a burst of notes is one save), a failed save tries again on the next edit or "Save now", and
 * leaving the page with unsaved changes asks first. `markSaved` is dispatched only for the score that was
 * actually sent, so an edit made while a save was in flight stays unsaved.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';

export type SaveStatus = 'saved' | 'unsaved' | 'saving' | 'failed';

export const AUTOSAVE_MS = 5000;

export function useScoreAutosave({
  doc,
  dirty,
  save,
  onSaved,
}: {
  doc: ScoreDoc;
  dirty: boolean;
  save: (doc: ScoreDoc) => Promise<void>;
  /** Called with the score that reached the server. */
  onSaved: (doc: ScoreDoc) => void;
}): { status: SaveStatus; saveNow: () => void } {
  const [status, setStatus] = useState<SaveStatus>('saved');
  /** Bumped when a save ends, so a score edited meanwhile gets its own timer. */
  const [settled, setSettled] = useState(0);
  const sending = useRef(false);
  const latest = useRef({ doc, save, onSaved });
  latest.current = { doc, save, onSaved };

  const flush = useCallback(async () => {
    if (sending.current) return;
    const sent = latest.current.doc;
    sending.current = true;
    setStatus('saving');
    try {
      await latest.current.save(sent);
      latest.current.onSaved(sent);
      setStatus(latest.current.doc === sent ? 'saved' : 'unsaved');
    } catch {
      setStatus('failed');
    } finally {
      sending.current = false;
      setSettled((n) => n + 1);
    }
  }, []);

  useEffect(() => {
    if (!dirty) {
      setStatus('saved');
      return;
    }
    setStatus((s) => (s === 'saving' ? s : 'unsaved'));
    const timer = setTimeout(() => void flush(), AUTOSAVE_MS);
    return () => clearTimeout(timer);
  }, [dirty, doc, flush, settled]);

  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => {
      e.preventDefault();
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [dirty]);

  return { status, saveNow: () => void flush() };
}
