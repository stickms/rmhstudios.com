/**
 * Minigame History Page
 *
 * Searchable, sortable, filterable list of game histories for a
 * specific minigame. Supports expandable detail view with
 * minigame-specific game log rendering.
 *
 * Reference: docs/rmhbox/design-spec/core.md §14A.4
 */

import { Link, createFileRoute } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { useEffect, useState, useCallback, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Select } from '@/components/ui/select';
import { ChevronDown, ChevronUp, Search, ArrowUpDown, Filter } from 'lucide-react';
import RMHboxHeader from '@/components/rmhbox/RMHboxHeader';
import { MINIGAME_REGISTRY } from '@/lib/rmhbox/minigame-registry';
// From `history-display`, not the bare registry: it loads the registrations
// too, and keeps them with this route's component chunk (see that module).
import { getHistoryDisplay, type GameLog } from '@/lib/rmhbox/history-display';
import { registerCursorCurlingHistory } from '@/components/rmhbox/minigames/cursor-curling/history-registration';
import { api } from '@/lib/contract/client';
import { listRmhboxMatchesApi, type RmhboxMatchSummary } from '@/lib/rmhbox/rmhbox-reads.contract';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

registerCursorCurlingHistory();

type SortKey = 'date' | 'score' | 'rank' | 'duration';
type SortDir = 'asc' | 'desc';

function SortButton({
  label,
  field,
  active,
  onSort,
}: {
  label: string;
  field: SortKey;
  active: boolean;
  onSort: (field: SortKey) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onSort(field)}
      className={`flex min-h-11 items-center gap-1 text-xs font-medium transition-colors ${
        active ? 'text-app-accent' : 'text-app-text-muted hover:text-app-text'
      }`}
    >
      {label}
      <ArrowUpDown className="h-3 w-3" aria-hidden />
    </button>
  );
}

function MinigameHistoryPage() { const fmt = useLocaleFormat(); 
  const { minigameId } = Route.useParams();
  // `player` narrows the list to one member's matches (the server applies their privacy setting);
  // `match` opens that match's row.
  const { player, match: openMatch } = Route.useSearch();
  const { t } = useTranslation('r-rmhbox');
  const { t: ts } = useTranslation('rmhbox-stats');
  const game = MINIGAME_REGISTRY[minigameId];
  const historyConfig = getHistoryDisplay(minigameId);

  const [matches, setMatches] = useState<RmhboxMatchSummary[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [searchQuery, setSearchQuery] = useState('');
  const [sortKey, setSortKey] = useState<SortKey>('date');
  const [sortDir, setSortDir] = useState<SortDir>('desc');
  const [expandedId, setExpandedId] = useState<string | null>(openMatch ?? null);
  const [offset, setOffset] = useState(0);
  const [activeFilters, setActiveFilters] = useState<Record<string, string>>({});
  const limit = 20;
  const arrival = useArrival(!loading);

  const fetchMatches = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api(listRmhboxMatchesApi, {
        query: { minigame: minigameId, limit, offset, ...(player ? { userId: player } : {}) },
      });
      setMatches(data.matches ?? []);
      setTotal(data.total ?? 0);
    } catch {
      // Silently fail
    } finally {
      setLoading(false);
    }
  }, [minigameId, offset, player]);

  useEffect(() => {
    fetchMatches();
  }, [fetchMatches]);

  const handleExpand = useCallback((matchId: string) => {
    setExpandedId((prev) => (prev === matchId ? null : matchId));
  }, []);

  // The list carries no game log. Opening a row asks for that one match; the server
  // returns the log only to the match's players and admins, so anyone else gets null
  // and the row says it is not available.
  const [logs, setLogs] = useState<Record<string, GameLog | null>>({});
  useEffect(() => {
    if (!expandedId || expandedId in logs) return;
    let live = true;
    api(listRmhboxMatchesApi, { query: { matchId: expandedId } })
      .then((data) => (data as unknown as { match?: { gameLog?: GameLog | null } }).match?.gameLog ?? null)
      .catch(() => null)
      .then((log) => {
        if (live) setLogs((prev) => ({ ...prev, [expandedId]: log }));
      });
    return () => {
      live = false;
    };
  }, [expandedId, logs]);

  const handleSort = useCallback(
    (key: SortKey) => {
      if (sortKey === key) {
        setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
      } else {
        setSortKey(key);
        setSortDir(key === 'date' ? 'desc' : 'asc');
      }
    },
    [sortKey],
  );

  // Sort matches client-side
  const sortedMatches = [...matches].sort((a, b) => {
    const dir = sortDir === 'asc' ? 1 : -1;
    switch (sortKey) {
      case 'date':
        return dir * (new Date(a.startedAt).getTime() - new Date(b.startedAt).getTime());
      case 'duration':
        return dir * (a.durationMs - b.durationMs);
      case 'score': {
        const aScore = a.players[0]?.score ?? 0;
        const bScore = b.players[0]?.score ?? 0;
        return dir * (aScore - bScore);
      }
      case 'rank': {
        const aRank = a.players[0]?.rank ?? 99;
        const bRank = b.players[0]?.rank ?? 99;
        return dir * (aRank - bRank);
      }
      default:
        return 0;
    }
  });

  // Filter by search (using minigame searchable fields + player names + date)
  const filteredMatches = useMemo(() => {
    let result = sortedMatches;

    // Text search
    if (searchQuery) {
      const q = searchQuery.toLowerCase();
      result = result.filter((m) => {
        // Always search player names and date
        if (
          m.players.some((p) => p.userName.toLowerCase().includes(q)) ||
          m.startedAt.toLowerCase().includes(q)
        ) {
          return true;
        }
        // Search through minigame-specific searchable fields
        if (m.gameLog && historyConfig) {
          for (const field of historyConfig.searchableFields) {
            const values = field.extract(m.gameLog);
            if (values.some((v) => v.toLowerCase().includes(q))) {
              return true;
            }
          }
        }
        return false;
      });
    }

    // Apply active filters (select-type filterable fields)
    if (historyConfig && Object.keys(activeFilters).length > 0) {
      result = result.filter((m) => {
        if (!m.gameLog) return true;
        for (const [filterKey, filterValue] of Object.entries(activeFilters)) {
          if (!filterValue) continue;
          const field = historyConfig.filterableFields.find((f) => f.key === filterKey);
          if (!field) continue;
          if (field.type === 'select' && field.options) {
            const matchOptions = field.options(m.gameLog);
            if (!matchOptions.includes(filterValue)) return false;
          }
        }
        return true;
      });
    }

    return result;
  }, [sortedMatches, searchQuery, historyConfig, activeFilters]);

  // Compute available filter options from all loaded gameLogs
  const filterOptions = useMemo(() => {
    if (!historyConfig) return {};
    const options: Record<string, string[]> = {};
    for (const field of historyConfig.filterableFields) {
      if (field.type === 'select' && field.options) {
        const allValues = new Set<string>();
        for (const m of matches) {
          if (m.gameLog) {
            for (const val of field.options(m.gameLog)) {
              allValues.add(val);
            }
          }
        }
        options[field.key] = [...allValues].sort();
      }
    }
    return options;
  }, [historyConfig, matches]);

  const formatDate = (iso: string) => {
    const d = new Date(iso);
    return fmt.date(d, {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  };

  const formatDuration = (ms: number) => {
    const s = Math.floor(ms / 1000);
    const m = Math.floor(s / 60);
    return m > 0 ? `${m}m ${s % 60}s` : `${s}s`;
  };

  const DetailComponent = historyConfig?.DetailComponent;

  return (
    // A list you read top to bottom is a DOCUMENT (§12.1 rule 6): `.app-page`
    // scrolls the page, not a box inside a viewport-height shell.
    <div className="app-page">
      <RMHboxHeader
        context="history"
        backLabel={t('minigames', { defaultValue: 'Minigames' })}
        backHref="/rmhbox/minigames"
        title={game?.displayName ?? minigameId}
      />

      <main className="mx-auto w-full max-w-4xl px-4 pt-4 pb-12 md:px-8 md:pt-8">
          {player && (
            <p className="mb-4 flex flex-wrap items-center gap-x-3 px-1 text-sm text-app-text-muted">
              <span>{ts('player-filter', { defaultValue: 'Showing one player\'s matches.' })}</span>
              <Link
                to="/rmhbox/minigames/$minigameId/history"
                params={{ minigameId }}
                className="inline-flex min-h-11 items-center font-medium text-app-accent underline"
              >
                {ts('player-filter-clear', { defaultValue: 'Show everyone' })}
              </Link>
            </p>
          )}

          {/* Search bar */}
          <div className="relative mb-4">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-app-text-muted" aria-hidden />
            <input aria-label={t('field-search-history', { defaultValue: 'Search history' })}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={
                historyConfig?.searchableFields.length
                  ? t('search-by-fields', {
                      defaultValue: 'Search by {{fields}}, players...',
                      fields: historyConfig.searchableFields
                        .map((f) => f.label.toLowerCase())
                        .join(', '),
                    })
                  : t('search-games', { defaultValue: 'Search games...' })
              }
              className="w-full rounded-app-sm border border-app-border bg-app-bg py-3 pl-10 pr-4 text-sm text-app-text placeholder:text-app-text-dim"
              data-testid="history-search"
            />
          </div>

          {/* Sort controls */}
          <div className="mb-4 flex flex-wrap items-center gap-x-4 px-1">
            <span className="text-xs text-app-text-muted">
              {t('sort-by', { defaultValue: 'Sort by:' })}
            </span>
            <SortButton
              label={t('sort-date', { defaultValue: 'Date' })}
              field="date"
              active={sortKey === 'date'}
              onSort={handleSort}
            />
            <SortButton
              label={t('sort-score', { defaultValue: 'Score' })}
              field="score"
              active={sortKey === 'score'}
              onSort={handleSort}
            />
            <SortButton
              label={t('sort-rank', { defaultValue: 'Rank' })}
              field="rank"
              active={sortKey === 'rank'}
              onSort={handleSort}
            />
            <SortButton
              label={t('sort-duration', { defaultValue: 'Duration' })}
              field="duration"
              active={sortKey === 'duration'}
              onSort={handleSort}
            />
          </div>

          {/* Filter controls */}
          {(() => {
            const selectFields = historyConfig?.filterableFields.filter(
              (f) => f.type === 'select' && filterOptions[f.key]?.length,
            );
            if (!selectFields?.length) return null;
            return (
              <div
                className="flex flex-wrap items-center gap-3 mb-4 px-1"
                data-testid="history-filters"
              >
                <Filter className="h-4 w-4 text-app-text-muted" aria-hidden />
                {selectFields.map((field) => (
                  <Select
                    key={field.key}
                    tier="app"
                    controlSize="sm"
                    containerClassName="inline-block"
                    className="w-auto min-w-32 text-xs"
                    aria-label={field.label}
                    value={activeFilters[field.key] ?? ''}
                    onChange={(e) =>
                      setActiveFilters((prev) => {
                        const next = { ...prev };
                        if (e.target.value) {
                          next[field.key] = e.target.value;
                        } else {
                          delete next[field.key];
                        }
                        return next;
                      })
                    }
                    data-testid={`history-filter-${field.key}`}
                  >
                    <option value="">
                      {t('filter-all', { defaultValue: '{{label}}: All', label: field.label })}
                    </option>
                    {(filterOptions[field.key] ?? []).map((opt) => (
                      <option key={opt} value={opt}>
                        {field.label}: {opt}
                      </option>
                    ))}
                  </Select>
                ))}
              </div>
            );
          })()}

          {/* Match list */}
          {loading ? (
            <p className="text-sm text-center py-12 text-app-text-muted">
              {t('loading-history', { defaultValue: 'Loading history...' })}
            </p>
          ) : filteredMatches.length === 0 ? (
            <p className={cn('text-sm text-center py-12 text-app-text-muted', arrival)}>
              {searchQuery || Object.keys(activeFilters).length > 0
                ? t('no-matches-found', { defaultValue: 'No matches found.' })
                : t('no-game-history', { defaultValue: 'No game history yet.' })}
            </p>
          ) : (
            <div className={cn('space-y-2', arrival)}>
              {filteredMatches.map((match) => {
                const winner = match.players.find((p) => p.rank === 1);
                const isExpanded = expandedId === match.id;
                const log = match.gameLog ?? logs[match.id] ?? null;
                const logPending = !log && !(match.id in logs);

                return (
                  <div
                    key={match.id}
                    className="surface-card rounded-app-sm overflow-hidden"
                    data-testid={`history-entry-${match.id}`}
                  >
                    {/* Summary row */}
                    <button
                      onClick={() => handleExpand(match.id)}
                      className="w-full flex items-center gap-4 p-4 text-left hover:bg-app-surface-hover transition-colors"
                    >
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-3 text-sm">
                          <span className="text-app-text-muted">
                            {formatDate(match.startedAt)}
                          </span>
                          <span className="text-app-text-muted">·</span>
                          <span className="text-app-text">
                            {t('player-count', {
                              defaultValue_one: '{{count}} player', defaultValue: '{{count}} players',
                              count: match.playerCount,
                            })}
                          </span>
                          <span className="text-app-text-muted">·</span>
                          <span className="text-app-text-muted">
                            {formatDuration(match.durationMs)}
                          </span>
                        </div>
                        {match.gameLog && historyConfig && (
                          <p
                            className="text-sm mt-1 text-app-text truncate"
                            data-testid={`history-summary-${match.id}`}
                          >
                            {historyConfig.getSummary(match.gameLog)}
                          </p>
                        )}
                        <div className="text-xs mt-1 text-app-text-muted">
                          {t('winner-label', { defaultValue: 'Winner:' })}{' '}
                          <span className="text-app-accent font-medium">
                            {winner?.userName ?? t('winner-none', { defaultValue: 'None' })}
                          </span>
                        </div>
                      </div>
                      {isExpanded ? (
                        <ChevronUp className="h-4 w-4 text-app-text-muted shrink-0" aria-hidden />
                      ) : (
                        <ChevronDown className="h-4 w-4 text-app-text-muted shrink-0" aria-hidden />
                      )}
                    </button>

                    {/* Expanded detail */}
                    {isExpanded && (
                      <div className="border-t border-app-border p-4 bg-app-bg">
                        {log && DetailComponent ? (
                          // Detail views are registered lazily (see
                          // lib/rmhbox/history-display-registrations.ts) so they
                          // stay off the site-wide entry chunk; this boundary
                          // covers the one fetch on first expand.
                          <ArrivalSuspense
                            fallback={
                              <p className="text-sm text-center py-4 text-app-text-muted">
                                {t('loading-detail', { defaultValue: 'Loading details…' })}
                              </p>
                            }
                          >
                            <DetailComponent
                              gameLog={log}
                              currentUserId=""
                              players={match.players}
                            />
                          </ArrivalSuspense>
                        ) : log ? (
                          <pre className="text-xs overflow-auto text-app-text-muted max-h-64">
                            {JSON.stringify(log, null, 2)}
                          </pre>
                        ) : logPending ? (
                          <p className="text-sm text-center py-4 text-app-text-muted">
                            {t('loading-detail', { defaultValue: 'Loading details…' })}
                          </p>
                        ) : (
                          <p className="text-sm text-center py-4 text-app-text-muted">
                            {t('game-log-unavailable', { defaultValue: 'Game log not available.' })}
                          </p>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}

          {/* Pagination */}
          {total > limit && (
            <div className="flex items-center justify-center gap-4 mt-6">
              <button
                onClick={() => setOffset((o) => Math.max(0, o - limit))}
                disabled={offset === 0}
                className="min-h-11 px-4 py-2 text-sm rounded-app-sm transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-surface-hover text-app-text-muted hover:text-app-text"
              >
                {t('pagination-previous', { defaultValue: 'Previous' })}
              </button>
              <span className="text-sm text-app-text-muted">
                {t('pagination-range', {
                  defaultValue: '{{from}}–{{to}} of {{total}}',
                  from: offset + 1,
                  to: Math.min(offset + limit, total),
                  total,
                })}
              </span>
              <button
                onClick={() => setOffset((o) => o + limit)}
                disabled={offset + limit >= total}
                className="min-h-11 px-4 py-2 text-sm rounded-app-sm transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-surface-hover text-app-text-muted hover:text-app-text"
              >
                {t('pagination-next', { defaultValue: 'Next' })}
              </button>
            </div>
          )}
      </main>
    </div>
  );
}

export const Route = createFileRoute('/rmhbox/minigames/$minigameId/history')({
  head: () => noindexHead('Minigame History'),
  validateSearch: (search: Record<string, unknown>): { player?: string; match?: string } => ({
    ...(typeof search.player === 'string' && search.player ? { player: search.player.slice(0, 64) } : {}),
    ...(typeof search.match === 'string' && search.match ? { match: search.match.slice(0, 64) } : {}),
  }),
  component: MinigameHistoryPage,
});
