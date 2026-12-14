/**
 * Weekly watches (PR4) on the topics page, for members. Beside a list, "Watch weekly" keeps its set of picks and has
 * the papers new to it emailed once a week; on the page before any words, "What you watch" lists the member's
 * watches, each with its email paused or resumed and a way to stop. State is said in words and `aria-pressed`, never
 * by colour alone; each change is announced politely.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { addWatch, removeWatch, setWatchEmail } from '@/lib/rmh-research/watch-actions';
import { watchKey } from '@/lib/rmh-research/watch/watch';
import { WATCH_LIMIT, type WatchList, type WatchView } from '@/lib/rmh-research/watches.contract';
import { WATCHES_KEY, watchListOptions } from '@/lib/rmh-research/watches.queries';
import type { TopicPickRef } from '@/lib/rmh-research/topics.contract';
import { useFig } from './fig';
import { Therefore } from './notation';
import { PickNames } from './topic-names';

const NS = 'c-rmh-research';

function usePut() {
  const qc = useQueryClient();
  return (change: (ws: WatchView[]) => WatchView[]) =>
    qc.setQueryData<WatchList>(WATCHES_KEY, (old) => (old ? { ...old, watches: change(old.watches) } : old));
}

/** Beside a list: watch its picks weekly, or stop. */
export function WatchControl({ picks }: { picks: readonly TopicPickRef[] }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const q = useQuery(watchListOptions(true));
  const put = usePut();
  const [said, setSaid] = useState('');
  const key = watchKey(picks);
  const watch = q.data?.watches.find((w) => w.picks === key);
  const on = !!watch?.email;
  const limit = q.data?.limit ?? WATCH_LIMIT;
  const full = !watch && (q.data?.watches.length ?? 0) >= limit;
  const change = useMutation({
    mutationFn: async () => (on && watch ? (await removeWatch(watch.id), null) : (await addWatch(key)).watch),
    onSuccess: (next) => {
      if (next) put((ws) => [next, ...ws.filter((w) => w.id !== next.id)]);
      else put((ws) => ws.filter((w) => w.picks !== key));
      setSaid(
        next
          ? t('rr-wt-on-said', { defaultValue: 'Watched. New papers on these picks will come by email once a week.' })
          : t('rr-wt-off-said', { defaultValue: 'No longer watched.' }),
      );
    },
    onError: () => setSaid(t('rr-wt-failed', { defaultValue: 'That did not change. Try again.' })),
  });
  return (
    <div className="tp-watch">
      <button
        type="button"
        className="rr-btn rr-btn--sm"
        aria-pressed={on}
        aria-describedby="tp-watch-note"
        disabled={q.isPending || change.isPending || full}
        onClick={() => change.mutate()}
      >
        {on ? t('rr-wt-watched', { defaultValue: 'Watched weekly' }) : t('rr-wt-watch', { defaultValue: 'Watch weekly' })}
      </button>
      <span id="tp-watch-note" className="tp-watch-note" dir="auto">
        {on
          ? t('rr-wt-on-note', { defaultValue: 'Its new papers come by email once a week. Press again to stop.' })
          : full
            ? t('rr-wt-full', { defaultValue: 'You watch {{n}} already. Stop one to watch this.', n: fig(limit) })
            : watch
              ? t('rr-wt-paused-note', { defaultValue: 'Watched, with its email paused. Press to have it emailed again.' })
              : t('rr-wt-off-note', { defaultValue: 'Have the papers new to these picks emailed to you once a week.' })}
      </span>
      <span className="rr-vh" aria-live="polite">
        {said}
      </span>
    </div>
  );
}

function ShelfRow({ w }: { w: WatchView }) {
  const { t } = useTranslation(NS);
  const put = usePut();
  const [said, setSaid] = useState('');
  const email = useMutation({
    mutationFn: () => setWatchEmail(w.id, !w.email),
    onSuccess: ({ watch }) => {
      put((ws) => ws.map((x) => (x.id === watch.id ? watch : x)));
      setSaid(watch.email ? t('rr-wt-resumed', { defaultValue: 'Its email is on again.' }) : t('rr-wt-paused', { defaultValue: 'Its email is paused.' }));
    },
    onError: () => setSaid(t('rr-wt-failed', { defaultValue: 'That did not change. Try again.' })),
  });
  const stop = useMutation({
    mutationFn: () => removeWatch(w.id),
    onSuccess: () => put((ws) => ws.filter((x) => x.id !== w.id)),
    onError: () => setSaid(t('rr-wt-failed', { defaultValue: 'That did not change. Try again.' })),
  });
  const busy = email.isPending || stop.isPending;
  return (
    <li className="tp-shelf-row">
      <Link to="/rmh-research/topics" search={{ pick: w.picks, order: 'newest' }} className="tp-shelf-name">
        <PickNames picks={w.names} />
      </Link>
      <span className="tp-shelf-state" dir="auto">
        {w.email ? t('rr-wt-state-on', { defaultValue: 'By email each week' }) : t('rr-wt-state-off', { defaultValue: 'Email paused' })}
      </span>
      <span className="tp-shelf-acts">
        <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet" aria-pressed={!w.email} disabled={busy} onClick={() => email.mutate()}>
          {w.email ? t('rr-wt-pause', { defaultValue: 'Pause the email' }) : t('rr-wt-resume', { defaultValue: 'Resume the email' })}
        </button>
        <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet" disabled={busy} onClick={() => stop.mutate()}>
          {t('rr-wt-stop', { defaultValue: 'Stop watching' })}
        </button>
      </span>
      <span className="rr-vh" aria-live="polite">
        {said}
      </span>
    </li>
  );
}

/** On the page before any words: what the member watches. Nothing is drawn until the list has arrived. */
export function WatchShelf() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const q = useQuery(watchListOptions(true));
  if (!q.data) return null;
  const { watches, limit } = q.data;
  return (
    <section className="tp-shelf" aria-labelledby="tp-shelf-h">
      <h2 id="tp-shelf-h" className="tp-shelf-h">
        {t('rr-wt-shelf-h', { defaultValue: 'What you watch' })}{' '}
        <span className="tp-shelf-n rr-num" dir="auto">{t('rr-wt-shelf-n', { defaultValue: '{{n}} of {{limit}}', n: fig(watches.length), limit: fig(limit) })}</span>
      </h2>
      {watches.length === 0 ? (
        <p className="tp-none" dir="auto">
          {t('rr-wt-empty', {
            defaultValue: 'Nothing yet. List the papers on a topic above, then press Watch weekly to have the new ones emailed to you once a week.',
          })}
        </p>
      ) : (
        <ul className="tp-shelf-list">
          {watches.map((w) => (
            <ShelfRow key={w.id} w={w} />
          ))}
        </ul>
      )}
      <p className="tp-method rr-hand-worked" dir="auto">
        <Therefore silent />{' '}
        {t('rr-wt-method', {
          defaultValue:
            'Once a week OpenAlex is asked for the newest papers on each set you watch, published in the last three weeks, and you are sent only the ones you have not been sent before. One email a week at most, and none when nothing is new. Watching costs nothing from your daily allowance.',
        })}
      </p>
    </section>
  );
}
