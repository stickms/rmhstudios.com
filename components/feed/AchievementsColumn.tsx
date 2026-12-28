import { useEffect, useMemo, useState } from 'react';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Pin, Trophy } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AchievementFilters, type AchievementListView } from '@/components/achievements/AchievementFilters';
import { CompareWithField } from '@/components/achievements/CompareWithField';
import { Stamp } from '@/components/journey/Stamp';
import { StampSheet } from '@/components/journey/StampSheet';
import { Numeral } from '@/components/today/Numeral';
import { useArrival } from '@/components/ui/arrive';
import { EmptyState } from '@/components/ui/empty-state';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { CATEGORY_LABELS, type AchievementCategory, type AchievementTier } from '@/lib/achievements/catalog';
import { closest, filterAchievements, sortAchievements } from '@/lib/achievements/tracking';
import {
  TRACKED_ACHIEVEMENTS_KEY,
  setAchievementTracked,
  trackedAchievementsQuery,
} from '@/lib/achievements/tracking.queries';
import { errorField, fetchJson } from '@/lib/http';
import { toast } from '@/lib/toast';
import { ColumnHeader } from './ColumnHeader';
import '@/components/today/today.css';
import '@/components/journey/journey.css';

interface AchievementView {
  id: string;
  name: string;
  description: string;
  icon: string;
  category: AchievementCategory;
  tier: AchievementTier;
  group: string | null;
  target: number;
  coinReward: number;
  secret: boolean;
  unlocked: boolean;
  unlockedAt: string | null;
  progress: number;
}
interface Payload {
  stats: { unlocked: number; total: number; coinsEarned: number };
  achievements: AchievementView[];
}

/** A person's achievements, as the list reads them and the profile's tab strip warms them. */
export const achievementsQuery = (userId: string) =>
  queryOptions({
    queryKey: ['achievements', userId] as const,
    queryFn: () => fetchJson<Payload>(`/api/achievements/${encodeURIComponent(userId)}`),
    staleTime: 15_000,
  });

const CATEGORY_ORDER: AchievementCategory[] = ['social', 'games', 'creator', 'economy', 'special'];
/** How many stamps the "Nearly there" row holds. */
const NEAR = 4;

/** Achievements as a stamp album: what is unlocked is printed, what is not is the space it leaves. */
export function AchievementsColumn({
  userId,
  hideHeader = false,
  own = false,
  initialData,
  onLoaded,
}: {
  userId: string;
  hideHeader?: boolean;
  /** The viewer's own achievements: adds tracking, the "Nearly there" row and the list filters. */
  own?: boolean;
  /** Called once the list has rendered with data (the profile scrolls its tab bar into view then). */
  onLoaded?: () => void;
  /** Achievement payload prefetched by the route loader; `null` when signed out. */
  initialData?: Payload | null;
}) {
  const { t } = useTranslation('feed');
  const { t: td } = useTranslation('f-discovery');
  const { t: tn } = useTranslation('achievement-tracker');
  const fmt = useLocaleFormat();
  const queryClient = useQueryClient();
  // The route loader's payload seeds the cache so the album paints immediately; otherwise
  // (another tab, another user) it is fetched like any query.
  const { data, isPending: loading } = useQuery({
    ...achievementsQuery(userId),
    ...(initialData ? { initialData } : {}),
  });
  const hasData = Boolean(data);
  const trackedQuery = useQuery(trackedAchievementsQuery(own));
  const [view, setView] = useState<AchievementListView>({ state: 'all', category: 'all', sort: 'catalog' });
  const [held, setHeld] = useState<string | null>(null);
  const toggle = useMutation({
    mutationFn: ({ id, tracked }: { id: string; tracked: boolean }) => setAchievementTracked(id, tracked),
    onSuccess: (next) => queryClient.setQueryData(TRACKED_ACHIEVEMENTS_KEY, next),
    onError: (error) => {
      toast.error(
        errorField(error, 'code') === 'limit'
          ? tn('track-limit', {
              count: trackedQuery.data?.max ?? 5,
              defaultValue_one: 'You can track up to {{count}} achievement. Untrack one first.',
              defaultValue: 'You can track up to {{count}} achievements. Untrack one first.',
            })
          : tn('track-failed', { defaultValue: 'Could not update your tracked achievements.' }),
      );
    },
  });
  const trackedIds = useMemo(() => new Set(trackedQuery.data?.tracked ?? []), [trackedQuery.data]);
  const rarity = useMemo(
    () => new Map(Object.entries(trackedQuery.data?.rarity ?? {}).map(([id, pct]) => [id, { pct }])),
    [trackedQuery.data],
  );
  useEffect(() => {
    if (hasData) onLoaded?.();
    // Once per arrival of data; a new `onLoaded` identity each render must not re-fire it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasData]);
  const arrival = useArrival(!loading);

  // The column's own title is there from the first frame; only its body waits.
  const header = !hideHeader && (
    <ColumnHeader icon={Trophy} title={t('achievements-header', { defaultValue: 'Achievements' })} />
  );
  if (loading) {
    return (
      <>
        {header}
        <div className="td-today jy-album--pending" aria-busy="true" />
      </>
    );
  }
  if (!data) {
    return (
      <EmptyState
        className={arrival}
        description={t('could-not-load-achievements', { defaultValue: 'Could not load achievements.' })}
      />
    );
  }

  const byId = new Map(data.achievements.map((a) => [a.id, a]));
  // What is tracked comes first, then what is closest, on one row.
  const near = own
    ? [
        ...(trackedQuery.data?.tracked ?? []),
        ...closest(
          data.achievements,
          data.achievements.map((a) => ({ achievementId: a.id, progress: a.progress, unlockedAt: a.unlockedAt })),
          rarity,
        ).map((e) => e.id),
      ]
        .filter((id, i, all) => byId.get(id)?.unlocked === false && all.indexOf(id) === i)
        .slice(0, Math.max(NEAR, trackedIds.size))
        .map((id) => byId.get(id)!)
    : [];
  const shown = own
    ? sortAchievements(
        filterAchievements(data.achievements, {
          state: view.state,
          category: view.category === 'all' ? null : view.category,
          tracked: trackedIds,
        }),
        view.sort,
        rarity,
      )
    : data.achievements;
  // A sort runs through the whole album, so it is one page; the catalog's own order keeps its chapters.
  const pages =
    view.sort === 'catalog'
      ? CATEGORY_ORDER.map((id) => ({ id: id as string, label: CATEGORY_LABELS[id] as string | null, list: shown.filter((a) => a.category === id) }))
      : [{ id: 'sorted', label: null, list: shown }];
  const open = held ? byId.get(held) : undefined;
  const page = (list: AchievementView[]) => (
    <ul className="jy-album__page">
      {list.map((a) => (
        <Space key={a.id} of={a} tracked={trackedIds.has(a.id)} onOpen={() => setHeld(a.id)} />
      ))}
    </ul>
  );

  return (
    <div className={arrival}>
      {header}
      <div className="td-today jy-album">
        <section className="jy-album__head" aria-labelledby="jy-album-title">
          <h2 className="td-run__title" id="jy-album-title">
            <Numeral className="td-count__number" text={fmt.number(data.stats.unlocked)} />
            <span className="td-count__unit">
              {td('album-of', { defaultValue: 'of {{total}} unlocked', total: fmt.number(data.stats.total) })}
            </span>
          </h2>
          <p className="t-body text-site-text-muted">
            {td('album-coins', {
              defaultValue_one: '{{formatted}} coin from them',
              defaultValue_other: '{{formatted}} coins from them',
              count: data.stats.coinsEarned,
              formatted: fmt.number(data.stats.coinsEarned),
            })}
          </p>
          {own && <CompareWithField />}
        </section>

        {near.length > 0 && view.state === 'all' && view.category === 'all' && view.sort === 'catalog' && (
          <section aria-labelledby="jy-near-title">
            <h2 className="t-heading" id="jy-near-title">
              {td('album-near', { defaultValue: 'Nearly there' })}
            </h2>
            {page(near)}
          </section>
        )}

        <div className="jy-album__pages">
          {own && (
            <AchievementFilters
              value={view}
              categories={CATEGORY_ORDER.map((id) => ({ id, label: CATEGORY_LABELS[id] }))}
              onChange={setView}
            />
          )}
          {own && shown.length === 0 && (
            <EmptyState description={tn('no-matches', { defaultValue: 'No achievements match these filters.' })} />
          )}
          {pages.map(
            ({ id, label, list }) =>
              list.length > 0 && (
                <section key={id} className="jy-album__chapter" aria-label={label ?? undefined}>
                  {label && (
                    <div className="td-block__head">
                      <h2 className="t-heading">{label}</h2>
                      <span className="t-meta">
                        {td('album-count', {
                          defaultValue: '{{done}} of {{all}}',
                          done: fmt.number(list.filter((a) => a.unlocked).length),
                          all: fmt.number(list.length),
                        })}
                      </span>
                    </div>
                  )}
                  {page(list)}
                </section>
              ),
          )}
        </div>
      </div>
      {open && (
        <StampSheet
          of={open}
          holders={rarity.get(open.id)?.pct}
          tracking={
            own && trackedQuery.data
              ? {
                  tracked: trackedIds.has(open.id),
                  busy: toggle.isPending,
                  onToggle: () => toggle.mutate({ id: open.id, tracked: trackedIds.has(open.id) }),
                }
              : null
          }
          onClose={() => setHeld(null)}
        />
      )}
    </div>
  );
}

/** One place in the album, and what belongs there. */
function Space({ of: a, tracked, onOpen }: { of: AchievementView; tracked: boolean; onOpen: () => void }) {
  const { t } = useTranslation('f-discovery');
  const { t: tn } = useTranslation('achievement-tracker');
  const fmt = useLocaleFormat();
  return (
    <li className="jy-space">
      <Stamp of={a} />
      {/* ui-handrolled-ok: the whole place in the album is the target and its name is the label; Button would box it */}
      <button type="button" className="jy-space__name" aria-haspopup="dialog" onClick={onOpen}>
        {a.name}
      </button>
      <span className="jy-space__what">{a.description}</span>
      {a.unlockedAt ? (
        <span className="jy-space__when">
          <span className="sr-only">{t('stamp-unlocked', { defaultValue: 'Unlocked' })} </span>
          {fmt.date(a.unlockedAt, { day: 'numeric', month: 'short', year: 'numeric' })}
        </span>
      ) : (
        a.target > 1 && (
          <span className="jy-space__when">
            {fmt.number(a.progress)} / {fmt.number(a.target)}
          </span>
        )
      )}
      {tracked && !a.unlocked && (
        <span className="jy-space__pin">
          <Pin aria-hidden />
          <span className="sr-only">{tn('state-tracked', { defaultValue: 'Tracked' })}</span>
        </span>
      )}
    </li>
  );
}
