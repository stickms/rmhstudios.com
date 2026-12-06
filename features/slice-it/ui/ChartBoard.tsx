/**
 * A board for one chart (sprint 17 03): the best run per player on the chart's current revision, and where the
 * viewer stands. Opened from a chart's row in the song's chart picker.
 *
 * Inside the game, so this is on the `--slice-*` contract, not the site's tokens.
 *
 * Two reads, both from the open handler (no effect, no React Query: Slice It is an island). The public answer is the
 * same for everyone and cached; the private one carries the viewer's own row and the rows to drop because of a block,
 * so the list is filtered and renumbered here and the viewer's own place, counted on the server over the same
 * exclusions, is shown pinned under the list when they are not in it. Names are member text: they sit in `<bdi>`.
 */
import * as React from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PlayCircle, Trophy } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { useArrival } from '@/components/ui/arrive';
import { api } from '@/lib/contract/client';
import { orFallback } from '@/lib/errors/settle';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { dropAndRenumber } from '@features/slice-it/engine/chart-board';
import {
  getChartBoardApi,
  getMyChartBoardApi,
  type ChartBoardDto,
  type ChartBoardEntry,
  type MyChartBoardDto,
} from '@features/slice-it/engine/chart-board.contract';
import { ReplayViewer } from './ReplayViewer';

type BoardState =
  { status: 'loading' } | { status: 'error' } | { status: 'ready'; board: ChartBoardDto; mine: MyChartBoardDto | null };

export function ChartBoard({
  chartId,
  chartName,
  signedIn,
}: {
  chartId: string;
  chartName: string;
  signedIn: boolean;
}) {
  const { t } = useTranslation('chart-boards');
  const [open, setOpen] = React.useState(false);
  const [state, setState] = React.useState<BoardState>({ status: 'loading' });
  const [watching, setWatching] = React.useState<string | null>(null);
  // A close (or a second open) makes an answer still on its way stale.
  const attempt = React.useRef(0);

  function load() {
    const mine = ++attempt.current;
    setState({ status: 'loading' });
    // A failed private read is not a failed board: the list stands, without the viewer's place.
    const own = signedIn
      ? orFallback(api(getMyChartBoardApi, { params: { id: chartId } }), null, { source: 'slice-it:chart-board-me' })
      : Promise.resolve(null);
    Promise.all([api(getChartBoardApi, { params: { id: chartId } }), own])
      .then(([board, me]) => {
        if (attempt.current === mine) setState({ status: 'ready', board, mine: me });
      })
      .catch(() => {
        if (attempt.current === mine) setState({ status: 'error' });
      });
  }

  function onOpenChange(next: boolean) {
    setOpen(next);
    if (next) {
      load();
    } else {
      attempt.current += 1;
      setWatching(null);
    }
  }

  const label = t('open-board', { defaultValue: 'Board for {{name}}', name: chartName });

  return (
    <>
      <IconButton icon={Trophy} label={label} variant="ghost" onClick={() => onOpenChange(true)} />
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent
          className={cn(
            'slice-tokens bg-slice-bg text-slice-text border-none rounded-2xl',
            watching ? 'max-w-3xl' : 'max-w-lg',
          )}
        >
          <DialogHeader>
            <DialogTitle className="text-slice-text font-black">
              <bdi>{t('board-title', { defaultValue: 'Board: {{name}}', name: chartName })}</bdi>
            </DialogTitle>
            <DialogDescription className="text-slice-text-muted">
              {t('board-description', {
                defaultValue:
                  'The best run by each player on this version of the chart, played alone with no modifiers.',
              })}
            </DialogDescription>
          </DialogHeader>
          {watching ? (
            <div className="space-y-3">
              <Button variant="ghost" size="sm" onClick={() => setWatching(null)}>
                {t('back-to-board', { defaultValue: 'Back to the board' })}
              </Button>
              <ReplayViewer replayId={watching} onClose={() => setWatching(null)} />
            </div>
          ) : (
            <BoardBody state={state} signedIn={signedIn} onRetry={load} onWatch={setWatching} />
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}

function BoardBody({
  state,
  signedIn,
  onRetry,
  onWatch,
}: {
  state: BoardState;
  signedIn: boolean;
  onRetry: () => void;
  onWatch: (replayId: string) => void;
}) {
  const { t } = useTranslation('chart-boards');
  const arrival = useArrival(state.status === 'ready');

  if (state.status === 'loading') {
    return (
      <div className="space-y-2" role="status" aria-label={t('loading', { defaultValue: 'Loading the board' })}>
        {Array.from({ length: 5 }, (_, i) => (
          <div key={i} className="slice-skeleton h-8 rounded-lg" />
        ))}
      </div>
    );
  }

  if (state.status === 'error') {
    return (
      <div className="space-y-3" role="alert">
        <p className="text-sm text-slice-text-muted">{t('error', { defaultValue: 'The board did not load.' })}</p>
        <Button variant="default" size="sm" onClick={onRetry}>
          {t('retry', { defaultValue: 'Try again' })}
        </Button>
      </div>
    );
  }

  const { board, mine } = state;
  const rows = dropAndRenumber(board.entries, {
    handles: mine?.hiddenHandles ?? [],
    userIds: mine?.hiddenUserIds ?? [],
  });
  const me = mine?.me ?? null;
  const listed = me !== null && rows.some((row) => row.userId === me.userId);

  return (
    <div className={cn('space-y-3', arrival)}>
      {board.earlierRuns > 0 && (
        <p className="text-xs text-slice-text-muted">
          {t('earlier-runs', {
            defaultValue: 'This chart was edited. Runs on earlier versions are not counted here: {{runs}}.',
            runs: board.earlierRuns,
          })}
        </p>
      )}

      {rows.length === 0 ? (
        <p className="text-sm text-slice-text-muted">
          {t('empty', { defaultValue: 'Nobody has a counting run on this version of the chart yet.' })}
        </p>
      ) : (
        <ol className="max-h-96 overflow-y-auto">
          {rows.map((row) => (
            <BoardRow key={row.userId} entry={row} isSelf={row.userId === me?.userId} onWatch={onWatch} />
          ))}
        </ol>
      )}

      {me && !listed && (
        <div className="border-t border-slice-shadow-dark/30 pt-2">
          <p className="text-xs text-slice-text-muted">{t('your-place', { defaultValue: 'Your place' })}</p>
          <ol>
            <BoardRow entry={me} isSelf onWatch={onWatch} />
          </ol>
        </div>
      )}

      {!signedIn && (
        <p className="text-xs text-slice-text-muted">
          {t('signed-out', { defaultValue: 'Sign in to see where you stand.' })}
        </p>
      )}
    </div>
  );
}

function BoardRow({
  entry,
  isSelf,
  onWatch,
}: {
  entry: ChartBoardEntry;
  isSelf: boolean;
  onWatch: (replayId: string) => void;
}) {
  const { t } = useTranslation('chart-boards');
  const fmt = useLocaleFormat();
  const name = <bdi className={cn('truncate', isSelf ? 'font-black' : 'font-bold')}>{entry.name}</bdi>;

  return (
    <li className="flex items-center gap-2 border-b border-slice-shadow-dark/30 py-2 last:border-0">
      <span className="w-8 shrink-0 text-center font-bold tabular-nums text-slice-text-light">{entry.place}</span>
      <span className="flex min-w-0 flex-1 items-center">
        {entry.handle ? (
          <Link
            to="/slice-it/player/$handle"
            params={{ handle: entry.handle }}
            className="min-w-0 truncate hover:underline"
          >
            {name}
          </Link>
        ) : (
          name
        )}
      </span>
      <span className="shrink-0 text-right">
        <span className="block font-bold tabular-nums">{fmt.number(entry.score)}</span>
        <span className="block text-xs tabular-nums text-slice-text-muted">
          {fmt.number(entry.accuracy * 100, { maximumFractionDigits: 1 })}%
        </span>
      </span>
      {entry.replayId ? (
        <IconButton
          icon={PlayCircle}
          label={t('watch-run', { defaultValue: "Watch {{name}}'s run", name: entry.name })}
          variant="ghost"
          onClick={() => entry.replayId && onWatch(entry.replayId)}
        />
      ) : (
        <span className="size-8 shrink-0" aria-hidden />
      )}
    </li>
  );
}
