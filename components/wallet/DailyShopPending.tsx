/**
 * The store's Daily tab before its data arrives: the pieces of components/wallet/DailyShopPanel.tsx that need no
 * request. Today's items are a pure function of the UTC date and the catalog (lib/shop/daily-shop.ts), so the rows are
 * the real ones; only whether the member owns each, and so which buttons it has, waits for the server. The heading, the
 * countdown, the bundle line and the loadouts form are the real chrome.
 *
 * Shared by the panel's own loading branch and the Suspense fallback in DailyTab.tsx (which must not import the panel's
 * chunk); the store route already carries the shop catalog, so drawing the rows here costs it nothing.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { CoinAmount } from '@/components/shop/CoinAmount';
import { ItemPicture } from '@/components/shop/ItemPicture';
import { RarityMark } from '@/components/shop/RarityMark';
import { getShopItem } from '@/lib/shop/catalog';
import {
  BUNDLE_DISCOUNT_PCT,
  BUNDLE_SIZE,
  dailyFeaturedIds,
  nextRotationAt,
  utcDateKey,
  type DailyShopItem,
} from '@/lib/shop/daily-shop';

/** Today's featured items as the daily-shop API would list them, minus ownership. */
function useTodaysItems(): Omit<DailyShopItem, 'owned'>[] {
  return useMemo(() => {
    const out: Omit<DailyShopItem, 'owned'>[] = [];
    for (const id of dailyFeaturedIds(utcDateKey(new Date()))) {
      const item = getShopItem(id);
      if (!item) continue;
      const { kind, name, description, price, rarity, data } = item;
      out.push({ id, kind, name, description, price, rarity, data });
    }
    return out;
  }, []);
}

/** Isolated so its once-a-second tick re-renders nothing but this label. */
export function Countdown({ to, onElapsed }: { to: string; onElapsed?: () => void }) {
  const { t } = useTranslation('f-economy-plus');
  const end = new Date(to).getTime();
  const [left, setLeft] = useState(() => Math.max(0, end - Date.now()));
  const fired = useRef(false);
  const elapsed = useRef(onElapsed);
  useEffect(() => {
    elapsed.current = onElapsed;
  });

  useEffect(() => {
    fired.current = false;
    const tick = () => {
      const ms = Math.max(0, end - Date.now());
      setLeft(ms);
      if (ms === 0 && !fired.current) {
        fired.current = true;
        elapsed.current?.();
      }
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [end]);

  const total = Math.floor(left / 1000);
  const hh = String(Math.floor(total / 3600)).padStart(2, '0');
  const mm = String(Math.floor((total % 3600) / 60)).padStart(2, '0');
  const ss = String(total % 60).padStart(2, '0');
  return (
    <p className="t-meta">
      {t('daily-rotates', {
        defaultValue: 'Rotates in',
      })}{' '}
      <time className="text-site-text" dateTime={`PT${total}S`}>{`${hh}:${mm}:${ss}`}</time>
    </p>
  );
}

/** The section's heading row: title, lead and the countdown to the next rotation. */
export function DailyShopHead({ rotatesAt, onElapsed }: { rotatesAt: string; onElapsed?: () => void }) {
  const { t } = useTranslation('f-economy-plus');
  return (
    <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-1">
      <div className="min-w-0">
        <h2 id="daily-title" className="t-heading">
          {t('daily-title', {
            defaultValue: "Today's featured items",
          })}
        </h2>
        <p className="t-body mt-1 text-site-text-muted">
          {t('daily-lead', {
            defaultValue: 'A new set every day at midnight UTC. Each item stays in the shop at the same price.',
          })}
        </p>
      </div>
      <Countdown to={rotatesAt} onElapsed={onElapsed} />
    </div>
  );
}

/** An item's picture and its three lines, the same in a loaded row and a pending one. */
export function DailyItemBody({ item }: { item: Omit<DailyShopItem, 'owned'> }) {
  return (
    <>
      <ItemPicture kind={item.kind} art={item.data} size="thumb" className="w-16" />
      <div className="min-w-40 flex-1">
        <p className="t-body truncate font-medium text-site-text">{item.name}</p>
        <p className="t-meta flex items-center gap-2">
          <RarityMark rarity={item.rarity} />
          <CoinAmount amount={item.price} />
        </p>
        <p className="t-body line-clamp-2 text-site-text-muted">{item.description}</p>
      </div>
    </>
  );
}

/** Two loadout rows while the saved loadouts load. */
export function LoadoutRowsPending() {
  return (
    <ul className="border-t border-site-border" aria-hidden>
      {[0, 1].map((i) => (
        <li key={i} className="flex flex-wrap items-center gap-3 border-b border-site-border py-3">
          <div className="min-w-40 flex-1">
            <SkeletonText variant="t-body" widths={['30%']} />
            <SkeletonText variant="t-body" widths={['65%']} />
          </div>
          <Skeleton className="h-9 w-16 pointer-coarse:h-11" />
          <Skeleton className="size-9 pointer-coarse:size-11" />
        </li>
      ))}
    </ul>
  );
}

/** Today's items section before the daily-shop response: real items, real chrome, skeleton actions. */
export function DailyItemsPending({ signedIn }: { signedIn: boolean }) {
  const { t } = useTranslation('f-economy-plus');
  const items = useTodaysItems();
  const rotatesAt = useMemo(() => nextRotationAt(new Date()).toISOString(), []);
  return (
    <section aria-labelledby="daily-title" className="flex flex-col gap-4">
      <DailyShopHead rotatesAt={rotatesAt} />

      <div className="flex flex-wrap items-center justify-between gap-3 border-y border-site-border py-3">
        <div className="min-w-0">
          <p className="t-body font-medium text-site-text">
            {t('bundle-line', {
              defaultValue: 'Bundle any {{size}} and save {{pct}}%',
              size: BUNDLE_SIZE,
              pct: BUNDLE_DISCOUNT_PCT,
            })}
          </p>
          <p className="t-body text-site-text-muted">
            {t('bundle-hint-add', {
              defaultValue: 'Add items below to build a bundle.',
            })}
          </p>
        </div>
        {signedIn ? (
          <Button variant="primary" disabled>
            {t('bundle-buy', {
              defaultValue: 'Buy bundle',
            })}
          </Button>
        ) : (
          <Button asChild variant="primary">
            <a href="/login">
              {t('daily-sign-in', {
                defaultValue: 'Sign in to buy',
              })}
            </a>
          </Button>
        )}
      </div>

      <ul className="-mt-4" role="status" aria-label={t('daily-loading', { defaultValue: "Loading today's shop…" })}>
        {items.map((item) => (
          <li key={item.id} className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-site-border py-3">
            <DailyItemBody item={item} />
            {signedIn ? (
              <div className="flex shrink-0 flex-wrap items-center gap-2" aria-hidden>
                <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
                <Skeleton className="h-9 w-36 pointer-coarse:h-11" />
                <Skeleton className="h-9 w-14 pointer-coarse:h-11" />
              </div>
            ) : null}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The loadouts section before its list arrives: the real heading and form (disabled), skeleton rows. */
export function LoadoutsPending() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <section aria-labelledby="loadouts-title" className="flex flex-col gap-4">
      <LoadoutsHead />
      <div className="flex flex-wrap items-center gap-2">
        <Input
          disabled
          placeholder={t('lo-name', {
            defaultValue: 'Name this loadout',
          })}
          aria-label={t('lo-name', {
            defaultValue: 'Name this loadout',
          })}
          className="min-w-48 flex-1"
        />
        <Button variant="default" disabled>
          {t('lo-save', {
            defaultValue: 'Save current look',
          })}
        </Button>
      </div>
      <LoadoutRowsPending />
    </section>
  );
}

/** The whole tab while its chunk loads (DailyTab.tsx's Suspense fallback). */
export function DailyShopPending({ signedIn }: { signedIn: boolean }) {
  return (
    <div className="flex flex-col gap-10 pt-4">
      <DailyItemsPending signedIn={signedIn} />
      {signedIn ? <LoadoutsPending /> : null}
    </div>
  );
}

/** The loadouts section's heading and lead. */
export function LoadoutsHead() {
  const { t } = useTranslation('f-economy-plus');
  return (
    <div>
      <h2 id="loadouts-title" className="t-heading">
        {t('lo-title', {
          defaultValue: 'Your loadouts',
        })}
      </h2>
      <p className="t-body mt-1 text-site-text-muted">
        {t('lo-lead', {
          defaultValue: 'Save the look you are wearing now, then switch back to it later.',
        })}
      </p>
    </div>
  );
}
