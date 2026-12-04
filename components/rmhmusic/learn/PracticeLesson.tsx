/**
 * PracticeLesson — `/rmhmusic/practice`: a flashcard session over the learner's remembered cards.
 * It deals the cards that are due, most overdue first, topped up to ten with cards never asked
 * before from the shipped reading lessons' decks of the learner's path (`buildPracticeSession`;
 * a singer's is their range's deck, drawn as the range reads it, a tenor's with the treble 8), and
 * runs the same screen as a reading lesson (`FlashcardSession`, `flashcardsMachine`, unchanged).
 *
 * When the session ends it posts one review per card, graded from the first answer — `again` for a
 * miss, `easy`/`good`/`hard` for a right one by its speed — and the server schedules each card
 * (FSRS) with its own clock. Practice
 * completes no lesson and pays no XP or stars, so there is nothing to farm: its result is the
 * sentence saying how many notes were named. A failed post keeps the result on screen with Retry
 * (which posts the same reviews again), a sign-out with a sign-in link back here.
 *
 * The session is dealt once, when both the profile (for the input) and the cards have loaded, and
 * then held, so a later change to the stored cards (this session's own save) never re-deals it.
 */

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { SlidersHorizontal } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Card } from '@/lib/rmhmusic/learn/content/decks';
import {
  PRACTICE_CARDS,
  buildPracticeSession,
  buildWeakSession,
  completedLessonIds,
  newCardsLeft,
  practiceDecks,
  stateFromRow,
} from '@/lib/rmhmusic/learn/content/practice';
import { DEFAULT_NEW_PER_DAY } from '@/lib/rmhmusic/learn/srs/practice-settings';
import { STAFF_TIMES, gradeAttempt } from '@/lib/rmhmusic/learn/srs/grade';
import { useLearnStore } from '@/lib/rmhmusic/learn/store';
import { isVoiceRange, staffCardRange, voiceReading } from '@/lib/rmhmusic/learn/voice/range';
import { beginSoundSession } from '@/lib/rmhmusic/learn/audio/instruments/engine';
import type { PlayOptions } from '@/lib/rmhmusic/learn/audio/voice';
import { useLearnerSound } from './SoundDialog';
import { PRIMARY_BUTTON, SECONDARY_BUTTON, TEXT_BUTTON } from './buttons';
import { FlashcardSession, type Answered } from './FlashcardLesson';
import { InputSetup } from './InputSetup';
import { FlashcardSkeleton, Shell } from './LessonScreen';
import { useLearnerShape } from './useLearnerShape';
import { beginActivity } from '@/lib/rmhmusic/learn/activity-clock';
import { useInputRelease } from './useLearnInput';
import { useArrival } from '@/components/ui/arrive';

const RETURN_TO = '/rmhmusic/practice';

/**
 * What a finished session posts: one review per card, in the order they were asked. The grade is
 * the FIRST answer's (`gradeAttempt`): a miss is `again` even when Learning mode made the learner
 * try again until it was right, and a right answer is `easy`, `good` or `hard` by how long it took.
 */
function reviewsOf(answered: readonly Answered[]) {
  return answered.map((a) => ({
    cardId: a.card.id,
    grade: gradeAttempt(
      {
        right: a.right,
        ms: a.ms ?? null,
      },
      STAFF_TIMES,
    ),
  }));
}

function Practice({
  cards,
  paused,
  octaveClef,
  lowCard,
}: {
  cards: Card[];
  paused: boolean;
  /** A tenor's cards: the treble clef with the small 8 (sounding an octave below the page). */
  octaveClef: boolean;
  /** An alto's cards: the low card (the range reaches G3). */
  lowCard: boolean;
}) {
  const { t } = useTranslation('c-rmhmusic');
  // The session is on screen: its length is measured from here (the practice log).
  useEffect(() => beginActivity(), []);
  // The learner's sound, in its own sound session (as a lesson: loading, then samples or the tone).
  const soundId = useLearnerSound();
  const sound = useMemo<PlayOptions>(
    () => ({
      instrument: soundId,
    }),
    [soundId],
  );
  // Before the session's own effects can sound anything (see LessonScreen).
  useLayoutEffect(() => beginSoundSession(soundId), [soundId]);
  return (
    <FlashcardSession
      cards={cards}
      octaveClef={octaveClef}
      lowCard={lowCard}
      paused={paused}
      sound={sound}
      save={(_fx, answered) => useLearnStore.getState().saveReviews(reviewsOf(answered))}
      doneTitle={t('practice-done', {
        defaultValue: 'Practice done',
      })}
      returnTo={RETURN_TO}
      stars={false}
    />
  );
}

export function PracticeLesson({ weak = false }: { weak?: boolean }) {
  const { t } = useTranslation('c-rmhmusic');
  const status = useLearnStore((s) => s.status);
  const error = useLearnStore((s) => s.error);
  const cardsStatus = useLearnStore((s) => s.cardsStatus);
  const [setupOpen, setSetupOpen] = useState(false);
  const setupButton = useRef<HTMLButtonElement>(null);
  const shape = useLearnerShape();
  useInputRelease();

  // Dealt once (see the header). Until then null; an empty deal means nothing is due or new.
  const [octaveClef, setOctaveClef] = useState(false);
  const [lowCard, setLowCard] = useState(false);
  const [session, setSession] = useState<Card[] | null>(null);
  // New cards left in today's allowance when the session was dealt (the empty message says so).
  const [newLeft, setNewLeft] = useState<number | null>(null);
  if (session === null && status === 'ready' && cardsStatus === 'ready') {
    const rows = useLearnStore.getState().cards.map((r) => ({
      cardId: r.cardId,
      state: stateFromRow(r),
    }));
    // A singer practises their range's deck, read the way their range reads (a tenor's 8).
    const profile = useLearnStore.getState().profile;
    const range = profile?.instrument === 'voice' && isVoiceRange(profile.voiceRange) ? profile.voiceRange : null;
    setOctaveClef(range !== null && voiceReading(range).octaveClef);
    setLowCard(range !== null && staffCardRange(range) === 'low');
    const now = Date.now();
    const stored = useLearnStore.getState().cards;
    const left = newCardsLeft(stored, now, profile?.newPerDay ?? DEFAULT_NEW_PER_DAY);
    setNewLeft(left);
    setSession(
      weak
        ? // Weak spots: the weakest reviewed cards, due or not (Insights' "Drill my weak spots").
          buildWeakSession(rows, now, PRACTICE_CARDS)
        : buildPracticeSession(
            rows,
            practiceDecks(profile?.instrument, range, completedLessonIds(useLearnStore.getState().progress)),
            now,
            Math.random,
            PRACTICE_CARDS,
            left,
          ),
    );
  }

  useEffect(() => {
    const store = useLearnStore.getState();
    void store.load();
    void store.loadCards();
  }, []);

  const signIn = (
    <div role="alert" className="rmm-sheet space-y-3 p-5">
      <p className="text-app-text">
        {t('error-signed-out', {
          defaultValue: 'Your session ended. Sign in again to continue.',
        })}
      </p>
      <Link
        to="/login"
        search={{
          callbackURL: RETURN_TO,
        }}
        className={PRIMARY_BUTTON}
      >
        {t('sign-in', {
          defaultValue: 'Sign in',
        })}
      </Link>
    </div>
  );

  let body: ReactNode;
  let loading = false;
  if (session !== null && session.length > 0) {
    body = <Practice cards={session} octaveClef={octaveClef} lowCard={lowCard} paused={setupOpen} />;
  } else if (session !== null) {
    body = (
      <div className="rmm-sheet space-y-3 p-5">
        <p className="text-app-text-muted">
          {weak
            ? t('practice-weak-none', {
                defaultValue: 'No weak spots yet. Answer a few cards in Practice first.',
              })
            : t('practice-nothing-due', {
                defaultValue: 'Nothing to practise right now. Come back when a card is due.',
              })}
        </p>
        {!weak && newLeft === 0 ? (
          <p className="text-app-text-muted">
            {t('practice-new-used', {
              defaultValue: "You've added today's new cards.",
            })}{' '}
            <Link to="/rmhmusic/insights" className={TEXT_BUTTON}>
              {t('practice-raise-limit', {
                defaultValue: 'Change the daily limit',
              })}
            </Link>
          </p>
        ) : null}
        <Link to="/rmhmusic" className={PRIMARY_BUTTON}>
          {t('lesson-back-to-path', {
            defaultValue: 'Back to your lessons',
          })}
        </Link>
      </div>
    );
  } else if ((status === 'error' && error === 'unauthorized') || cardsStatus === 'unauthorized') {
    body = signIn;
  } else if (status === 'error' || cardsStatus === 'load_failed') {
    body = (
      <div role="alert" className="rmm-sheet space-y-3 p-5">
        <p className="text-app-text">
          {t('practice-load-failed', {
            defaultValue: "Couldn't load your practice cards.",
          })}
        </p>
        <button
          type="button"
          onClick={() => {
            const store = useLearnStore.getState();
            void store.load();
            void store.loadCards();
          }}
          className={PRIMARY_BUTTON}
        >
          {t('retry', {
            defaultValue: 'Try again',
          })}
        </button>
      </div>
    );
  } else {
    loading = true;
    // The low card's height for an alto, read from the layout route's look at the profile before the store loads
    // (as a lesson's placeholder does), so the card does not grow when the session is dealt.
    body = (
      <FlashcardSkeleton
        low={shape.instrument === 'voice' && shape.voiceRange !== null && staffCardRange(shape.voiceRange) === 'low'}
      />
    );
  }
  const arrival = useArrival(!loading);

  const inputHidden = session !== null ? session.length === 0 : !loading;
  return (
    <Shell
      title={
        weak
          ? t('practice-weak-title', {
              defaultValue: 'Weak spots',
            })
          : t('practice', {
              defaultValue: 'Practice',
            })
      }
      busy={session === null && status !== 'error' && cardsStatus !== 'load_failed'}
      action={
        // As in a lesson: always in the header so nothing moves, and usable while the cards load; hidden (and inert)
        // only when there is nothing to practise or the cards failed to load. Icon-only under 400px.
        <div className={inputHidden ? 'invisible' : undefined} inert={inputHidden || undefined}>
          <button
            ref={setupButton}
            type="button"
            onClick={() => setSetupOpen(true)}
            aria-label={t('change-input', {
              defaultValue: 'Change input',
            })}
            className={`${SECONDARY_BUTTON} min-w-11 max-[399px]:px-0`}
          >
            <SlidersHorizontal className="h-4 w-4 shrink-0" aria-hidden="true" />
            <span aria-hidden="true" className="max-[399px]:hidden">
              {t('change-input', {
                defaultValue: 'Change input',
              })}
            </span>
          </button>
        </div>
      }
    >
      <div className={arrival}>{body}</div>
      <InputSetup open={setupOpen} onOpenChange={setSetupOpen} returnFocus={setupButton} />
    </Shell>
  );
}
