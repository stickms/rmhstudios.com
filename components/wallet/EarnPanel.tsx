/**
 * The wallet's "Earn" tab: the coin wheel (lib/wheel), the same one as on Today, and the coin vault
 * (lib/staking). Both are coin features, so they moved here from /progress in
 * the 2026-11-19 consolidation. Lazy-loaded when the tab opens; the two sit on
 * one rule rather than in boxes (R3).
 */
import { WheelPanel } from '@/components/today/WheelPanel';
import { StakingCard } from './StakingCard';
import { WheelPending } from './WalletPanelPending';

export default function EarnPanel() {
  return (
    <div className="divide-y divide-site-border">
      <div className="td-scope py-8">
        <WheelPanel callbackURL="/wallet?tab=earn" pending={<WheelPending />} />
      </div>
      <StakingCard />
    </div>
  );
}
