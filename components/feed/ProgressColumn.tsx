/* eslint-disable local/no-adhoc-spinner -- in-button busy icon or inline status: <Spinner> renders role="status" and would join the control accessible name */
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState, useCallback } from'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { battlepassQuery, progressSummaryQuery } from '@/lib/progress.queries';
import { useTranslation } from'react-i18next';
import { toast } from '@/lib/toast';
import {
 Loader2,
 Zap,
 Target,
 Trophy,
 Lock,
 Check,
 Gift,
 Sparkles,
 CalendarDays,
 CalendarRange,
 Crown,
} from'lucide-react';
import { CoinIcon } from'@/components/ui/CoinIcon';
import { Button } from'@/components/ui/button';
import { Spinner } from'@/components/ui/spinner';
import { EmptyState } from'@/components/ui/empty-state';
import { ColumnHeader } from'./ColumnHeader';
import { api } from'@/lib/contract/client';
import {
 claimBattlePassTierApi,
 claimQuestApi,
 unlockBattlePassApi,
 type QuestView,
} from'@/lib/battlepass/battlepass.contract';
import type { PassReward, PassTier } from '@/lib/battlepass/season';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export function ProgressColumn({ hideHeader = false }: { hideHeader?: boolean } = {}) { const fmt = useLocaleFormat(); 
 const { t } = useTranslation('feed');
 const refusalText = useRefusalText();
 const queryClient = useQueryClient();
 const progressQ = useQuery(progressSummaryQuery());
 const passQ = useQuery(battlepassQuery());
 const data = progressQ.data ?? null;
 const pass = passQ.data ?? null;
 const loading = progressQ.isPending || passQ.isPending;
 const [busy, setBusy] = useState<string | null>(null);
 // Steel M9: progress fetched here replaces the spinner.
 const arrival = useArrival(!loading);

 // After a claim: refetch both from the API.
 const load = useCallback(
 () => queryClient.invalidateQueries({ queryKey: ['progress'] }),
 [queryClient],
 );

 async function claimQuest(id: string) {
 setBusy(`q:${id}`);
 try {
 await api(claimQuestApi, { params: { id } });
 await load();
 } catch {
 // A refused claim leaves the list as it is.
 } finally {
 setBusy(null);
 }
 }

 async function claimTier(tier: number, track:'free'|'paid') {
 setBusy(`t:${tier}:${track}`);
 try {
 await api(claimBattlePassTierApi, { body: { tier, track } });
 await load();
 } catch {
 // A refused claim leaves the track as it is.
 } finally {
 setBusy(null);
 }
 }

 async function unlockPremium() {
 setBusy('unlock');
 try {
 await api(unlockBattlePassApi);
 await load();
 } catch (e) {
 const message = refusalText.maybe(e);
 if (message) toast.error(message);
 } finally {
 setBusy(null);
 }
 }

 // The column's own title is there from the first frame; only its body waits.
 if (loading) {
 return (
 <>
 {!hideHeader && <ColumnHeader icon={Zap} title={t('progress-heading', { defaultValue:'Progress'})} />}
 <div className="flex justify-center px-4 pt-4 pb-12">
 <Spinner />
 </div>
 </>
 );
 }
 if (!data) {
 return (
 <EmptyState
 className={arrival}
 description={t('could-not-load-progress', { defaultValue:'Could not load progress.'})}
 />
 );
 }

 const lvl = data.level;
 const lvlPct = Math.round(Math.min(100, lvl.progress * 100));
 const daily = data.quests.filter((q) => q.period ==='daily');
 const weekly = data.quests.filter((q) => q.period ==='weekly');

 return (
 <div className={arrival}>
 {/* hideHeader === embedded in /progress, which supplies the page
 header (and the drawer button) itself. */}
 {!hideHeader && (
 <ColumnHeader icon={Zap} title={t('progress-heading', { defaultValue:'Progress'})} />
 )}

 <div className="space-y-6 pt-4 pb-12">
 {/* Level card */}
 <section className="py-5">
 <div className="flex items-center justify-between gap-3">
 <div className="flex items-center gap-3">
 <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-site bg-site-accent/15 text-site-accent">
 <span className="text-lg font-semibold">{lvl.level}</span>
 </div>
 <div>
 <p className="text-sm font-semibold text-site-text">
 {t('level-number', { level: lvl.level, defaultValue:'Level {{level}}'})}
 </p>
 <p className="text-xs text-site-text-muted">
 {t('total-xp', { xp: fmt.number(lvl.xp), defaultValue:'{{xp}} total XP'})}
 </p>
 </div>
 </div>
 <div className="inline-flex items-center gap-2 rounded-site-sm bg-site-bg px-3 py-1.5 text-sm font-semibold text-site-text">
 <CoinIcon className="h-4 w-4"/>
 {fmt.number(data.coins)}
 </div>
 </div>
 <div className="mt-3">
 <div className="h-2.5 w-full overflow-hidden rounded-full bg-site-bg">
 <div
 className="h-full w-full rounded-full bg-site-accent origin-left transition-transform duration-site-slow"
 style={{ transform: `scaleX(${lvlPct / 100})`}}
 />
 </div>
 <p className="mt-2 text-xs text-site-text-muted">
 {t('xp-to-next-level', {
 xpIntoLevel: fmt.number(lvl.xpIntoLevel),
 xpForNextLevel: fmt.number(lvl.xpForNextLevel),
 nextLevel: lvl.level + 1,
 defaultValue:'{{xpIntoLevel}} / {{xpForNextLevel}} XP to level {{nextLevel}}',
 })}
 </p>
 </div>
 </section>

 {/* Quests */}
 <QuestSection
 title={t('daily-quests', { defaultValue:'Daily quests'})}
 icon={CalendarDays}
 quests={daily}
 busy={busy}
 onClaim={claimQuest}
 />
 <QuestSection
 title={t('weekly-quests', { defaultValue:'Weekly quests'})}
 icon={CalendarRange}
 quests={weekly}
 busy={busy}
 onClaim={claimQuest}
 />

 {/* Battle pass */}
 {pass && (
 <section>
 <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
 <div className="flex items-center gap-2">
 <Trophy className="h-4 w-4 text-site-accent"/>
 <h2 className="text-sm font-semibold text-site-text">{pass.season.name}</h2>
 </div>
 {pass.premium ? (
 <span className="inline-flex items-center gap-1 rounded-full bg-site-warning/15 px-3 py-1 text-xs font-semibold text-site-warning">
 <Crown className="h-3.5 w-3.5"/>{''}
 {t('premium-unlocked', { defaultValue:'Premium unlocked'})}
 </span>
 ) : (
 <Button
 size="sm"
 variant="default"
 disabled={busy ==='unlock'}
 onClick={unlockPremium}
 >
 {busy ==='unlock'? (
 <Loader2 className="h-3.5 w-3.5 animate-spin"/>
 ) : (
 <Crown className="h-3.5 w-3.5"/>
 )}
 {t('unlock-premium', { defaultValue:'Unlock premium'})}
 <span className="inline-flex items-center gap-1">
 <CoinIcon className="h-3.5 w-3.5"/>
 {fmt.number(pass.season.premiumPrice)}
 </span>
 </Button>
 )}
 </div>
 <p className="mb-3 text-xs text-site-text-muted">
 {t('tier-progress', {
 currentTier: pass.currentTier,
 totalTiers: pass.tiers.length,
 seasonXp: fmt.number(pass.seasonXp),
 defaultValue:'Tier {{currentTier}} / {{totalTiers}} · {{seasonXp}} season XP',
 })}
 </p>

 <div>
 {pass.tiers.map((t) => (
 <TierRow
 key={t.tier}
 tier={t}
 reached={pass.currentTier >= t.tier}
 premiumUnlocked={pass.premium}
 claimedFree={pass.claimedFree.includes(t.tier)}
 claimedPaid={pass.claimedPaid.includes(t.tier)}
 busy={busy}
 onClaim={claimTier}
 />
 ))}
 </div>
 </section>
 )}
 </div>
 </div>
 );
}

function QuestSection({
 title,
 icon: Icon,
 quests,
 busy,
 onClaim,
}: {
 title: string;
 icon: typeof Target;
 quests: QuestView[];
 busy: string | null;
 onClaim: (id: string) => void;
}) {
 const { t } = useTranslation('feed');
 if (quests.length === 0) return null;
 return (
 <section>
 <h2 className="site-section-label mb-3 flex items-center gap-2">
 <Icon className="h-3.5 w-3.5"/> {title}
 </h2>
 <div>
 {quests.map((q) => {
 const pct = Math.min(100, Math.round((q.progress / q.target) * 100));
 // Goal-gradient (Clark Hull, 1932): effort rises as the goal gets close, so
 // the last third says how few are left instead of only "x / y".
 const remaining = Math.max(0, q.target - q.progress);
 const nearGoal = remaining > 0 && q.progress > 0 && remaining <= Math.ceil(q.target / 3);
 return (
 <div
 key={q.id}
 className="rule-row flex items-start gap-3 py-3"
 >
 <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-site-sm bg-site-accent/12 text-site-accent">
 <Target className="h-4 w-4"/>
 </div>
 <div className="min-w-0 flex-1">
 <p className="text-sm font-semibold text-site-text">{q.name}</p>
 <p className="mt-1 text-xs text-site-text-muted">{q.description}</p>
 <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-site-bg">
 <div
 className="h-full rounded-full bg-site-accent"
 style={{ width: `${pct}%`}}
 />
 </div>
 <div className="mt-2 flex items-center gap-2 text-xs text-site-text-muted">
 <span>
 {Math.min(q.progress, q.target)} / {q.target}
 </span>
 {nearGoal && (
 <span className="font-medium text-site-text">
 {t('quest-to-go', {
 defaultValue_one: '{{count}} to go',
 defaultValue: '{{count}} to go',
 count: remaining,
 })}
 </span>
 )}
 <span aria-hidden>·</span>
 <span className="inline-flex items-center gap-1">
 <Zap className="h-3 w-3 text-site-accent"/> {q.xp}
 </span>
 {q.coins > 0 && (
 <span className="inline-flex items-center gap-1">
 <CoinIcon className="h-3 w-3"/> {q.coins}
 </span>
 )}
 </div>
 </div>
 <div className="shrink-0 self-center">
 {q.claimed ? (
 <span className="inline-flex items-center gap-1 text-xs font-semibold text-site-text-muted">
 <Check className="h-3.5 w-3.5"/> {t('claimed', { defaultValue:'Claimed'})}
 </span>
 ) : (
 <Button
 size="sm"
 variant={q.completed ?'default':'default'}
 disabled={!q.completed || busy === `q:${q.id}`}
 onClick={() => onClaim(q.id)}
 >
 {busy === `q:${q.id}`? (
 <Loader2 className="h-3.5 w-3.5 animate-spin"/>
 ) : (
 <Gift className="h-3.5 w-3.5"/>
 )}
 {t('claim', { defaultValue:'Claim'})}
 </Button>
 )}
 </div>
 </div>
 );
 })}
 </div>
 </section>
 );
}

function RewardChip({ reward }: { reward: PassReward | null }) {
 if (!reward) {
 return <span className="text-xs text-site-text-muted">—</span>;
 }
 const Icon = reward.type ==='coins'? CoinIcon : reward.type ==='xp'? Zap : Sparkles;
 return (
 <span className="inline-flex items-center gap-1 text-xs font-medium text-site-text">
 <Icon className="h-3.5 w-3.5 text-site-accent"/>
 {reward.label}
 </span>
 );
}

function TierRow({
 tier,
 reached,
 premiumUnlocked,
 claimedFree,
 claimedPaid,
 busy,
 onClaim,
}: {
 tier: PassTier;
 reached: boolean;
 premiumUnlocked: boolean;
 claimedFree: boolean;
 claimedPaid: boolean;
 busy: string | null;
 onClaim: (tier: number, track:'free'|'paid') => void;
}) {
 const { t } = useTranslation('feed');
 return (
 <div
 className={`rule-row grid grid-cols-[auto_1fr_1fr] items-center gap-3 py-3 ${
 reached ?'':'opacity-70'
 }`}
 >
 <div
 className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-site-sm text-sm font-semibold ${
 reached ?'bg-site-accent/15 text-site-accent':'bg-site-surface text-site-text-muted'
 }`}
 >
 {tier.tier}
 </div>

 {/* Free track */}
 <TierCell
 label={t('free-track', { defaultValue:'Free'})}
 reward={tier.free}
 reached={reached}
 claimed={claimedFree}
 locked={false}
 busyKey={`t:${tier.tier}:free`}
 busy={busy}
 onClaim={() => onClaim(tier.tier,'free')}
 />

 {/* Premium track */}
 <TierCell
 label={t('premium-track', { defaultValue:'Premium'})}
 reward={tier.premium}
 reached={reached}
 claimed={claimedPaid}
 locked={!premiumUnlocked}
 busyKey={`t:${tier.tier}:paid`}
 busy={busy}
 onClaim={() => onClaim(tier.tier,'paid')}
 premium
 />
 </div>
 );
}

function TierCell({
 label,
 reward,
 reached,
 claimed,
 locked,
 busyKey,
 busy,
 onClaim,
 premium,
}: {
 label: string;
 reward: PassReward | null;
 reached: boolean;
 claimed: boolean;
 locked: boolean;
 busyKey: string;
 busy: string | null;
 onClaim: () => void;
 premium?: boolean;
}) {
 const { t } = useTranslation('feed');
 const canClaim = reached && !claimed && !locked && !!reward;
 return (
 <div className="min-w-0">
 <p
 className={`mb-1 inline-flex items-center gap-1 text-xs font-semibold ${
 premium ?'text-site-warning':'text-site-text-muted'
 }`}
 >
 {premium && <Crown className="h-3 w-3"/>}
 {label}
 </p>
 <div className="flex items-center justify-between gap-2">
 <RewardChip reward={reward} />
 {reward &&
 (claimed ? (
 <Check className="h-4 w-4 shrink-0 text-site-text-muted"/>
 ) : locked ? (
 <Lock className="h-4 w-4 shrink-0 text-site-text-muted"/>
 ) : canClaim ? (
 <Button
 size="sm"
 variant={premium ?'default':'default'}
 disabled={busy === busyKey}
 onClick={onClaim}
 className="h-7 gap-1 px-2 text-xs"
 >
 {busy === busyKey ? (
 <Loader2 className="h-3 w-3 animate-spin"/>
 ) : (
 <Gift className="h-3 w-3"/>
 )}
 {t('claim', { defaultValue:'Claim'})}
 </Button>
 ) : null)}
 </div>
 </div>
 );
}
