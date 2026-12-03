/**
 * usePlayback — plays a score and reports where it is, for a cursor to follow. Wraps `createPlayer`
 * (`lib/rmhmusic/score/player.ts`). Changing the score (an edit) stops playback, since its timeline is
 * different; leaving the page stops it too. The first play wakes the audio context from the tap.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { soundStatus, wakeSound } from '@/lib/rmhmusic/learn/audio/voice';
import type { Cursor } from '@/lib/rmhmusic/score/editor';
import { buildTimeline, indexOfEvent, measureRange } from '@/lib/rmhmusic/score/playback';
import { createPlayer, type Player } from '@/lib/rmhmusic/score/player';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';

export const SPEEDS = [0.5, 0.75, 1, 1.25] as const;
export type Speed = (typeof SPEEDS)[number];

export interface Playback {
  playing: boolean;
  /** The event sounding now, or null when stopped. */
  position: Cursor | null;
  speed: Speed;
  /** Whether sound could not start (no Web Audio, or it never woke). */
  blocked: boolean;
  hasNotes: boolean;
  /** Play from an event (default: the start). `loopMeasure` repeats that event's measure. */
  play: (from?: Cursor, loopMeasure?: boolean) => void;
  pause: () => void;
  setSpeed: (s: Speed) => void;
}

export function usePlayback(doc: ScoreDoc): Playback {
  const timeline = useMemo(() => buildTimeline(doc), [doc]);
  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState<Cursor | null>(null);
  const [speed, setSpeedState] = useState<Speed>(1);
  const [blocked, setBlocked] = useState(false);
  const player = useRef<Player | null>(null);
  const speedRef = useRef<Speed>(1);
  speedRef.current = speed;

  useEffect(() => {
    const p = createPlayer(timeline, {
      bpm: doc.meta.bpm,
      onPosition: (i) => {
        const t = timeline[i];
        if (t) setPosition({ measure: t.measure, event: t.event });
      },
      onEnd: () => {
        setPlaying(false);
        setPosition(null);
      },
    });
    p.setSpeed(speedRef.current);
    player.current = p;
    return () => {
      p.dispose();
      player.current = null;
      setPlaying(false);
      setPosition(null);
    };
  }, [timeline, doc.meta.bpm]);

  const play = useCallback(
    (from?: Cursor, loopMeasure = false) => {
      const p = player.current;
      if (!p) return;
      void (async () => {
        if (soundStatus() !== 'ready') {
          const ok = await wakeSound();
          if (!ok) {
            setBlocked(true);
            return;
          }
        }
        setBlocked(false);
        const start = from ? Math.max(0, indexOfEvent(timeline, from.measure, from.event)) : 0;
        const range = loopMeasure && from ? measureRange(timeline, from.measure) : null;
        p.setLoop(range);
        p.play(range ? range.from : start);
        setPlaying(true);
      })();
    },
    [timeline],
  );

  const pause = useCallback(() => {
    player.current?.pause();
    setPlaying(false);
    setPosition(null);
  }, []);

  const setSpeed = useCallback((s: Speed) => {
    setSpeedState(s);
    player.current?.setSpeed(s);
  }, []);

  return {
    playing,
    position,
    speed,
    blocked,
    hasNotes: timeline.some((t) => t.notes.length > 0),
    play,
    pause,
    setSpeed,
  };
}
