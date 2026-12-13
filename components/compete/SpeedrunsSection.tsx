/**
 * The Speedruns section of `/compete` — replay-verified speedrun boards (design
 * K1). It was the `/speedruns` page until the 2026-11-19 consolidation.
 *
 * Three selections drive the page: game → category → game version. The version
 * selector defaults to `all`, which shows every version's board LABELLED rather
 * than merged, because a run set before a game update was set in a different
 * game (see `lib/speedrun/versions.ts`).
 *
 * Strings live in the `c-tournaments` catalog under a `speedrun-` prefix rather
 * than in a new `c-speedrun` namespace. A namespace that is not listed in
 * `NAMESPACES` (`lib/i18n/config.ts`) is never loaded — the UI silently serves
 * every `defaultValue` in every language and nothing reports it — and this
 * change does not own that file. `c-tournaments` is the competitive-play
 * catalog, so the keys are at home there; the prefix keeps them from colliding
 * with the tournament keys already in it (`title`, `description`, `game`, …),
 * which would otherwise render tournament copy on this page, because a
 * `defaultValue` is only consulted when the key is MISSING.
 */

import { useCallback, useEffect, useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Timer } from 'lucide-react';
import { Tabs } from '@/components/ui/tabs';
import { Select } from '@/components/ui/select';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useSession } from '@/components/Providers';
import { SpeedrunBoard, SpeedrunQueue } from '@/components/speedrun/SpeedrunBoard';
import { SubmitRunPanel } from '@/components/speedrun/SubmitRunPanel';
import { TierNote } from '@/components/speedrun/VerificationBadge';
import { versionsOf } from '@/lib/speedrun/versions';
import { api, apiQuery } from '@/lib/contract/client';
import {
  getSpeedrunLeaderboardApi,
  listMySpeedrunRunsApi,
  listSpeedrunCategoriesApi,
  upsertSpeedrunCategoryApi,
} from '@/lib/speedrun/speedrun.contract';
// Titles for the games that can record a replay. A board can only exist for one
// of those, so this map covers every option the picker can show; the id is the
// fallback rather than a second hardcoded list that would drift from the first.
import { REPLAY_GAME_TITLES } from '@/lib/game/replay-meta';
import {
  ALL_VERSIONS,
  type SpeedrunCategoryView,
  type SpeedrunEntryView,
  type SpeedrunMetric,
} from '@/lib/speedrun/types';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

interface BoardResponse {
  categories: SpeedrunCategoryView[];
  metric: SpeedrunMetric;
  entries: SpeedrunEntryView[];
}

export function SpeedrunsSection() {
  const { t } = useTranslation('c-tournaments');
  const { data: session } = useSession();
  const viewer = session?.user ?? null;
  const isAdmin = Boolean((viewer as { isAdmin?: boolean } | null)?.isAdmin);

  const [categories, setCategories] = useState<SpeedrunCategoryView[]>([]);
  const [loadingCategories, setLoadingCategories] = useState(true);
  const [game, setGame] = useState<string | null>(null);
  const [slug, setSlug] = useState<string | null>(null);
  const [version, setVersion] = useState<string>(ALL_VERSIONS);
  const [board, setBoard] = useState<BoardResponse | null>(null);
  const [loadingBoard, setLoadingBoard] = useState(false);
  const [seeding, setSeeding] = useState(false);
  const arrival = useArrival(!loadingCategories);
  const boardArrival = useArrival(!(loadingBoard || !board));

  const loadCategories = useCallback(async () => {
    setLoadingCategories(true);
    try {
      const data = await api(listSpeedrunCategoriesApi, { retries: 0 });
      setCategories(data.categories ?? []);
    } catch {
      setCategories([]);
    } finally {
      setLoadingCategories(false);
    }
  }, []);

  useEffect(() => {
    void loadCategories();
  }, [loadCategories]);

  const games = useMemo(() => [...new Set(categories.map((c) => c.game))].sort(), [categories]);

  // One tab per category slug of the selected game. Several versions of the same
  // slug are ONE tab — the version picker below chooses between their boards.
  const slugs = useMemo(() => {
    const forGame = categories.filter((c) => c.game === game);
    const seen = new Map<string, SpeedrunCategoryView>();
    for (const category of forGame) if (!seen.has(category.slug)) seen.set(category.slug, category);
    return [...seen.values()];
  }, [categories, game]);

  useEffect(() => {
    if (!game && games.length > 0) setGame(games[0]);
  }, [game, games]);

  useEffect(() => {
    if (slugs.length === 0) {
      setSlug(null);
      return;
    }
    if (!slug || !slugs.some((c) => c.slug === slug)) setSlug(slugs[0].slug);
  }, [slugs, slug]);

  // The reason of a verdict is the runner's own: read from their own runs, never from the public board.
  const myRuns = useQuery({ ...apiQuery(listMySpeedrunRunsApi), enabled: Boolean(viewer) });
  const ownReasons = useMemo(() => {
    const out: Record<string, string> = {};
    for (const run of myRuns.data?.runs ?? []) if (run.rejectReason) out[run.id] = run.rejectReason;
    return out;
  }, [myRuns.data]);
  // The public board carries verified runs only; what is still queued or was refused is the viewer's own, read from
  // their own runs and narrowed to the board on screen.
  const myQueued = useMemo(() => {
    const ids = new Set((board?.categories ?? []).map((c) => c.id));
    return (myRuns.data?.runs ?? []).filter((run) => ids.has(run.categoryId));
  }, [board, myRuns.data]);

  const loadBoard = useCallback(async () => {
    if (!game || !slug) return;
    setLoadingBoard(true);
    try {
      // `limit` is the route's own default (50), spelled out because the contract's
      // query type is the schema's output.
      setBoard(
        await api(getSpeedrunLeaderboardApi, {
          query: { game, slug, version, limit: 50 },
          retries: 0,
        }),
      );
    } catch {
      setBoard(null);
    } finally {
      setLoadingBoard(false);
    }
  }, [game, slug, version]);

  useEffect(() => {
    void loadBoard();
  }, [loadBoard]);

  const selected = board?.categories[0] ?? slugs.find((c) => c.slug === slug) ?? null;
  const openVersions = useMemo(
    () => versionsOf(categories.filter((c) => c.game === game && c.slug === slug)),
    [categories, game, slug],
  );

  async function seedDefaults() {
    setSeeding(true);
    try {
      await api(upsertSpeedrunCategoryApi, { body: { seed: true } });
      toast.success(t('speedrun-seed-done', { defaultValue: 'Starter boards opened' }));
      await loadCategories();
    } catch {
      toast.error(t('speedrun-seed-failed', { defaultValue: 'Could not open the starter boards' }));
    } finally {
      setSeeding(false);
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <p className="t-body text-site-text-muted">
        {t('speedrun-description', {
          defaultValue:
            'Every run points at a replay, and the replay is re-simulated from its own inputs — so a record is proved, not vouched for.',
        })}
      </p>
      {loadingCategories ? (
        // The board's own frame: the two pickers (inert until there is something to pick), the category heading, then
        // the board's rows. The spinners that stood here hid the pickers and the heading, twice over.
        <div
          className="flex flex-col gap-4"
          role="status"
          aria-label={t('speedrun-loading', { defaultValue: 'Loading the speedrun boards…' })}
        >
          <div className="flex flex-wrap items-center gap-3">
            <Select
              value=""
              disabled
              aria-label={t('speedrun-game-label', { defaultValue: 'Game' })}
              containerClassName="min-w-40"
            >
              <option value="">{t('speedrun-game-label', { defaultValue: 'Game' })}</option>
            </Select>
            <Select
              value={ALL_VERSIONS}
              disabled
              aria-label={t('speedrun-version-label', { defaultValue: 'Game version' })}
              containerClassName="min-w-40"
            >
              <option value={ALL_VERSIONS}>
                {t('speedrun-all-versions', { defaultValue: 'All versions (labelled)' })}
              </option>
            </Select>
          </div>
          <div className="flex flex-col gap-2 border-b border-site-border py-4" aria-hidden>
            <SkeletonText lineClassName="text-lg" widths={['30%']} />
            <SkeletonText lineClassName="text-sm" lines={2} widths={['92%', '60%']} />
          </div>
          <SpeedrunBoardPending />
        </div>
      ) : categories.length === 0 ? (
        <EmptyState
          className={arrival}
          icon={Timer}
          title={t('speedrun-no-boards-title', { defaultValue: 'No boards are open yet' })}
          description={t('speedrun-no-boards-body', {
            defaultValue: 'A speedrun board is a category on one game version. An admin opens the first ones.',
          })}
          action={
            isAdmin ? (
              <Button onClick={seedDefaults} loading={seeding}>
                {t('speedrun-seed-action', { defaultValue: 'Open the starter boards' })}
              </Button>
            ) : null
          }
        />
      ) : (
        <div className={cn('flex flex-col gap-4', arrival)}>
          <div className="flex flex-wrap items-center gap-3">
            <Select
              value={game ?? ''}
              onChange={(event) => setGame(event.target.value)}
              aria-label={t('speedrun-game-label', { defaultValue: 'Game' })}
              containerClassName="min-w-40"
            >
              {games.map((id) => (
                <option key={id} value={id}>
                  {REPLAY_GAME_TITLES[id] ?? id}
                </option>
              ))}
            </Select>

            <Select
              value={version}
              onChange={(event) => setVersion(event.target.value)}
              aria-label={t('speedrun-version-label', { defaultValue: 'Game version' })}
              containerClassName="min-w-40"
            >
              <option value={ALL_VERSIONS}>
                {t('speedrun-all-versions', { defaultValue: 'All versions (labelled)' })}
              </option>
              {openVersions.map((v) => (
                <option key={v} value={v}>
                  {v}
                </option>
              ))}
            </Select>
          </div>

          {slugs.length > 1 && (
            <Tabs
              aria-label={t('speedrun-category-label', { defaultValue: 'Category' })}
              value={slug ?? ''}
              onChange={setSlug}
              tabs={slugs.map((c) => ({ id: c.slug, label: c.name }))}
            />
          )}

          {selected && (
            <div className="flex flex-col gap-2 border-b border-site-border py-4">
              <div className="flex flex-col gap-2">
                <h2 className="text-lg font-medium text-site-text">{selected.name}</h2>
                <p className="text-sm text-site-text-muted">{selected.rules}</p>
                <TierNote tier={selected.tier} />
              </div>
            </div>
          )}

          {loadingBoard || !board ? (
            <div role="status" aria-label={t('speedrun-board-loading', { defaultValue: 'Loading the board…' })}>
              <SpeedrunBoardPending />
            </div>
          ) : (
            <div className={cn('flex flex-col gap-4', boardArrival)}>
              <SpeedrunBoard
                entries={board.entries}
                metric={board.metric}
                tier={selected?.tier ?? 'manual'}
                version={version}
                viewerId={viewer?.id ?? null}
              />
              <SpeedrunQueue entries={myQueued} tier={selected?.tier ?? 'manual'} ownReasons={ownReasons} />
            </div>
          )}

          {viewer && game && slug && (
            <SubmitRunPanel
              game={game}
              slug={slug}
              openVersions={openVersions}
              onSubmitted={() => {
                void loadBoard();
                void myRuns.refetch();
              }}
            />
          )}
        </div>
      )}
    </div>
  );
}

/** The board's rows still on their way (`SpeedrunBoard`: rank, a 28px runner avatar and name, time, badge, replay). */
function SpeedrunBoardPending() {
  return (
    <div className="flex flex-col gap-2" aria-hidden>
      <div className="flex h-5 items-center">
        <Skeleton className="h-3.5 w-28" />
      </div>
      <ol className="flex flex-col gap-2">
        {Array.from({ length: 5 }, (_, i) => (
          <li key={i} className="px-3 py-3">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
              <span className="flex w-7 shrink-0 justify-center">
                <Skeleton className="h-3.5 w-4" />
              </span>
              <span className="flex min-w-0 flex-1 items-center gap-2">
                <Skeleton className="size-7 shrink-0 rounded-full" />
                <Skeleton className="h-3.5" style={{ inlineSize: i % 2 ? '40%' : '28%' }} />
              </span>
              <span className="ms-auto flex items-center gap-3">
                <Skeleton className="h-3.5 w-16" />
                <Skeleton className="h-5 w-16" />
                <span className="size-11" />
              </span>
            </div>
          </li>
        ))}
      </ol>
    </div>
  );
}
