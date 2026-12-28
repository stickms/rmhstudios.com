import { createFileRoute } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { useDoctrineReputation } from '@features/doctrine/ui/hooks/useDoctrineReputation';
import { browserTimeZone, useDoctrineActivity } from '@features/doctrine/ui/hooks/useDoctrineLedger';
import { XpBar } from '@features/doctrine/ui/reputation/xp-bar';
import { RankBadge } from '@features/doctrine/ui/reputation/rank-badge';
import { StreakDisplay } from '@features/doctrine/ui/puzzles/streak-display';
import { ActivityHeatmap } from '@features/doctrine/ui/reputation/activity-heatmap';
import { User, Settings } from 'lucide-react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { DoctrineBlock, DoctrineLoading } from '@features/doctrine/ui/loading';

export const Route = createFileRoute('/strategies/profile/')({
  head: () => noindexHead('Strategies Profile', 'Your profile in RMH Strategies, with your XP, rank and reputation.'),
  component: ProfilePage,
});

function ProfilePage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation("r-strategies");
  const { data: rep, isLoading } = useDoctrineReputation();
  const arrival = useArrival(!isLoading);
  const tz = browserTimeZone();
  const { data: activity } = useDoctrineActivity(tz);

  return (
    <div className="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <User size={20} style={{ color: 'var(--doctrine-accent)' }} />
          <h1 className="text-xl font-bold" style={{ color: 'var(--doctrine-text-primary)' }}>
            {t("profile", { defaultValue: "Profile" })}
          </h1>
        </div>
        <Link to="/strategies/profile/settings" aria-label={t("settings", { defaultValue: "Settings" })} className="size-11 flex items-center justify-center rounded hover:bg-white/5 transition-colors">
          <Settings size={16} aria-hidden className="text-white/50" />
        </Link>
      </div>

      {isLoading ? (
        // The profile's own sections as wells: the rank card, the three stat cards, the activity panel.
        <DoctrineLoading label={t('profile-loading', { defaultValue: 'Loading your profile…' })} className="space-y-6">
          <DoctrineBlock className="h-36 rounded-xl" />
          <div className="grid grid-cols-3 gap-2 md:gap-3">
            {[1, 2, 3].map(i => (
              <DoctrineBlock key={i} className="h-16" />
            ))}
          </div>
          <DoctrineBlock className="h-40" />
        </DoctrineLoading>
      ) : rep && (
        <div className={cn('space-y-6', arrival)}>
          {/* Rank + XP */}
          <div className="rounded-xl p-4 md:p-5 space-y-4" style={{ background: 'var(--doctrine-bg-secondary)', border: '1px solid rgba(255,255,255,0.06)' }}>
            <div className="flex items-center justify-between">
              <RankBadge xp={rep.totalXp} size="lg" />
              <StreakDisplay streak={rep.currentStreak} longestStreak={rep.longestStreak} />
            </div>
            <XpBar totalXp={rep.totalXp} />
          </div>

          {/* Stats Grid */}
          <div className="grid grid-cols-3 gap-2 md:gap-3">
            <StatCard label={t("total-xp", { defaultValue: "Total XP" })} value={fmt.number(rep.totalXp)} />
            <StatCard label={t("sahur-count", { defaultValue: "Sahur Count" })} value={String(rep.sahurCount)} />
            <StatCard label={t("coalition", { defaultValue: "Coalition" })} value={`${rep.coalitionScore.toFixed(1)}x`} />
          </div>

          {/* Activity Heatmap */}
          <div className="rounded-lg p-4 space-y-3 overflow-x-auto" style={{ background: 'var(--doctrine-bg-secondary)', border: '1px solid rgba(255,255,255,0.06)' }}>
            <h3 className="text-sm md:text-xs font-mono uppercase tracking-wider text-white/60">{t("activity", { defaultValue: "Activity" })}</h3>
            <ActivityHeatmap data={activity?.days ?? {}} weeks={16} tz={tz} />
          </div>

          {/* Links */}
          <div className="flex gap-3">
            <Link to="/strategies/profile/xp" className="text-sm md:text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 md:min-h-0 flex items-center">
              {t("full-xp-breakdown", { defaultValue: "Full XP Breakdown →" })}
            </Link>
          </div>
        </div>
      )}
    </div>
  );
}

function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg p-2.5 md:p-3 text-center" style={{ background: 'var(--doctrine-bg-secondary)', border: '1px solid rgba(255,255,255,0.06)' }}>
      <p className="text-base md:text-lg font-bold tabular-nums" style={{ color: 'var(--doctrine-accent)' }}>{value}</p>
      <p className="text-xs text-white/50 mt-0.5">{label}</p>
    </div>
  );
}
