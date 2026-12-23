import { useId, useMemo, useState, type CSSProperties, type ReactNode } from 'react';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { MonitorSmartphone } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { ReportDialog } from '@/components/moderation/ReportDialog';
import { useSession } from '@/components/Providers';
import { ToolboxSidebarTabs } from '@/components/toolbox/ToolboxSidebarTabs';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { toolCopy } from '@/components/toolbox/tool-copy';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { SearchField } from '@/components/ui/search-field';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs } from '@/components/ui/tabs';
import { api, apiQuery } from '@/lib/contract/client';
import { formatRelativeTime } from '@/lib/i18n/relative-time';
import { cn } from '@/lib/utils';
import { faceOf } from '@/lib/toolbox/bingo';
import { bingoSetsApi, publicBingoSetsApi, type BingoSetRow } from '@/lib/toolbox/bingo-sets.contract';
import { setName, visibilityLabels } from './bingo-labels';
import type { DeviceSet } from './bingo-library';
import { bingoTemplates, templateSetup } from './bingo-templates';
import { BingoSection } from './BingoSection';
import { BingoSetMenu } from './BingoSetMenu';
import { BingoShareDialog } from './BingoShareDialog';
import { BingoThumb, BingoTile } from './BingoTile';
import { useDeviceSets, useOldLinks } from './use-device-sets';
import { useSetActions } from './use-set-actions';

type HomeTab = 'mine' | 'shared' | 'public';
/** Past this many a list gets a search. */
const SEARCH_FROM = 9;

const deal = (i: number) => ({ '--deal': i }) as CSSProperties;

function Grid({ children }: { children: ReactNode }) {
  return <ul className="bingo-grid">{children}</ul>;
}

function GridSkeleton() {
  return (
    <div aria-busy="true" className="bingo-grid">
      {Array.from({ length: 4 }, (_, i) => (
        <div key={i} aria-hidden className="flex flex-col gap-2">
          <Skeleton className="aspect-square w-full" />
          <Skeleton className="h-10 w-3/4" />
        </div>
      ))}
    </div>
  );
}

/** Six ways to start. Pressing one makes the set and opens it. */
function StartRow({ onStart }: { onStart: ReturnType<typeof useSetActions>['create'] }) {
  const { t } = useTranslation('toolbox');
  const [busy, setBusy] = useState<string | null>(null);
  const templates = useMemo(() => bingoTemplates(t), [t]);
  return (
    <BingoSection bare title={t('bingo-new', { defaultValue: 'Start a new set' })}>
      <ul className="bingo-grid" data-start>
        {templates.map((template, i) => {
          const setup = templateSetup(template);
          return (
            <li key={template.id} style={deal(i)}>
              <Button
                variant="ghost"
                data-affordance="none"
                className="bingo-start"
                disabled={busy !== null}
                aria-busy={busy === template.id || undefined}
                onClick={async () => {
                  setBusy(template.id);
                  await onStart(setup);
                  setBusy(null);
                }}
              >
                <BingoThumb face={faceOf(setup)} blank={template.id === 'blank'} />
                <span className="truncate">
                  <bdi>{template.label}</bdi>
                </span>
              </Button>
            </li>
          );
        })}
      </ul>
    </BingoSection>
  );
}

/** Where a set stands and when it last changed, under its name. */
function RowMeta({ row }: { row: BingoSetRow }) {
  const { t, i18n } = useTranslation('toolbox');
  const { icon: Icon, label } = visibilityLabels(t)[row.visibility];
  return (
    <>
      {row.owner ? (
        <bdi className="truncate">{row.owner.name}</bdi>
      ) : (
        <span className="inline-flex shrink-0 items-center gap-1">
          <Icon aria-hidden className="size-3.5" />
          {label}
        </span>
      )}
      <span aria-hidden>·</span>
      <RelativeTime
        date={row.updatedAt}
        format={(at, now) => formatRelativeTime(at, i18n.language, now)}
        className="shrink-0"
      />
    </>
  );
}

/** /tools/bingo: start a set, or open one. */
export function BingoHome() {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const actions = useSetActions();
  const idBase = useId();
  const copy = toolCopy(t, 'bingo');
  const [tab, setTab] = useState<HomeTab>('mine');
  const [search, setSearch] = useState('');
  const { sets: device, reread } = useDeviceSets();
  const [sharing, setSharing] = useState<BingoSetRow | null>(null);
  const [reporting, setReporting] = useState<string | null>(null);
  const badLink = useOldLinks();

  const account = useQuery({ ...apiQuery(bingoSetsApi), enabled: Boolean(session), staleTime: 0 });
  const listed = useInfiniteQuery({
    queryKey: [publicBingoSetsApi.path, session?.user.id ?? null],
    queryFn: ({ pageParam, signal }) => api(publicBingoSetsApi, { query: { cursor: pageParam }, signal }),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) => page.next ?? undefined,
    enabled: tab === 'public',
  });

  const waiting = tab === 'public' ? listed.isPending : device === null || Boolean(session && account.isPending);
  const arrival = useArrival(!waiting);

  const rows = account.data?.sets ?? [];
  const mine = rows.filter((row) => row.role === 'owner');
  const shared = rows.filter((row) => row.role !== 'owner');
  const here = device ?? [];
  const matches = (title: string) => setName(t, title).toLowerCase().includes(search.trim().toLowerCase());
  const total = tab === 'mine' ? mine.length + here.length : tab === 'shared' ? shared.length : 0;
  const searching = total >= SEARCH_FROM;

  const tileOf = (row: BingoSetRow, i: number) => (
    <BingoTileRow
      key={row.id}
      row={row}
      order={i}
      onShare={row.role === 'owner' ? () => setSharing(row) : undefined}
      onReport={row.role !== 'owner' && session ? () => setReporting(row.id) : undefined}
      listed={tab === 'public'}
      actions={actions}
    />
  );
  const deviceTiles = here
    .filter((set) => !searching || matches(set.setup.title))
    .map((set, i) => <DeviceTile key={set.id} set={set} order={i} actions={actions} onGone={reread} />);
  const none = (
    <p className="t-body text-site-text-muted">{t('bingo-search-none', { defaultValue: 'No set has that name.' })}</p>
  );
  const failed = (retry: () => unknown) => (
    <div className="flex flex-col items-start gap-3">
      <FieldError>{t('bingo-list-failed', { defaultValue: 'The sets could not be loaded.' })}</FieldError>
      <Button variant="default" onClick={() => void retry()}>
        {t('bingo-retry', { defaultValue: 'Try again' })}
      </Button>
    </div>
  );

  const panel = () => {
    if (waiting) return <GridSkeleton />;
    if (tab === 'public') {
      if (listed.isError) return failed(listed.refetch);
      const sets = (listed.data?.pages ?? []).flatMap((page) => page.sets);
      if (sets.length === 0)
        return (
          <EmptyState
            title={t('bingo-public-empty', { defaultValue: 'No public sets yet' })}
            description={t('bingo-public-empty-body', {
              defaultValue: 'Open one of your sets, press Share and choose Public to put it here.',
            })}
          />
        );
      return (
        <>
          <Grid>{sets.map(tileOf)}</Grid>
          {listed.hasNextPage && (
            <div>
              <Button variant="default" loading={listed.isFetchingNextPage} onClick={() => void listed.fetchNextPage()}>
                {t('bingo-more', { defaultValue: 'Show more' })}
              </Button>
            </div>
          )}
        </>
      );
    }
    if (session && account.isError) return failed(account.refetch);
    if (tab === 'shared') {
      const found = searching ? shared.filter((row) => matches(row.title)) : shared;
      if (shared.length === 0)
        return (
          <EmptyState
            title={t('bingo-shared-empty', { defaultValue: 'Nothing shared with you' })}
            description={t('bingo-shared-empty-body', {
              defaultValue: 'When someone invites you to a set, it appears here.',
            })}
          />
        );
      return found.length ? <Grid>{found.map(tileOf)}</Grid> : none;
    }
    const found = searching ? mine.filter((row) => matches(row.title)) : mine;
    if (total === 0)
      return (
        <EmptyState
          title={t('bingo-mine-empty', { defaultValue: 'No sets yet' })}
          description={t('bingo-mine-empty-body', { defaultValue: 'Pick a card above to start one.' })}
        />
      );
    if (found.length + deviceTiles.length === 0) return none;
    return (
      <Grid>
        {deviceTiles}
        {found.map((row, i) => tileOf(row, i + deviceTiles.length))}
      </Grid>
    );
  };

  return (
    <PageLayout
      title={copy.name}
      description={copy.description}
      backTo="/tools"
      backLabel={t('back-to-toolbox', { defaultValue: 'Toolbox' })}
    >
      <ToolboxSidebarTabs current="bingo" />
      <div className="flex max-w-5xl flex-col gap-10 pt-4 pb-12">
        {badLink && (
          <FieldError>
            {t('bingo-link-broken', { defaultValue: 'That link is incomplete. Ask for a new one.' })}
          </FieldError>
        )}
        <StartRow onStart={actions.create} />
        <div className="flex flex-col gap-5">
          <Tabs
            idBase={idBase}
            value={tab}
            onChange={(id) => {
              setTab(id as HomeTab);
              setSearch('');
            }}
            aria-label={t('bingo-library', { defaultValue: 'Bingo sets' })}
            tabs={[
              { id: 'mine', label: t('bingo-tab-mine', { defaultValue: 'Your sets' }) },
              ...(session ? [{ id: 'shared', label: t('bingo-tab-shared', { defaultValue: 'Shared with you' }) }] : []),
              { id: 'public', label: t('bingo-tab-public', { defaultValue: 'Public sets' }) },
            ]}
          />
          <div
            role="tabpanel"
            id={`${idBase}-panel-${tab}`}
            aria-labelledby={`${idBase}-tab-${tab}`}
            className="flex flex-col gap-5"
          >
            {searching && (
              <SearchField
                value={search}
                onValueChange={setSearch}
                aria-label={t('bingo-search', { defaultValue: 'Search sets' })}
                placeholder={t('bingo-search', { defaultValue: 'Search sets' })}
                containerClassName="max-w-sm"
              />
            )}
            {tab === 'mine' && !session && here.length > 0 && (
              <p className="t-body text-site-text-muted">
                <Link to="/login" search={{ callbackURL: '/tools/bingo' }} className="underline">
                  {t('bingo-ai-sign-in', { defaultValue: 'Sign in' })}
                </Link>{' '}
                {t('bingo-device-note', { defaultValue: 'to keep these on your account and share them.' })}
              </p>
            )}
            {tab === 'mine' && session && here.length > 0 && (
              <KeepNotice
                count={here.length}
                onKeep={async () => {
                  await actions.keep(here.map((set) => set.id));
                  await actions.refresh();
                  reread();
                }}
              />
            )}
            <div className={cn('flex flex-col gap-5', arrival)}>{panel()}</div>
          </div>
        </div>
      </div>
      {sharing && (
        <BingoShareDialog
          id={sharing.id}
          title={sharing.title}
          visibility={rows.find((row) => row.id === sharing.id)?.visibility ?? sharing.visibility}
          isOwner
          cards={0}
          index={0}
          onChanged={actions.refresh}
          onClose={() => setSharing(null)}
        />
      )}
      {reporting && (
        <ReportDialog open onOpenChange={() => setReporting(null)} entityType="bingo-set" entityId={reporting} />
      )}
    </PageLayout>
  );
}

function KeepNotice({ count, onKeep }: { count: number; onKeep: () => Promise<void> }) {
  const { t } = useTranslation('toolbox');
  const [busy, setBusy] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-3">
      <p className="t-body text-site-text-muted">
        {t('bingo-device-count', {
          defaultValue_one: '{{count}} set is only on this device.',
          defaultValue: '{{count}} sets are only on this device.',
          count,
        })}
      </p>
      <Button
        variant="default"
        size="sm"
        loading={busy}
        onClick={async () => {
          setBusy(true);
          await onKeep();
          setBusy(false);
        }}
      >
        {t('bingo-keep', { defaultValue: 'Save to your account' })}
      </Button>
    </div>
  );
}

function BingoTileRow({
  row,
  order,
  listed,
  actions,
  onShare,
  onReport,
}: {
  row: BingoSetRow;
  order: number;
  /** In the public list, where nothing is the reader's to leave. */
  listed: boolean;
  actions: ReturnType<typeof useSetActions>;
  onShare: (() => void) | undefined;
  onReport: (() => void) | undefined;
}) {
  const { t } = useTranslation('toolbox');
  const own = row.role === 'owner';
  return (
    <BingoTile
      id={row.id}
      order={order}
      name={setName(t, row.title)}
      face={row.face}
      meta={<RowMeta row={row} />}
      menu={
        <BingoSetMenu
          title={row.title}
          onShare={onShare}
          onCopy={() => void actions.copy(row.id)}
          onReport={onReport}
          onLeave={own || listed ? undefined : () => void actions.leave(row.id, row.title)}
          onDelete={own ? () => void actions.remove(row.id, row.title) : undefined}
        />
      }
    />
  );
}

function DeviceTile({
  set,
  order,
  actions,
  onGone,
}: {
  set: DeviceSet;
  order: number;
  actions: ReturnType<typeof useSetActions>;
  onGone: () => void;
}) {
  const { t } = useTranslation('toolbox');
  const face = useMemo(() => faceOf(set.setup), [set.setup]);
  return (
    <BingoTile
      id={set.id}
      order={order}
      name={setName(t, set.setup.title)}
      face={face}
      meta={
        <>
          <MonitorSmartphone aria-hidden className="size-3.5 shrink-0" />
          <span className="truncate">{t('bingo-on-device', { defaultValue: 'On this device' })}</span>
        </>
      }
      menu={
        <BingoSetMenu
          title={set.setup.title}
          onCopy={() => void actions.copy(set.id)}
          onDelete={async () => {
            if (await actions.remove(set.id, set.setup.title)) onGone();
          }}
        />
      }
    />
  );
}
