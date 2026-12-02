/* eslint-disable local/no-adhoc-spinner -- in-button busy icon or inline status: <Spinner> renders role="status" and would join the control accessible name */
import { useEffect, useState, useCallback } from'react';
import { useTranslation } from'react-i18next';
import { toast } from '@/lib/toast';
import { api } from '@/lib/contract/client';
import { getStakeApi } from '@/lib/staking/staking.contract';
import { Loader2, PiggyBank, TrendingUp } from'lucide-react';
import { Button } from'@/components/ui/button';
import { Switch } from'@/components/ui/switch';
import { Spinner } from'@/components/ui/spinner';
import { CoinIcon } from'@/components/ui/CoinIcon';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

interface Stake {
 principal: number;
 accrued: number;
 apr: number;
 autoReinvest: boolean;
 balance: number;
}

export function StakingCard() { const fmt = useLocaleFormat().number; 
 const { t } = useTranslation('feed');
 const [data, setData] = useState<Stake | null>(null);
 const [loading, setLoading] = useState(true);
 const [amount, setAmount] = useState('');
 const [busy, setBusy] = useState<string | null>(null);
 // Steel M9: the stake replaces the spinner.
 const arrival = useArrival(!loading);

 const load = useCallback(async () => {
 try {
 setData(await api(getStakeApi));
 } catch {
 // leave the card hidden
 }
 }, []);

 useEffect(() => {
 let active = true;
 (async () => {
 try {
 await load();
 } finally {
 if (active) setLoading(false);
 }
 })();
 return () => {
 active = false;
 };
 }, [load]);

 async function act(path: string, body: object, key: string) {
 setBusy(key);
 try {
 const res = await fetch(path, {
 method:'POST',
 credentials:'include',
 headers: {'Content-Type':'application/json'},
 body: JSON.stringify(body),
 });
 if (res.ok) {
 setAmount('');
 await load();
 } else {
 const b = await res.json().catch(() => ({}));
 if (b?.error) toast.error(b.error);
 }
 } finally {
 setBusy(null);
 }
 }

 if (loading) {
 return (
 <section className="py-5">
 <div className="flex justify-center py-4">
 <Spinner size={20} />
 </div>
 </section>
 );
 }
 if (!data) return null;

 const amt = parseInt(amount, 10);
 const validAmt = Number.isFinite(amt) && amt > 0;

 return (
 <section className={cn('py-5', arrival)}>
 <div className="mb-3 flex items-center justify-between">
 <div className="flex items-center gap-2">
 <PiggyBank className="h-4 w-4 text-site-accent"/>
 <h2 className="text-sm font-semibold text-site-text">{t("coin-vault", { defaultValue:"Coin vault"})}</h2>
 </div>
 <span className="inline-flex items-center gap-1 rounded-full bg-site-accent/15 px-2 py-0.5 text-xs font-semibold text-site-accent">
 <TrendingUp className="h-3 w-3"/> {(data.apr * 100).toFixed(0)}% APR
 </span>
 </div>

 <div className="grid grid-cols-2 gap-2 text-center sm:grid-cols-3">
 <div className="rounded-site-sm bg-site-bg p-2">
 <p className="inline-flex items-center gap-0.5 text-sm font-semibold text-site-text">
 <CoinIcon className="h-3.5 w-3.5"/> {fmt(data.principal)}
 </p>
 <p className="text-micro text-site-text-muted">{t("staked", { defaultValue:"Staked"})}</p>
 </div>
 <div className="rounded-site-sm bg-site-bg p-2">
 <p className="inline-flex items-center gap-0.5 text-sm font-semibold text-site-accent">
 <CoinIcon className="h-3.5 w-3.5"/> {fmt(data.accrued)}
 </p>
 <p className="text-micro text-site-text-muted">{t("interest", { defaultValue:"Interest"})}</p>
 </div>
 <div className="rounded-site-sm bg-site-bg p-2">
 <p className="inline-flex items-center gap-0.5 text-sm font-semibold text-site-text">
 <CoinIcon className="h-3.5 w-3.5"/> {fmt(data.balance)}
 </p>
 <p className="text-micro text-site-text-muted">{t("wallet", { defaultValue:"Wallet"})}</p>
 </div>
 </div>

 <div className="mt-3 flex items-center gap-2">
 <input
 type="number"
 min={1}
 value={amount}
 onChange={(e) => setAmount(e.target.value)}
 placeholder={t("amount-placeholder", { defaultValue:"Amount"})}
 aria-label={t("coins-aria-label", { defaultValue:"Coins to stake or unstake"})}
 className="surface-field border w-full rounded-site-sm px-2.5 py-1.5 text-sm text-site-text outline-none focus:border-site-accent"
 />
 <Button
 size="sm"
 variant="default"
 loading={busy ==='deposit'}
 disabled={!validAmt || busy !== null}
 onClick={() => act('/api/staking/deposit', { amount: amt },'deposit')}
 >
 {t("stake", { defaultValue:"Stake"})}
 </Button>
 <Button
 size="sm"
 variant="default"
 loading={busy ==='unstake'}
 disabled={!validAmt || busy !== null || amt > data.principal}
 onClick={() => act('/api/staking/withdraw', { amount: amt },'unstake')}
 >
 {t("unstake", { defaultValue:"Unstake"})}
 </Button>
 </div>
 <div className="mt-3 flex items-center justify-between gap-2">
 <div className="min-w-0">
 <p id="stake-auto-reinvest" className="text-xs font-semibold text-site-text">{t("auto-reinvest", { defaultValue:"Auto-reinvest"})}</p>
 <p className="text-micro text-site-text-muted">{t("auto-reinvest-hint", { defaultValue:"Interest compounds into your stake daily"})}</p>
 </div>
 <Switch
 checked={data.autoReinvest}
 disabled={busy !== null}
 aria-labelledby="stake-auto-reinvest"
 onCheckedChange={(on) => act('/api/staking/settings', { autoReinvest: on },'reinvest')}
 />
 </div>
 {data.accrued > 0 && (
 <button
 onClick={() => act('/api/staking/withdraw', { amount: 0 },'claim')}
 disabled={busy !== null}
 className="mt-2 inline-flex items-center gap-1 text-xs font-semibold text-site-accent underline underline-offset-2 hover:no-underline disabled:opacity-50"
 >
 {busy ==='claim'? <Loader2 className="h-3 w-3 animate-spin"/> : <CoinIcon className="h-3 w-3"/>}
 {t("claim-interest", { accrued: fmt(data.accrued), defaultValue:"Claim {{accrued}} interest"})}
 </button>
 )}
 </section>
 );
}
