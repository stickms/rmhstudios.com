import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Palette, Plus, Coins, Check, Sparkles, Eye } from 'lucide-react';

import { Cells } from '@/components/ui/rules';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Tabs } from '@/components/ui/tabs';
import { ViewTransitionLink } from '@/components/ui/ViewTransitionLink';
import { useThemeStore } from '@/stores/themeStore';
import { deriveAppliedTheme, type ThemeTokens, type UserThemeView } from '@/lib/themes/tokens';
import { ThemeEditor } from './ThemeEditor';
import { ThemeMiniShell } from './ThemeMiniShell';
import { SettingsPageBody, SettingsSection } from '@/components/settings/SettingsSection';
import { api, errorField } from '@/lib/contract/client';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { buyThemeApi, listMyThemesApi, themeShopApi } from '@/lib/themes/themes.contract';

function PriceChip({ coins }: { coins: number | null }) {
  if (coins == null) return null;
  return (
    <span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-site-bg-subtle px-2 py-0.5 text-xs font-semibold text-site-accent tabular-nums">
      <Coins className="h-3 w-3" aria-hidden />
      {coins}
    </span>
  );
}

export function ThemeStudio({
  initialMine,
  initialShop,
  initialOwned,
  signedIn,
  isMember,
}: {
  initialMine: UserThemeView[];
  initialShop: UserThemeView[];
  initialOwned: UserThemeView[];
  signedIn: boolean;
  isMember: boolean;
}) {
  const { t } = useTranslation('theme-studio');
  const refusalText = useRefusalText();
  const [mine, setMine] = useState(initialMine);
  const [shop, setShop] = useState(initialShop);
  const [owned, setOwned] = useState(initialOwned);
  const [editing, setEditing] = useState<UserThemeView | null | 'new'>(null);
  const [sort, setSort] = useState<'top' | 'new'>('top');
  const [sorting, setSorting] = useState(false);

  const ownsTheme = (id: string) =>
    owned.some((o) => o.id === id) || mine.some((m) => m.id === id);

  const applied = useThemeStore((s) => s.userTheme);
  const setUserTheme = useThemeStore((s) => s.setUserTheme);
  const setUserThemePreview = useThemeStore((s) => s.setUserThemePreview);

  async function refreshMine() {
    try {
      setMine((await api(listMyThemesApi)).themes);
    } catch {
      // Keep the current list when the refresh fails.
    }
  }

  async function changeSort(next: 'top' | 'new') {
    setSort(next);
    setSorting(true);
    try {
      setShop((await api(themeShopApi, { query: { sort: next } })).themes);
    } catch {
      // Keep the current list when the re-sort fails.
    } finally {
      setSorting(false);
    }
  }

  async function buy(theme: UserThemeView) {
    try {
      // The price on the card: the server charges it or nothing (409 PRICE_CHANGED with the current price).
      await api(buyThemeApi, { params: { id: theme.id }, body: { expectedPrice: theme.priceCoins ?? 0 } });
      setShop((prev) =>
        prev.map((s) => (s.id === theme.id ? { ...s, owned: true, sales: s.sales + 1 } : s)),
      );
      setOwned((prev) =>
        prev.some((o) => o.id === theme.id) ? prev : [{ ...theme, owned: true }, ...prev],
      );
      toast.success(t('bought', { defaultValue: 'Theme purchased — it is in your inventory' }));
    } catch (e) {
      // The author changed the price: show the new one on the card, nothing was charged.
      const current = errorField<number | null>(e, 'price');
      if (errorField<string>(e, 'code') === 'PRICE_CHANGED') {
        setShop((prev) => prev.map((s) => (s.id === theme.id ? { ...s, priceCoins: current ?? null } : s)));
        toast.error(refusalText(e));
        return;
      }
      toast.error(
        e instanceof Error && e.message === 'INSUFFICIENT_COINS'
          ? t('insufficient', { defaultValue: "You don't have enough coins" })
          : t('buy-error', { defaultValue: "Couldn't buy the theme" }),
      );
    }
  }

  function apply(id: string, tokens: ThemeTokens) {
    setUserTheme(deriveAppliedTheme(id, tokens));
    toast.success(t('applied', { defaultValue: 'Theme applied' }));
  }

  function remove() {
    setUserTheme(null);
    toast.success(t('removed', { defaultValue: 'Reverted to your base theme' }));
  }

  function preview(theme: UserThemeView, purchasable: boolean) {
    const base = deriveAppliedTheme(theme.id, theme.tokens);
    setUserThemePreview({
      ...base,
      name: theme.name,
      priceCoins: theme.priceCoins,
      purchasable: purchasable && !theme.owned,
    });
  }

  if (editing !== null) {
    return (
      <SettingsPageBody>
        <ThemeEditor
          initial={editing === 'new' ? null : editing}
          onDone={() => {
            setEditing(null);
            void refreshMine();
          }}
        />
      </SettingsPageBody>
    );
  }

  return (
    <SettingsPageBody>
      {/* ── Create: members only; non-members get an upsell (§14.2) ── */}
      {signedIn ? (
        isMember ? (
          <SettingsSection
            title={t('my-themes', { defaultValue: 'My themes' })}
            action={
              <Button variant="default" size="sm" onClick={() => setEditing('new')}>
                <Plus className="h-4 w-4" aria-hidden />
                {t('new-theme', { defaultValue: 'New theme' })}
              </Button>
            }
          >
            {mine.length === 0 ? (
              <EmptyState
                icon={Palette}
                title={t('no-themes', { defaultValue: 'No themes yet' })}
              />
            ) : (
              <ul>
                {mine.map((theme) => (
                  <li key={theme.id}>
                    <div className="flex flex-row items-center gap-3 border-b border-site-border py-3">
                      <button
                        type="button"
                        onClick={() => setEditing(theme)}
                        className="flex min-w-0 flex-1 items-center gap-3 text-start"
                      >
                        <span className="w-24 shrink-0">
                          <ThemeMiniShell tokens={theme.tokens} size="sm" className="!h-14" />
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium text-site-text">
                            {theme.name}
                          </span>
                          <span className="block text-xs text-site-text-muted">
                            {theme.status.toLowerCase()}
                            {theme.status === 'PUBLISHED'
                              ? ` · ${theme.sales} ${t('sales', { defaultValue: 'sales' })}`
                              : ''}
                          </span>
                        </span>
                      </button>
                      <ApplyControl
                        active={applied?.id === theme.id}
                        onApply={() => apply(theme.id, theme.tokens)}
                        onRemove={remove}
                        t={t}
                      />
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </SettingsSection>
        ) : (
          // Stacks below `sm`: as one row the CTA is `flex: none` at ~150px,
          // which left the copy about 110px on a phone — a two-word title over
          // four lines. The button goes full width underneath instead, which is
          // also the comfortable place to reach it.
          <div className="flex flex-col items-start gap-3 border-b border-site-border py-4 sm:flex-row sm:items-center">
            <div className="flex min-w-0 items-start gap-3">
              <Sparkles className="mt-0.5 h-5 w-5 shrink-0 text-site-accent" aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold text-site-text">
                  {t('member-gate-title', {
                    defaultValue: 'Create & sell themes with a membership',
                  })}
                </p>
                <p className="text-xs text-site-text-muted">
                  {t('member-gate-desc', {
                    defaultValue:
                      'Anyone can buy themes with coins — designing and selling them is a member perk.',
                  })}
                </p>
              </div>
            </div>
            <Button asChild variant="default" size="sm" className="w-full sm:ms-auto sm:w-auto">
              <ViewTransitionLink to="/store">
                {t('member-gate-cta', { defaultValue: 'Become a member' })}
              </ViewTransitionLink>
            </Button>
          </div>
        )
      ) : null}

      {/* ── Owned inventory: Apply / Remove (§14.2) ── */}
      {signedIn && owned.length > 0 ? (
        <SettingsSection title={t('owned-themes', { defaultValue: 'Your inventory' })}>
          <ul>
            {owned.map((theme) => (
              <li key={theme.id}>
                <div className="flex flex-row items-center gap-3 border-b border-site-border py-3">
                  <span className="w-24 shrink-0">
                    <ThemeMiniShell tokens={theme.tokens} size="sm" className="!h-14" />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium text-site-text">
                      {theme.name}
                    </span>
                    <span className="block truncate text-xs text-site-text-muted">
                      {theme.author?.name ?? theme.author?.handle}
                    </span>
                  </span>
                  <Button variant="ghost" size="sm" onClick={() => preview(theme, false)}>
                    <Eye className="h-4 w-4" aria-hidden />
                    {t('preview', { defaultValue: 'Preview' })}
                  </Button>
                  <ApplyControl
                    active={applied?.id === theme.id}
                    onApply={() => apply(theme.id, theme.tokens)}
                    onRemove={remove}
                    t={t}
                  />
                </div>
              </li>
            ))}
          </ul>
        </SettingsSection>
      ) : null}

      {/* ── Marketplace browse ── */}
      <SettingsSection title={t('community-themes', { defaultValue: 'Community themes' })}>
        <Tabs
          size="sm"
          aria-label={t('sort-label', { defaultValue: 'Sort themes' })}
          value={sort}
          onChange={(id) => void changeSort(id as 'top' | 'new')}
          tabs={[
            { id: 'top', label: t('sort-top', { defaultValue: 'Top' }) },
            { id: 'new', label: t('sort-new', { defaultValue: 'New' }) },
          ]}
        />
        {shop.length === 0 ? (
          <EmptyState
            icon={Palette}
            title={t('shop-empty', { defaultValue: 'No themes for sale yet' })}
          />
        ) : (
          <Cells columns={2} className={sorting ? 'opacity-60' : undefined}>
            {shop.map((t0) => {
              // The shop list is public and cached, so it never knows who is looking. A theme you bought or wrote
              // is yours: apply it rather than being offered it for sale again.
              const theme = ownsTheme(t0.id) ? { ...t0, owned: true } : t0;
              return (
              <li key={theme.id}>
                <div className="flex flex-col gap-3">
                  <ThemeMiniShell tokens={theme.tokens} size="sm" />
                  <div className="flex items-start justify-between gap-2">
                    <span className="min-w-0">
                      <span className="block truncate text-sm font-medium text-site-text">
                        {theme.name}
                      </span>
                      <span className="block truncate text-xs text-site-text-muted">
                        {theme.author?.name ?? theme.author?.handle} · {theme.sales}{' '}
                        {t('sales', { defaultValue: 'sales' })}
                      </span>
                    </span>
                    <PriceChip coins={theme.priceCoins} />
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => preview(theme, true)}
                      className="flex-1"
                    >
                      <Eye className="h-4 w-4" aria-hidden />
                      {t('preview', { defaultValue: 'Preview' })}
                    </Button>
                    {theme.owned ? (
                      <ApplyControl
                        active={applied?.id === theme.id}
                        onApply={() => apply(theme.id, theme.tokens)}
                        onRemove={remove}
                        t={t}
                      />
                    ) : (
                      <Button
                        variant="default"
                        size="sm"
                        onClick={() => buy(theme)}
                        disabled={!signedIn}
                        className="flex-1"
                      >
                        {t('buy-for', { defaultValue: 'Buy' })}
                      </Button>
                    )}
                  </div>
                </div>
              </li>
              );
            })}
          </Cells>
        )}
      </SettingsSection>
    </SettingsPageBody>
  );
}

function ApplyControl({
  active,
  onApply,
  onRemove,
  t,
}: {
  active: boolean;
  onApply: () => void;
  onRemove: () => void;
  t: (key: string, opts: { defaultValue: string }) => string;
}) {
  if (active) {
    return (
      <Button variant="default" size="sm" onClick={onRemove}>
        <Check className="h-4 w-4 text-site-success" aria-hidden />
        {t('remove', { defaultValue: 'Remove' })}
      </Button>
    );
  }
  return (
    <Button variant="default" size="sm" onClick={onApply}>
      {t('apply', { defaultValue: 'Apply' })}
    </Button>
  );
}
