/**
 * The wallet tabs before their data (components/wallet/WalletPage.tsx). Each panel draws its own static chrome (the
 * intro, the headings, the vault's controls) for real and holds the rows' shape with skeletons; the same pending view
 * is the tab's Suspense fallback while its chunk loads, so opening a tab swaps nothing until the data lands.
 *
 * Kept out of the panels' lazy chunks on purpose: WalletPage imports this statically for its fallbacks.
 */
import { useTranslation } from 'react-i18next';
import { PiggyBank, Sparkles } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Switch } from '@/components/ui/switch';
import GiftingLinks from '@/components/gifting/GiftingLinks';
import { StatementPanelPending } from './StatementFigures';

/** The switch is drawn disabled at its default until the stake loads; it changes nothing. */
const noop = () => undefined;

export { StatementPanelPending };

/** The goals tab's intro: static, so it never waits. */
export function GoalsIntro() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <p className="px-1 text-sm text-site-text-muted">
      {t('goals-intro', {
        defaultValue:
          'Pick something you want and watch your balance close in on it. Goals never lock your coins — they just show how far away you are.',
      })}
    </p>
  );
}

/** Goal rows: a ring-sized circle, the title, the coin line and the estimate. */
export function GoalRowsPending({ label, rows = 2 }: { label: string; rows?: number }) {
  return (
    <ul className="space-y-3" role="status" aria-label={label}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} aria-hidden className="flex items-center gap-4 p-4">
          <Skeleton className="size-[72px] shrink-0 rounded-full" />
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-body" widths={['45%']} />
            <SkeletonText variant="t-meta" widths={['30%']} className="mt-0.5" />
            <SkeletonText variant="t-meta" widths={['70%']} className="mt-1" />
          </div>
          <Skeleton className="size-9 shrink-0 pointer-coarse:size-11" />
        </li>
      ))}
    </ul>
  );
}

export function GoalsPanelPending() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <div className="space-y-3 px-3 pb-12">
      <GoalsIntro />
      <GoalRowsPending label={t('goals-loading', { defaultValue: 'Loading your goals…' })} />
    </div>
  );
}

/** The community tab's intro: static, so it never waits. */
export function CommunityIntro() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <p className="px-1 text-sm text-site-text-muted">
      {t('cg-intro', {
        defaultValue:
          'Pool coins with everyone toward something for the whole site. All or nothing: if a goal misses its deadline, every pledge is refunded in full.',
      })}
    </p>
  );
}

/** Community goal rows in GoalCard's shape: title and unlock line with the badge, the bar and its caption, the pledge form. */
export function CommunityGoalRowsPending({ label, rows = 2 }: { label: string; rows?: number }) {
  return (
    <ul className="space-y-3" role="status" aria-label={label}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} aria-hidden className="space-y-3 p-4">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0 flex-1">
              <SkeletonText variant="t-heading" widths={['50%']} />
              <SkeletonText variant="t-meta" widths={['35%']} className="mt-0.5" />
            </div>
            <Skeleton className="h-5 w-12 rounded-full" />
          </div>
          <SkeletonText variant="t-body" widths={['85%']} />
          <div>
            <Skeleton className="h-2.5 w-full rounded-full" />
            <div className="mt-1.5 flex justify-between gap-2">
              <SkeletonText variant="t-meta" widths={['8rem']} />
              <SkeletonText variant="t-meta" widths={['10rem']} />
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Skeleton className="h-10 min-w-0 flex-1" />
            <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
          </div>
        </li>
      ))}
    </ul>
  );
}

export function CommunityPanelPending() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <div className="space-y-3 px-3 pb-12">
      <CommunityIntro />
      <CommunityGoalRowsPending label={t('cg-loading', { defaultValue: 'Loading community goals…' })} />
    </div>
  );
}

/** Gift rows: the icon block and the two lines of a received or scheduled gift. */
export function GiftRowsPending({ label, rows = 2 }: { label: string; rows?: number }) {
  return (
    <ul className="space-y-3" role="status" aria-label={label}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} aria-hidden className="flex items-center gap-3 p-4">
          <Skeleton className="size-5 shrink-0" />
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-body" widths={['40%']} />
            <SkeletonText variant="t-meta" widths={['60%']} />
          </div>
        </li>
      ))}
    </ul>
  );
}

/** The gifts tab while its chunk loads: both headings, the send form's frame and the gifting links. */
export function GiftsPanelPending() {
  const { t } = useTranslation('f-economy-plus');
  const label = t('gifts-loading', { defaultValue: 'Loading your gifts…' });
  return (
    <div className="space-y-4 px-3 pb-12">
      <section className="space-y-3">
        <h2 className="site-section-label px-1">{t('gifts-for-you', { defaultValue: 'Gifts for you' })}</h2>
        <GiftRowsPending label={label} />
      </section>
      <section className="space-y-3">
        <h2 className="site-section-label px-1">{t('gifts-send', { defaultValue: 'Send a gift' })}</h2>
        <div className="space-y-3 p-4" aria-hidden>
          <Skeleton className="h-10 w-full" />
          <Skeleton className="h-10 w-full" />
          <div className="space-y-1">
            <SkeletonText variant="t-label" widths={['6rem']} />
            <Skeleton className="h-10 w-full" />
          </div>
          <Skeleton className="h-28 w-full" />
          <div className="flex flex-wrap items-center justify-between gap-2">
            <SkeletonText variant="t-meta" widths={['16rem']} />
            <Skeleton className="h-9 w-28 pointer-coarse:h-11" />
          </div>
        </div>
      </section>
      <GiftingLinks />
      <section className="space-y-3">
        <h2 className="site-section-label px-1">{t('gifts-sent', { defaultValue: 'Gifts you scheduled' })}</h2>
        <GiftRowsPending label={label} />
      </section>
    </div>
  );
}

/** The daily wheel's heading. */
export function WheelHead() {
  const { t } = useTranslation('feed');
  return (
    <div className="mb-3 flex items-center gap-2">
      <Sparkles className="h-4 w-4 text-site-accent" aria-hidden />
      <h2 className="text-sm font-semibold text-site-text">{t('daily-wheel', { defaultValue: 'Daily wheel' })}</h2>
    </div>
  );
}

/** The wheel before its state: the heading, the wheel's disc and the button's place. */
export function WheelPending() {
  const { t } = useTranslation('feed');
  return (
    <section className="relative py-5">
      <WheelHead />
      <div
        className="flex flex-col items-center gap-4"
        role="status"
        aria-label={t('wheel-loading', { defaultValue: 'Loading the daily wheel…' })}
      >
        <Skeleton className="size-56 rounded-full" aria-hidden />
        <Skeleton className="h-9 w-32 pointer-coarse:h-11" aria-hidden />
      </div>
    </section>
  );
}

/** The vault's heading row; the APR pill comes with the stake. */
export function VaultHead({ children }: { children?: React.ReactNode }) {
  const { t } = useTranslation('feed');
  return (
    <div className="mb-3 flex items-center justify-between">
      <div className="flex items-center gap-2">
        <PiggyBank className="h-4 w-4 text-site-accent" aria-hidden />
        <h2 className="text-sm font-semibold text-site-text">{t('coin-vault', { defaultValue: 'Coin vault' })}</h2>
      </div>
      {children}
    </div>
  );
}

/** The vault before the stake: the heading, three stat cells and the real controls, disabled. */
export function VaultPending() {
  const { t } = useTranslation('feed');
  return (
    <section className="py-5">
      <VaultHead>
        <Skeleton className="h-5 w-20 rounded-full" aria-hidden />
      </VaultHead>
      <div
        className="grid grid-cols-2 gap-2 text-center sm:grid-cols-3"
        role="status"
        aria-label={t('vault-loading', { defaultValue: 'Loading your vault…' })}
      >
        {[0, 1, 2].map((i) => (
          <div key={i} className="rounded-site-sm bg-site-bg p-2">
            <SkeletonText variant="t-body" widths={['50%']} lineClassName="justify-center" />
            <SkeletonText variant="t-meta" widths={['35%']} lineClassName="justify-center" />
          </div>
        ))}
      </div>
      <div className="mt-3 flex items-center gap-2">
        <Input
          type="number"
          disabled
          placeholder={t('amount-placeholder', { defaultValue: 'Amount' })}
          aria-label={t('coins-aria-label', { defaultValue: 'Coins to stake or unstake' })}
        />
        <Button size="sm" variant="default" disabled>
          {t('stake', { defaultValue: 'Stake' })}
        </Button>
        <Button size="sm" variant="default" disabled>
          {t('unstake', { defaultValue: 'Unstake' })}
        </Button>
      </div>
      <div className="mt-3 flex items-center justify-between gap-2">
        <div className="min-w-0">
          <p id="stake-auto-reinvest-pending" className="text-xs font-semibold text-site-text">
            {t('auto-reinvest', { defaultValue: 'Auto-reinvest' })}
          </p>
          <p className="text-micro text-site-text-muted">
            {t('auto-reinvest-hint', { defaultValue: 'Interest compounds into your stake daily' })}
          </p>
        </div>
        <Switch checked={false} onCheckedChange={noop} disabled aria-labelledby="stake-auto-reinvest-pending" />
      </div>
    </section>
  );
}

export function EarnPanelPending() {
  return (
    <div className="divide-y divide-site-border">
      <WheelPending />
      <VaultPending />
    </div>
  );
}
