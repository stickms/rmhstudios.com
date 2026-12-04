import { createFileRoute, Link } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useDoctrineReputation } from '@features/doctrine/ui/hooks/useDoctrineReputation';
import { StreakDisplay } from '@features/doctrine/ui/puzzles/streak-display';
import { Puzzle } from 'lucide-react';
import { api } from '@/lib/contract/client';
import { getDoctrineTodayPuzzlesApi } from '@features/doctrine/engine/doctrine.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { DoctrineBlock, DoctrineLoading } from '@features/doctrine/ui/loading';

export const Route = createFileRoute('/strategies/puzzles/')({
  head: () => ({
    meta: buildMeta({ title: 'Puzzles | RMH Strategies | RMH Studios', description: 'Daily and practice puzzles for RMH Strategies.', path: '/strategies/puzzles' }),
    links: [buildCanonical('/strategies/puzzles')],
  }),
  component: PuzzlesIndex,
});

const MODE_INFO: Record<string, { name: string; descriptionKey: string; descriptionDefault: string; color: string }> = {
  ALIBI: { name: 'Alibi', descriptionKey: 'mode-alibi-desc', descriptionDefault: 'Find the liar among suspects', color: '#EF4444' },
  SPECTRUM: { name: 'Spectrum', descriptionKey: 'mode-spectrum-desc', descriptionDefault: 'Arrange items on a scale', color: '#8B5CF6' },
  OUTCAST: { name: 'Outcast', descriptionKey: 'mode-outcast-desc', descriptionDefault: "Find the word that doesn't belong", color: '#22C55E' },
  CHAINLINK: { name: 'Chainlink', descriptionKey: 'mode-chainlink-desc', descriptionDefault: 'Connect words in a chain', color: '#3B82F6' },
  IMPOSTOR: { name: 'Impostor', descriptionKey: 'mode-impostor-desc', descriptionDefault: 'Spot the wrong definition', color: '#F59E0B' },
};

function PuzzlesIndex() {
  const { t } = useTranslation("r-strategies");
  const { data: rep } = useDoctrineReputation();

  const { data: puzzles, isLoading } = useQuery({
    queryKey: ['doctrine', 'puzzles', 'today'],
    queryFn: () => api(getDoctrineTodayPuzzlesApi, { retries: 0 }),
    staleTime: 60_000,
  });
  const arrival = useArrival(!isLoading);

  return (
    <div className="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold" style={{ color: 'var(--doctrine-text-primary)' }}>
            {t("todays-puzzles", { defaultValue: "Today's Puzzles" })}
          </h1>
          <p className="text-sm mt-1" style={{ color: 'var(--doctrine-text-muted)' }}>
            {t("puzzles-tagline", { defaultValue: "One thing. Maximum intensity. No second chances." })}
          </p>
        </div>
        {rep && <StreakDisplay streak={rep.currentStreak} longestStreak={rep.longestStreak} />}
      </div>

      {isLoading && (
        <DoctrineLoading
          label={t('puzzles-loading', { defaultValue: 'Loading puzzles…' })}
          className="grid grid-cols-1 md:grid-cols-2 gap-3"
        >
          {[1, 2, 3, 4, 5].map(i => (
            <DoctrineBlock key={i} className="h-28" />
          ))}
        </DoctrineLoading>
      )}

      <div className={cn('grid grid-cols-1 md:grid-cols-2 gap-3', arrival)}>
        {puzzles?.map((puzzle: { id: string; mode: string; difficulty: number; isSahur: boolean }) => {
          const info = MODE_INFO[puzzle.mode] ?? { name: puzzle.mode, descriptionKey: '', descriptionDefault: '', color: '#6B7280' };

          return (
            <Link
              key={puzzle.id}
              to="/strategies/puzzles/$mode"
              params={{ mode: puzzle.mode.toLowerCase() }}
              className="block rounded-lg p-5 space-y-2 transition-transform hover:scale-[1.01] active:scale-[0.99]"
              style={{
                background: 'var(--doctrine-bg-secondary)',
                border: `1px solid ${info.color}20`,
              }}
            >
              <div className="flex items-center justify-between">
                <span className="text-xs font-mono font-bold uppercase" style={{ color: info.color }}>
                  {info.name}
                </span>
                <div className="flex gap-0.5">
                  {Array.from({ length: 5 }).map((_, i) => (
                    <div
                      key={i}
                      className="w-1.5 h-1.5 rounded-full"
                      style={{ background: i < puzzle.difficulty ? info.color : 'rgba(255,255,255,0.1)' }}
                    />
                  ))}
                </div>
              </div>
              <p className="text-sm text-white/80">{info.descriptionKey ? t(info.descriptionKey, { defaultValue: info.descriptionDefault }) : info.descriptionDefault}</p>
              {puzzle.isSahur && (
                <span className="text-xs font-bold text-amber-400">{t("sahur-exclusive", { defaultValue: "SAHUR EXCLUSIVE" })}</span>
              )}
            </Link>
          );
        })}
      </div>

      <div className="flex flex-wrap gap-x-4">
        <Link
          to="/strategies/puzzles/archive"
          className="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center"
        >
          {t("browse-archive", { defaultValue: "Browse Archive →" })}
        </Link>
        <Link
          to="/strategies/puzzles/leaderboard"
          className="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center"
        >
          {t("leaderboards-index", { defaultValue: "Leaderboards →" })}
        </Link>
      </div>
    </div>
  );
}
