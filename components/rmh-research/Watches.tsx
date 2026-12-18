/**
 * Weekly watches for members, on paper. `WatchList` is the member's watches as rows, each with its way to open and to
 * stop it; the Library sheet and the topics sheet both set it. `WatchControl` sits beside a list of papers: "Watch
 * weekly" keeps its set of picks and has the papers new to it emailed once a week. State is said in words, never by
 * colour alone, and each change is announced politely.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { addWatch, removeWatch, setWatchEmail } from '@/lib/rmh-research/watch-actions';
import { watchKey } from '@/lib/rmh-research/watch/watch';
import { WATCH_LIMIT, type WatchList as WatchListData, type WatchView } from '@/lib/rmh-research/watches.contract';
import { WATCHES_KEY, watchListOptions } from '@/lib/rmh-research/watches.queries';
import type { TopicPickRef } from '@/lib/rmh-research/topics.contract';
import { Act, Check } from './paper/controls';
import { Empty, Loading, Row, Rows } from './paper/lists';
import { useFig } from './fig';
import { PickNames } from './topic-names';

const NS = 'c-rmh-research';

function usePut() {
  const qc = useQueryClient();
  return (change: (ws: WatchView[]) => WatchView[]) =>
    qc.setQueryData<WatchListData>(WATCHES_KEY, (old) => (old ? { ...old, watches: change(old.watches) } : old));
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
    <div className="pp-watch">
      <Check
        label={t('rr-wt-watch', { defaultValue: 'Watch weekly' })}
        checked={on}
        aria-describedby="pp-watch-note"
        disabled={q.isPending || change.isPending || full}
        onChange={() => change.mutate()}
      />
      <p id="pp-watch-note" className="pp-note" dir="auto">
        {on
          ? t('rr-wt-on-note', { defaultValue: 'Its new papers come by email once a week. Press again to stop.' })
          : full
            ? t('rr-wt-full', { defaultValue: 'You watch {{n}} already. Stop one to watch this.', n: fig(limit) })
            : watch
              ? t('rr-wt-paused-note', { defaultValue: 'Watched, with its email paused. Press to have it emailed again.' })
              : t('rr-wt-off-note', { defaultValue: 'Have the papers new to these picks emailed to you once a week.' })}
      </p>
      <span className="pp-vh" aria-live="polite">
        {said}
      </span>
    </div>
  );
}

function WatchRow({ w }: { w: WatchView }) {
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
    <Row>
      <p className="pp-paper-title">
        <PickNames picks={w.names} />
      </p>
      <p className="pp-row-typed" dir="auto">
        {w.email ? t('rr-wt-state-on', { defaultValue: 'By email each week' }) : t('rr-wt-state-off', { defaultValue: 'Email paused' })}
      </p>
      <div className="pp-row-end">
        <Act to="/rmh-research/topics" search={{ pick: w.picks, order: 'newest' }}>
          {t('pp-wt-open', { defaultValue: 'Open' })}
        </Act>
        <Act onClick={() => email.mutate()} disabled={busy}>
          {w.email ? t('rr-wt-pause', { defaultValue: 'Pause the email' }) : t('rr-wt-resume', { defaultValue: 'Resume the email' })}
        </Act>
        <Act tone="stamp" onClick={() => stop.mutate()} disabled={busy}>
          {t('pp-wt-remove', { defaultValue: 'Remove' })}
        </Act>
      </div>
      <span className="pp-vh" aria-live="polite">
        {said}
      </span>
    </Row>
  );
}

/**
 * The member's watches as rows, each with Open, a pause or resume for its email, and Remove. Nothing is drawn for a
 * signed-out reader (the query is off);
 */
export function WatchList({ className }: { className?: string }) {
  const { t } = useTranslation(NS);
  const q = useQuery(watchListOptions(true));
  if (q.isPending) return <Loading lines={3} />;
  if (!q.data) return null;
  if (q.data.watches.length === 0) {
    return (
      <Empty>
        {t('pp-wt-empty', {
          defaultValue: 'Nothing watched yet. List the papers on a topic, then choose Watch weekly to have the new ones emailed once a week.',
        })}
      </Empty>
    );
  }
  return (
    <Rows className={className} label={t('pp-wt-list', { defaultValue: 'Your watches' })}>
      {q.data.watches.map((w) => (
        <WatchRow key={w.id} w={w} />
      ))}
    </Rows>
  );
}
