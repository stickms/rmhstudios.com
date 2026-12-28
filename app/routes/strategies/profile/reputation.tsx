import { createFileRoute } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { useTranslation } from 'react-i18next';
import { useDoctrineReputationLeaderboard } from '@features/doctrine/ui/hooks/useDoctrineReputation';
import { Trophy } from 'lucide-react';
import { RankBadge } from '@features/doctrine/ui/reputation/rank-badge';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { DoctrineTableRows } from '@features/doctrine/ui/loading';

export const Route = createFileRoute('/strategies/profile/reputation')({
  head: () => noindexHead('Strategies Reputation', 'Your reputation in RMH Strategies, and the leaderboard of everyone\'s.'),
  component: ReputationPage,
});

function ReputationPage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation("r-strategies");
  const { data, isLoading } = useDoctrineReputationLeaderboard(50);
  const arrival = useArrival(!isLoading);

  return (
    <div className="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
      <div className="flex items-center gap-2">
        <Trophy size={20} style={{ color: 'var(--doctrine-accent)' }} />
        <h1 className="text-xl font-bold" style={{ color: 'var(--doctrine-text-primary)' }}>
          {t("reputation-leaderboard", { defaultValue: "Reputation Leaderboard" })}
        </h1>
      </div>

      <div className="rounded-lg overflow-hidden" style={{ border: '1px solid rgba(255,255,255,0.06)' }}>
        {/* The table and its column heads are drawn while the standings load; only the rows wait. */}
        <table className="w-full text-sm">
            <thead>
              <tr style={{ background: 'var(--doctrine-bg-secondary)' }}>
                <th scope="col" className="text-left px-4 py-2 text-xs font-mono text-white/50">{t("col-number", { defaultValue: "#" })}</th>
                <th scope="col" className="text-left px-4 py-2 text-xs font-mono text-white/50">{t("col-agent", { defaultValue: "Agent" })}</th>
                <th scope="col" className="text-left px-4 py-2 text-xs font-mono text-white/50">{t("col-rank", { defaultValue: "Rank" })}</th>
                <th scope="col" className="text-right px-4 py-2 text-xs font-mono text-white/50">{t("col-xp", { defaultValue: "XP" })}</th>
                <th scope="col" className="text-right px-4 py-2 text-xs font-mono text-white/50">{t("col-streak", { defaultValue: "Streak" })}</th>
              </tr>
            </thead>
            {isLoading ? (
              <DoctrineTableRows
                label={t('reputation-loading', { defaultValue: 'Loading the standings…' })}
                cells={[
                  { pad: 'px-4 py-2', width: '1.25rem' },
                  { pad: 'px-4 py-2', width: '8rem' },
                  { pad: 'px-4 py-2', width: '5rem' },
                  { pad: 'px-4 py-2', width: '3rem', end: true },
                  { pad: 'px-4 py-2', width: '1.5rem', end: true },
                ]}
              />
            ) : (
            <tbody className={arrival}>
              {data?.map?.((entry, i) => (
                <tr key={i} className="border-t border-white/[0.04] hover:bg-white/[0.02]">
                  <td className="px-4 py-2 font-mono text-white/60">{entry.rank}</td>
                  <td className="px-4 py-2 text-white/80">{entry.user?.name ?? entry.user?.handle ?? t("anonymous", { defaultValue: "Anonymous" })}</td>
                  <td className="px-4 py-2">
                    <span className="text-xs">{entry.level?.badge} {entry.level?.name}</span>
                  </td>
                  <td className="px-4 py-2 text-right font-mono" style={{ color: 'var(--doctrine-accent)' }}>
                    {fmt.number(entry.totalXp)}
                  </td>
                  <td className="px-4 py-2 text-right font-mono text-white/60">{entry.currentStreak}d</td>
                </tr>
              ))}
            </tbody>
            )}
          </table>
      </div>
    </div>
  );
}
