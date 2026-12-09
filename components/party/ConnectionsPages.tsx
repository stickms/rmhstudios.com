import { useRefusalText } from '@/components/errors/useRefusalText';
import { lazy, Suspense, useCallback, useEffect, useState, useSyncExternalStore } from 'react';
import { useTranslation } from 'react-i18next';
import { useCopyFallback } from '@/components/ui/copy-fallback';
import { toast } from '@/lib/toast';
import { Link, useNavigate } from '@tanstack/react-router';
import { CalendarCheck, Flag, Plus, Share2, Star, Trash2 } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { Section } from '@/components/ui/rules';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { useSession } from '@/components/Providers';
import { api } from '@/lib/contract/client';
import {
  deleteConnectionGridApi,
  getConnectionGridApi,
  guessConnectionGridApi,
  listConnectionGridsApi,
  rateConnectionGridApi,
  scheduleConnectionGridApi,
} from '@/lib/party/connections.contract';
import { cn } from '@/lib/utils';
import {
  MAX_MISTAKES,
  shareText,
  type GridGroup,
  type GridPlayView,
  type GridSummary,
} from '@/lib/party/connections';
import { useArrival } from '@/components/ui/arrive';
import {
  formatListsShape,
  parseListsShape,
  readListsShape,
  rememberListsShape,
} from '@/components/party/connections-shape';
import { ConnectionsAuthorBar } from '@/components/party/ConnectionsAuthorBar';
import { ConnectionsEditor } from '@/components/party/ConnectionsEditor';
import { YourGridsLink } from '@/components/party/ConnectionsMine';
import { ConnectionsPractice, GROUP_BANDS as BAND } from '@/components/party/ConnectionsPractice';

// s12-16 member-reports: the dialog carries a zod schema, so it loads only when a member opens it.
const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

/** Grid rows before the lists load: the title and meta lines and the rating's slot, on the row's rule. */
function GridRowsSkeleton({ count }: { count: number }) {
  return (
    <div aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="flex items-center justify-between gap-3 border-b border-site-border py-3">
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-body" widths={[i % 2 ? '9rem' : '13rem']} />
            <div className="flex h-4 items-center">
              <Skeleton className="h-3 w-48 max-w-full" />
            </div>
          </div>
          <Skeleton className="h-3.5 w-8 shrink-0" />
        </div>
      ))}
    </div>
  );
}

function GridRow({ g, tag }: { g: GridSummary; tag?: string }) {
  const { t } = useTranslation('f-party');
  return (
    <Link to="/connections/u/$id" params={{ id: g.id }} className="block">
      <div className="row-hover flex items-center justify-between gap-3 border-b border-site-border py-3">
        <div className="min-w-0">
          <p className="truncate font-semibold text-site-text" dir="auto">
            {g.title}
          </p>
          <p className="text-xs text-site-text-muted">
            {t('grid-meta', {
              defaultValue: 'by {{author}} · {{plays}} plays · {{solve}} solved',
              author: g.author?.name ?? g.author?.handle ?? '?',
              plays: g.plays,
              solve: g.solveRate == null ? '-' : `${g.solveRate}%`,
            })}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-2 text-sm text-site-text-muted">
          {tag ? <span className="text-xs font-semibold text-site-accent">{tag}</span> : null}
          {g.rating != null ? (
            <span className="flex items-center gap-1">
              <Star className="size-3.5" aria-hidden />
              {g.rating}
            </span>
          ) : null}
        </div>
      </div>
    </Link>
  );
}

const subscribeNever = () => () => undefined;

/**
 * The Connections section of `/daily`: today's pick, the top-rated and the
 * newest member-made grids. It was the `/connections` index page until the
 * 2026-11-19 consolidation; making and playing a grid are still their own pages.
 */
export function ConnectionsSection() {
  const { t } = useTranslation('f-party');
  const [data, setData] = useState<{
    daily: GridSummary | null;
    top: GridSummary[];
    recent: GridSummary[];
  } | null>(null);
  const listArrival = useArrival(data !== null);
  const shape = parseListsShape(useSyncExternalStore(subscribeNever, readListsShape, () => null));
  useEffect(() => {
    api(listConnectionGridsApi, { retries: 0 })
      .then((next) => {
        rememberListsShape(formatListsShape(next));
        setData(next);
      })
      .catch(() => toast.error(t('load-failed-grids', { defaultValue: 'Could not load grids.' })));
  }, [t]);

  const list = (title: string, items: GridSummary[]) =>
    items.length ? (
      <section className="space-y-3">
        <h2 className="site-section-label">{title}</h2>
        {items.map((g) => (
          <GridRow key={g.id} g={g} />
        ))}
      </section>
    ) : null;

  return (
    <div className="space-y-[var(--site-section-gap)] pb-12">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <p className="t-body text-site-text-muted">
          {t('conn-desc', {
            defaultValue:
              'Sort sixteen items into four hidden groups. Members make the grids; the best become the daily.',
          })}
        </p>
        <div className="flex items-center gap-2">
          <YourGridsLink />
          <Button asChild variant="default" size="sm">
            <Link to="/connections/new">
              <Plus aria-hidden />
              {t('make-grid', { defaultValue: 'Make a grid' })}
            </Link>
          </Button>
        </div>
      </div>
      <div className={cn('space-y-[var(--site-section-gap)]', listArrival)}>
        {!data ? (
          // Today's grid, then the two lists, each under its heading with ruled rows in the row's shape. (A spinner
          // used to stand in for the headings too.)
          // Only the shape this device last saw (connections-shape.ts): nothing on a first visit or where the lists were
          // empty, so a placeholder never gives way to nothing and pulls the page up.
          <div aria-busy="true" className="space-y-[var(--site-section-gap)]">
            <p role="status" className="sr-only">
              {t('grids-loading', { defaultValue: 'Loading grids…' })}
            </p>
            {shape?.daily ? (
              <section className="space-y-3">
                <h2 className="site-section-label flex items-center gap-2">
                  <CalendarCheck className="size-4 text-site-accent" aria-hidden />
                  {t('todays-grid', { defaultValue: 'Today’s grid' })}
                </h2>
                <GridRowsSkeleton count={1} />
              </section>
            ) : null}
            {shape?.top ? (
              <section className="space-y-3">
                <h2 className="site-section-label">{t('top-rated', { defaultValue: 'Top rated' })}</h2>
                <GridRowsSkeleton count={shape.top} />
              </section>
            ) : null}
            {shape?.recent ? (
              <section className="space-y-3">
                <h2 className="site-section-label">{t('newest', { defaultValue: 'Newest' })}</h2>
                <GridRowsSkeleton count={shape.recent} />
              </section>
            ) : null}
          </div>
        ) : (
          <>
            {data.daily ? (
              <section className="space-y-3">
                <h2 className="site-section-label flex items-center gap-2">
                  <CalendarCheck className="size-4 text-site-accent" aria-hidden />
                  {t('todays-grid', { defaultValue: 'Today’s grid' })}
                </h2>
                <GridRow g={data.daily} tag={t('daily', { defaultValue: 'Daily' })} />
              </section>
            ) : null}
            {list(t('top-rated', { defaultValue: 'Top rated' }), data.top)}
            {list(t('newest', { defaultValue: 'Newest' }), data.recent)}
            {!data.recent.length ? (
              <EmptyState
                description={t('no-grids', { defaultValue: 'No grids yet. Make the first one.' })}
              />
            ) : null}
          </>
        )}
      </div>
    </div>
  );
}

export function ConnectionsNew() {
  const { t } = useTranslation('f-party');
  const session = useSession();

  if (!session.data?.user) {
    return (
      <PageLayout title={t('make-grid', { defaultValue: 'Make a grid' })}>
        <SignedOutPrompt
          callbackURL="/connections/new"
          title={t('grid-sign-in', { defaultValue: 'Sign in to make a grid.' })}
        />
      </PageLayout>
    );
  }

  return (
    <PageLayout
      title={t('make-grid', { defaultValue: 'Make a grid' })}
      backTo="/daily?tab=connections"
      description={t('make-desc', {
        defaultValue:
          'Four groups, four items each, sixteen different items. Each group needs a label.',
      })}
    >
      <ConnectionsEditor draft />
    </PageLayout>
  );
}

export function ConnectionsPlay({ id }: { id: string }) {
  const { t } = useTranslation('f-party');
  const [reporting, setReporting] = useState(false);
  const refusalText = useRefusalText();
  const session = useSession();
  const signedIn = !!session.data?.user;
  const isAdmin = !!(session.data?.user as { isAdmin?: boolean } | undefined)?.isAdmin;
  const confirm = useConfirm();
  const showCopy = useCopyFallback();
  const navigate = useNavigate();
  const [grid, setGrid] = useState<GridPlayView | null>(null);
  const [missing, setMissing] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
  const [date, setDate] = useState('');
  const [mode, setMode] = useState<'view' | 'edit' | 'try'>('view');
  const gridArrival = useArrival(missing || grid !== null);

  const load = useCallback(async () => {
    try {
      const res = await api(getConnectionGridApi, { params: { id }, retries: 0 });
      setGrid(res.grid);
    } catch {
      setMissing(true);
    }
  }, [id]);
  useEffect(() => {
    void load();
  }, [load, signedIn]);

  if (missing) {
    return (
      <PageLayout title={t('conn-title', { defaultValue: 'Connections grids' })}>
        <EmptyState
          className={gridArrival}
          description={t('grid-missing', { defaultValue: 'That grid does not exist.' })}
        />
      </PageLayout>
    );
  }
  if (!grid) {
    // The grid's own page before it loads: the header's title and byline lines are held (a no-break space each, so
    // the header keeps its height and nothing below moves when the grid's title lands, where it used to swap in from
    // "Connections grids"), then the 4 x 4 board.
    return (
      <PageLayout title={'\u00a0'} description={'\u00a0'} backTo="/daily?tab=connections">
        <div className="max-w-2xl space-y-[var(--site-section-gap)] pb-12" aria-busy="true">
          <p role="status" className="sr-only">
            {t('grid-loading', { defaultValue: 'Loading the grid…' })}
          </p>
          <div aria-hidden className="grid grid-cols-4 gap-2">
            {Array.from({ length: 16 }, (_, i) => (
              <Skeleton key={i} className="min-h-14 rounded-site" />
            ))}
          </div>
        </div>
      </PageLayout>
    );
  }

  // The author's own views of the grid: the form (until it is played) and the client-only practice mode.
  if (grid.isAuthor && grid.solution && mode !== 'view') {
    return (
      <PageLayout title={grid.title} backTo="/connections/mine">
        {mode === 'edit' ? (
          <ConnectionsEditor
            gridId={grid.id}
            draft={grid.draft}
            initial={{ title: grid.title, groups: grid.solution }}
            onCancel={() => setMode('view')}
            onSaved={() => {
              setMode('view');
              void load();
            }}
          />
        ) : (
          <ConnectionsPractice seed={grid.id} groups={grid.solution} onExit={() => setMode('view')} />
        )}
      </PageLayout>
    );
  }

  const done = grid.status !== 'active';
  const solvedItems = new Set(grid.found.flatMap((f) => f.items));
  const remaining = grid.items.filter((i) => !solvedItems.has(i));
  const canPlay = signedIn && !grid.isAuthor && !done;

  async function guess() {
    let r: { correct: boolean; oneAway: boolean };
    try {
      r = await api(guessConnectionGridApi, { params: { id }, body: { items: picked } });
    } catch (err) {
      toast.error(refusalText.maybe(err) ?? t('guess-failed', { defaultValue: 'Could not check that guess.' }));
      return;
    }
    setMsg(
      r.correct
        ? null
        : r.oneAway
          ? t('one-away', { defaultValue: 'One away!' })
          : t('not-a-group', { defaultValue: 'Not a group.' }),
    );
    setPicked([]);
    await load();
  }

  async function rate(n: number) {
    try {
      await api(rateConnectionGridApi, { params: { id }, body: { rating: n } });
    } catch {
      return;
    }
    toast.success(t('rated', { defaultValue: 'Thanks for rating.' }));
    await load();
  }

  async function schedule(d: string | null) {
    try {
      await api(scheduleConnectionGridApi, { params: { id }, body: { date: d } });
    } catch {
      toast.error(t('schedule-failed', { defaultValue: 'Could not schedule (past date?).' }));
      return;
    }
    toast.success(
      d
        ? t('scheduled', { defaultValue: 'Scheduled as the daily for {{d}}.', d })
        : t('unscheduled', { defaultValue: 'Daily cleared.' }),
    );
    await load();
  }

  async function remove() {
    if (
      !(await confirm({
        title: t('delete-grid', { defaultValue: 'Delete this grid?' }),
        danger: true,
      }))
    )
      return;
    try {
      await api(deleteConnectionGridApi, { params: { id } });
    } catch {
      return;
    }
    void navigate({ to: '/daily', search: { tab: 'connections' } });
  }

  async function share() {
    const text = shareText(grid!.title, grid!, window.location.href);
    try {
      await navigator.clipboard.writeText(text);
      toast.success(t('copied', { defaultValue: 'Result copied' }));
    } catch {
      showCopy({ title: t('copy-result', { defaultValue: 'Copy your result:' }), text });
    }
  }

  const toggle = (item: string) =>
    setPicked((p) =>
      p.includes(item) ? p.filter((x) => x !== item) : p.length < 4 ? [...p, item] : p,
    );
  const revealRest: GridGroup[] =
    done && grid.solution
      ? grid.solution.filter((g) => !grid.found.some((f) => f.label === g.label))
      : [];
  // A draft is not played: its author sees the groups as they have them so far.
  const draftGroups: GridGroup[] = grid.draft && grid.solution ? grid.solution : [];

  return (
    <PageLayout
      title={grid.title}
      backTo="/daily?tab=connections"
      description={t('by-author', {
        defaultValue: 'By {{author}}',
        author: grid.author?.name ?? grid.author?.handle ?? '?',
      })}
    >
      <div
        className={cn(
          'max-w-2xl space-y-[var(--site-section-gap)] pb-12',
          gridArrival,
        )}
      >
        {grid.dailyDate ? (
          <p className="text-sm font-semibold text-site-accent">
            {t('daily-on', { defaultValue: 'Daily grid for {{d}}', d: grid.dailyDate })}
          </p>
        ) : null}
        <div className="space-y-2">
          {grid.found.map((f) => (
            <div
              key={f.index}
              className={cn('rounded-site px-4 py-3 text-center', BAND[f.index % 4])}
            >
              <p className="text-xs font-semibold text-site-text" dir="auto">
                {f.label}
              </p>
              <p className="text-sm text-site-text" dir="auto">
                {f.items.join(', ')}
              </p>
            </div>
          ))}
          {draftGroups.map((g, i) => (
            <div key={i} className={cn('rounded-site px-4 py-3 text-center', BAND[i % 4])}>
              <p className="text-xs font-semibold text-site-text" dir="auto">
                {g.label}
              </p>
              <p className="text-sm text-site-text" dir="auto">
                {g.items.filter(Boolean).join(', ')}
              </p>
            </div>
          ))}
          {revealRest.map((g, i) => (
            <div
              key={g.label}
              className={cn(
                'rounded-site px-4 py-3 text-center opacity-70',
                BAND[(grid.found.length + i) % 4],
              )}
            >
              <p className="text-xs font-semibold text-site-text" dir="auto">
                {g.label}
              </p>
              <p className="text-sm text-site-text" dir="auto">
                {g.items.join(', ')}
              </p>
            </div>
          ))}
        </div>

        {!done && !grid.draft ? (
          <div className="grid grid-cols-4 gap-2">
            {remaining.map((item) => (
              <button
                key={item}
                type="button"
                disabled={!canPlay}
                aria-pressed={picked.includes(item)}
                onClick={() => toggle(item)}
                className={cn(
'min-h-14 break-words rounded-site px-2 py-2 text-xs font-semibold text-site-text transition-colors disabled:opacity-60 sm:text-sm',
                  picked.includes(item) && 'bg-site-accent text-site-accent-fg',
                )}
              >
                {item}
              </button>
            ))}
          </div>
        ) : null}

        {canPlay ? (
          <div className="space-y-2">
            <p className="text-center text-sm text-site-text-muted" aria-live="polite">
              {t('mistakes-left', {
                defaultValue: 'Mistakes left: {{n}}',
                n: MAX_MISTAKES - grid.mistakes,
              })}
              {msg ? ` · ${msg}` : ''}
            </p>
            <div className="flex justify-center gap-2">
              <Button variant="default" disabled={!picked.length} onClick={() => setPicked([])}>
                {t('deselect', { defaultValue: 'Deselect' })}
              </Button>
              <Button variant="default" disabled={picked.length !== 4} onClick={() => void guess()}>
                {t('submit-guess', { defaultValue: 'Submit' })}
              </Button>
            </div>
          </div>
        ) : null}
        {!signedIn ? (
          <p className="text-center text-sm text-site-text-muted">
            {t('play-sign-in', { defaultValue: 'Sign in to play this grid.' })}
          </p>
        ) : null}
        {grid.isAuthor && !grid.draft ? (
          <p className="text-center text-sm text-site-text-muted">
            {t('your-grid', {
              defaultValue: 'Your grid: {{plays}} plays, {{solve}} solved.',
              plays: grid.plays,
              solve: grid.solveRate == null ? '-' : `${grid.solveRate}%`,
            })}
          </p>
        ) : null}

        {done ? (
          <Section className="space-y-3 pt-4 text-center">
            <p className="font-semibold text-site-text">
              {grid.status === 'solved'
                ? t('solved', { defaultValue: 'Solved!' })
                : t('failed', { defaultValue: 'Out of mistakes.' })}
            </p>
            <div
              className="flex flex-wrap items-center justify-center gap-2"
              role="group"
              aria-label={t('rate', { defaultValue: 'Rate this grid' })}
            >
              {[1, 2, 3, 4, 5].map((n) => (
                <Button
                  key={n}
                  size="icon-sm"
                  variant={(grid.myRating ?? 0) >= n ? 'default' : 'default'}
                  onClick={() => void rate(n)}
                  aria-label={t('stars', { count: Number(n), defaultValue_one: '{{n}} star', defaultValue: '{{n}} stars', n })}
                >
                  <Star aria-hidden />
                </Button>
              ))}
              <Button size="sm" variant="default" onClick={() => void share()}>
                <Share2 aria-hidden />
                {t('share', { defaultValue: 'Share' })}
              </Button>
            </div>
          </Section>
        ) : null}

        {grid.rating != null ? (
          <p className="text-center text-xs text-site-text-muted">
            {t('stats-line', {
              count: Number(grid.ratingCount), defaultValue_one: '{{rating}} stars from {{n}} rating · {{plays}} plays', defaultValue: '{{rating}} stars from {{n}} ratings · {{plays}} plays',
              rating: grid.rating,
              n: grid.ratingCount,
              plays: grid.plays,
            })}
          </p>
        ) : null}

        {isAdmin ? (
          <Section className="flex flex-wrap items-center gap-2 py-3">
            <Input
              type="date"
              className="w-auto"
              value={date}
              onChange={(e) => setDate(e.target.value)}
              aria-label={t('daily-date', { defaultValue: 'Daily date (UTC)' })}
            />
            <Button size="sm" variant="default" disabled={!date} onClick={() => void schedule(date)}>
              {t('schedule-daily', { defaultValue: 'Schedule as daily' })}
            </Button>
            {grid.dailyDate ? (
              <Button size="sm" variant="default" onClick={() => void schedule(null)}>
                {t('clear-daily', { defaultValue: 'Clear daily' })}
              </Button>
            ) : null}
          </Section>
        ) : null}
        {grid.isAuthor ? (
          <ConnectionsAuthorBar
            grid={grid}
            onEdit={() => setMode('edit')}
            onTry={() => setMode('try')}
            onChanged={() => void load()}
          />
        ) : null}
        {grid.isAuthor || isAdmin ? (
          <div className="text-center">
            <Button size="sm" variant="ghost" onClick={() => void remove()}>
              <Trash2 aria-hidden />
              {t('delete', { defaultValue: 'Delete' })}
            </Button>
          </div>
        ) : null}
        {signedIn && !grid.isAuthor && !grid.draft ? (
          <div className="text-center">
            <Button size="sm" variant="ghost" onClick={() => setReporting(true)}>
              <Flag aria-hidden />
              {t('report-grid', { ns: 'member-reports', defaultValue: 'Report this grid' })}
            </Button>
          </div>
        ) : null}
        {reporting ? (
          <Suspense fallback={null}>
            <ReportDialog open onOpenChange={setReporting} entityType="connections-grid" entityId={id} />
          </Suspense>
        ) : null}
      </div>
    </PageLayout>
  );
}
