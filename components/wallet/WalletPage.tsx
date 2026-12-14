/**
 * /wallet — the member's coin home (C1 goals, the daily wheel and coin vault,
 * C4 statement, C5 community goals, C7 gifts). The balance header and the tab strip render from the first frame, even
 * while the session resolves; every tab body is a lazy chunk, and its fallback is the tab's own loading view.
 */
import { lazy, useEffect } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Flag, Gift, Receipt, Sparkles, Store, Target, TrendingUp, Wallet } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { PageTabs } from '@/components/feed/PageTabs';
import { useSession } from '@/components/Providers';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { Button } from '@/components/ui/button';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton } from '@/components/ui/skeleton';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import type { TabItem } from '@/components/ui/tabs';
import { walletBalanceQuery } from '@/lib/economy/wallet.queries';
import { playLimitsQuery } from '@/lib/settings/privacy.queries';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { orFallback } from '@/lib/errors/settle';
import { whenIdle } from '@/lib/shared/platform';
import { SpendBudgetMeter } from './SpendBudgetMeter';
import { prefetchWalletTab } from './wallet-queries';
import {
  CommunityPanelPending,
  EarnPanelPending,
  GiftsPanelPending,
  GoalsPanelPending,
  StatementPanelPending,
} from './WalletPanelPending';

import { WALLET_TABS, type WalletTab } from '@/lib/economy/wallet-tabs';
export { WALLET_TABS, type WalletTab };

const SavingsGoalsPanel = lazy(() => import('./SavingsGoalsPanel'));
const EarnPanel = lazy(() => import('./EarnPanel'));
const StatementPanel = lazy(() => import('./StatementPanel'));
const CommunityGoalsPanel = lazy(() => import('./CommunityGoalsPanel'));
const ScheduledGiftsPanel = lazy(() => import('./ScheduledGiftsPanel'));

/** Each tab's chunk, warmed once the page is idle so a tab switch rarely waits for code. */
const PANEL_CHUNKS = [
  () => import('./SavingsGoalsPanel'),
  () => import('./EarnPanel'),
  () => import('./StatementPanel'),
  () => import('./CommunityGoalsPanel'),
  () => import('./ScheduledGiftsPanel'),
];

/** The tab's own loading view (WalletPanelPending.tsx): the same while its chunk loads as while its data does. */
function PanelFallback({ tab }: { tab: WalletTab }) {
  switch (tab) {
    case 'goals':
      return <GoalsPanelPending />;
    case 'earn':
      return <EarnPanelPending />;
    case 'statement':
      return <StatementPanelPending />;
    case 'community':
      return <CommunityPanelPending />;
    case 'gifts':
      return <GiftsPanelPending />;
  }
}

export function WalletPage({
  tab,
  onTabChange,
}: {
  tab: WalletTab;
  onTabChange: (tab: WalletTab) => void;
}) {
  const { t, i18n } = useTranslation('f-economy-plus');
  const { t: tl } = useTranslation('spending-budget');
  const { data: session, isPending } = useSession();
  const signedIn = !!session && !isPending;
  // A self-excluded member is not pointed at the coin games (W8).
  const riskHidden = useRiskSurfacesHidden();
  // The session can still be resolving on the first paint. The header, the tab strip and the tab's loading view render
  // meanwhile (they used to wait behind two blocks); only a signed-out answer swaps them for the sign-in prompt.
  const arrival = useArrival(!isPending);

  useEffect(() => {
    if (!signedIn) return;
    return whenIdle(() => {
      for (const load of PANEL_CHUNKS) void orFallback(load, null, { source: 'wallet:warm-tabs' });
    });
  }, [signedIn]);

  // A tab's rows are warmed before it is picked (the strip calls this on idle for the nearest tabs, and on hover, focus
  // or press), so the switch finds them there. Signed out there is nothing to read.
  const qc = useQueryClient();
  const prefetchTab = (id: string) => {
    if (signedIn) prefetchWalletTab(qc, id);
  };

  // Seeded by the /wallet loader, so the balance is in the first paint.
  const { data: balance } = useQuery({ ...walletBalanceQuery(), enabled: signedIn });
  // The monthly budget, when one is set. A failed read just leaves the line out.
  const { data: limits } = useQuery({ ...playLimitsQuery(), enabled: signedIn });
  const budget = limits?.spendBudget;

  const tabs: TabItem[] = [
    { id: 'goals', label: t('wallet-tab-goals', { defaultValue: 'Goals' }), icon: Target },
    { id: 'earn', label: t('wallet-tab-earn', { defaultValue: 'Earn' }), icon: Sparkles },
    {
      id: 'statement',
      label: t('wallet-tab-statement', { defaultValue: 'Statement' }),
      icon: Receipt,
    },
    {
      id: 'community',
      label: t('wallet-tab-community', { defaultValue: 'Community' }),
      icon: Flag,
    },
    { id: 'gifts', label: t('wallet-tab-gifts', { defaultValue: 'Gifts' }), icon: Gift },
  ];

  return (
    <PageLayout
      title={t('wallet-title', { defaultValue: 'Wallet' })}
      description={t('wallet-subtitle', {
        defaultValue: 'Your coins, goals, monthly statements, community pots and gifts.',
      })}
    >
      {!signedIn && !isPending ? (
        <SignedOutPrompt
          className={arrival}
          icon={Wallet}
          title={t('wallet-signed-out', { defaultValue: 'Sign in to open your wallet' })}
          callbackURL="/wallet"
        />
      ) : (
        <div>
          <div className="flex flex-wrap items-center justify-between gap-3 p-4">
            <div>
              <p className="text-xs text-site-text-muted">
                {t('wallet-balance', { defaultValue: 'Balance' })}
              </p>
              <p className="mt-0.5 flex items-center gap-2 text-2xl font-semibold tabular-nums text-site-text">
                <CoinIcon className="size-6" />
                {isPending ? (
                  <Skeleton
                    className="h-6 w-20"
                    role="status"
                    aria-label={t('wallet-balance-loading', { defaultValue: 'Loading your balance…' })}
                  />
                ) : (
                  <span className={arrival}>{balance ? balance.coins.toLocaleString(i18n.language) : '—'}</span>
                )}
              </p>
              {budget && budget.monthlySpendCap !== null && (
                <div className="mt-2 w-56 max-w-full space-y-1">
                  <SpendBudgetMeter
                    spent={budget.spentThisMonth}
                    cap={budget.monthlySpendCap}
                    month={budget.month}
                    caption={false}
                  />
                  <p className="t-meta">
                    {tl('left-this-month', {
                      defaultValue: '{{left}} of {{cap}} left this month',
                      left: Math.max(0, budget.monthlySpendCap - budget.spentThisMonth).toLocaleString(
                        i18n.language,
                      ),
                      cap: budget.monthlySpendCap.toLocaleString(i18n.language),
                    })}
                  </p>
                </div>
              )}
            </div>
            <div className="flex flex-wrap gap-2">
              <Button asChild variant="default" size="sm">
                <Link to="/store" search={{ tab: 'daily' }}>
                  <Store /> {t('wallet-link-store', { defaultValue: 'Store' })}
                </Link>
              </Button>
              {riskHidden ? null : (
                <Button asChild variant="default" size="sm">
                  <Link to="/predictions">
                    <TrendingUp /> {t('wallet-link-play', { defaultValue: 'Play & predict' })}
                  </Link>
                </Button>
              )}
            </div>
          </div>

          <PageTabs
            tabs={tabs}
            value={tab}
            onChange={(id) => onTabChange(id as WalletTab)}
            prefetch={prefetchTab}
            idBase="wallet"
            aria-label={t('wallet-title', { defaultValue: 'Wallet' })}
          />

          <div role="tabpanel" id={`wallet-panel-${tab}`} aria-labelledby={`wallet-tab-${tab}`}>
            {/* Each panel fades its own rows in, after a fallback that is its own loading view. */}
            {isPending ? (
              <PanelFallback tab={tab} />
            ) : (
              <ArrivalSuspense wrap={false} fallback={<PanelFallback tab={tab} />}>
                {tab === 'goals' && <SavingsGoalsPanel />}
                {tab === 'earn' && <EarnPanel />}
                {tab === 'statement' && <StatementPanel />}
                {tab === 'community' && <CommunityGoalsPanel />}
                {tab === 'gifts' && <ScheduledGiftsPanel />}
              </ArrivalSuspense>
            )}
          </div>
        </div>
      )}
    </PageLayout>
  );
}
