import { createFileRoute } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { useQuery } from '@tanstack/react-query';
import { Trophy } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RankBadge } from '@features/doctrine/ui/reputation/rank-badge';
import { api } from '@/lib/contract/client';
import { getDoctrinePuzzleLeaderboardApi } from '@features/doctrine/engine/doctrine.contract';
import { useArrival } from '@/components/ui/arrive';
import { DoctrineTableRows } from '@features/doctrine/ui/loading';

export const Route = createFileRoute('/strategies/puzzles/leaderboard')({
  head: () => ({
    meta: buildMeta({ title: 'Puzzle Leaderboard | RMH Strategies | RMH Studios', description: 'Top solvers across RMH Strategies puzzles.', path: '/strategies/puzzles/leaderboard' }),
    links: [buildCanonical('/strategies/puzzles/leaderboard')],
  }),
  component: LeaderboardPage,
});

const MODES = ['ALIBI', 'SPECTRUM', 'OUTCAST', 'CHAINLINK', 'IMPOSTOR'] as const;

function LeaderboardPage() {
  const { t } = useTranslation("r-strategies");
  const [mode, setMode] = useState<string>(MODES[0]);
  const today = new Date().toISOString().slice(0, 10);

  const { data, isLoading } = useQuery({
    queryKey: ['doctrine', 'leaderboard', mode, today],
    queryFn: () => api(getDoctrinePuzzleLeaderboardApi, { query: { mode, date: today, limit: '50' }, retries: 0 }),
    staleTime: 30_000,
  });
  const arrival = useArrival(!isLoading);

  return (
    <div className="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
      <div className="flex items-center gap-2">
        <Trophy size={20} style={{ color: 'var(--doctrine-accent)' }} />
        <h1 className="text-xl font-bold" style={{ color: 'var(--doctrine-text-primary)' }}>
          {t("leaderboards", { defaultValue: "Leaderboards" })}
        </h1>
      </div>

      {/* Mode tabs */}
      <div role="group" aria-label={t("leaderboard-mode", { defaultValue: "Puzzle mode" })} className="flex gap-1 overflow-x-auto">
        {MODES.map(m => (
          <button
            key={m}
            type="button"
            aria-pressed={mode === m}
            onClick={() => setMode(m)}
            className={`px-3 py-2.5 md:py-1.5 text-sm md:text-xs font-mono rounded transition-colors shrink-0 min-h-11 md:min-h-0 ${
              mode === m ? 'text-white bg-white/10' : 'text-white/60 hover:text-white/90'
            }`}
          >
            {m}
          </button>
        ))}
      </div>

      {/* Leaderboard table */}
      <div className="rounded-lg overflow-x-auto" style={{ border: '1px solid rgba(255,255,255,0.06)' }}>
        {/* The table and its column heads are drawn while the scores load; only the rows wait. */}
        <table className="w-full text-sm">
            <thead>
              <tr style={{ background: 'var(--doctrine-bg-secondary)' }}>
                <th scope="col" className="text-left px-2.5 md:px-4 py-2 text-xs font-mono text-white/50">#</th>
                <th scope="col" className="text-left px-2.5 md:px-4 py-2 text-xs font-mono text-white/50">{t("player", { defaultValue: "Player" })}</th>
                <th scope="col" className="text-right px-2.5 md:px-4 py-2 text-xs font-mono text-white/50">{t("score", { defaultValue: "Score" })}</th>
                <th scope="col" className="text-right px-2.5 md:px-4 py-2 text-xs font-mono text-white/50">{t("time", { defaultValue: "Time" })}</th>
              </tr>
            </thead>
            {isLoading ? (
              <DoctrineTableRows
                label={t('leaderboard-loading', { defaultValue: 'Loading the leaderboard…' })}
                cells={[
                  { pad: 'px-2.5 md:px-4 py-2.5 md:py-2', width: '1.25rem' },
                  { pad: 'px-2.5 md:px-4 py-2.5 md:py-2', width: '8rem' },
                  { pad: 'px-2.5 md:px-4 py-2.5 md:py-2', width: '2.5rem', end: true },
                  { pad: 'px-2.5 md:px-4 py-2.5 md:py-2', width: '2.5rem', end: true },
                ]}
              />
            ) : (
            <tbody className={arrival}>
              {data?.map?.((entry, i) => (
                <tr key={i} className="border-t border-white/[0.04] hover:bg-white/[0.02]">
                  <td className="px-2.5 md:px-4 py-2.5 md:py-2 font-mono text-white/60">{entry.rank}</td>
                  <td className="px-2.5 md:px-4 py-2.5 md:py-2 text-white/80">
                    {entry.user?.name ?? entry.user?.handle ?? t("anonymous", { defaultValue: "Anonymous" })}
                  </td>
                  <td className="px-2.5 md:px-4 py-2.5 md:py-2 text-right font-mono" style={{ color: 'var(--doctrine-accent)' }}>
                    {entry.score}
                  </td>
                  <td className="px-2.5 md:px-4 py-2.5 md:py-2 text-right font-mono text-white/60">
                    {(entry.timeMs / 1000).toFixed(1)}s
                  </td>
                </tr>
              ))}
              {(!data || data.length === 0) && (
                <tr>
                  <td colSpan={4} className="px-4 py-8 text-center text-white/50">
                    {t("no-submissions", { defaultValue: "No submissions yet today. Be the first." })}
                  </td>
                </tr>
              )}
            </tbody>
            )}
          </table>
      </div>
    </div>
  );
}
