/**
 * `/deadlock/items`: every shop item's win rate, pick rate and usual buy time, over every hero or one, by rank and
 * window. Win rates read against the games in scope: 50% over every hero, the hero's own rate for one hero.
 */
import { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ItemMetaRow } from '@features/deadlock/engine/meta';
import { itemsQuery } from './queries';
import { useDlFormat } from './format';
import { useHeroName } from './assets';
import { ErrorPanel, Loading } from './parts';
import {
  HeroSelect,
  ItemIcon,
  MetaFilterBar,
  ScopeLine,
  WinRate,
  searchNumber,
  useItem,
  useMetaFilters,
  useMetaSearch,
  useSetSearch,
} from './meta-parts';

type Slot = 'all' | 'weapon' | 'vitality' | 'spirit';
type Sort = 'pickRate' | 'winRate' | 'buyMinute' | 'games';

export function ItemsPage() {
  const { t } = useTranslation('deadlock');
  const filters = useMetaFilters();
  const search = useMetaSearch();
  const set = useSetSearch();
  const heroName = useHeroName();
  const f = useDlFormat();
  const hero = searchNumber(search.hero);
  const q = useQuery(itemsQuery(filters, hero));
  return (
    <>
      <h1 className="dl-title">{t('items-page-title', { defaultValue: 'Items' })}</h1>
      <p className="dl-lede">
        {t('items-page-lede', {
          defaultValue:
            'What the game buys, how often it wins with it and when it is usually bought. Pick a hero to see their items against their own win rate.',
        })}
      </p>
      <MetaFilterBar />
      <div className="dl-form-row dl-meta-hero">
        <HeroSelect
          id="dl-items-hero"
          label={t('items-hero', { defaultValue: 'Hero' })}
          value={hero}
          onChange={(h) => set({ hero: h ? String(h) : undefined })}
          allLabel={t('items-hero-all', { defaultValue: 'Every hero' })}
        />
      </div>
      {q.isPending && <Loading rows={2} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && (
        <>
          <ScopeLine scope={q.data} />
          {hero && (
            <p className="dl-scope">
              {t('items-base', {
                defaultValue: '{{hero}} wins {{rate}} of games here; each item’s bar reads against that.',
                hero: heroName(hero),
                rate: f.pct(q.data.baseWinRate, 1),
              })}
            </p>
          )}
          <ItemTable items={q.data.items} base={q.data.baseWinRate} />
        </>
      )}
    </>
  );
}

export function ItemTable({ items, base, limit }: { items: ItemMetaRow[]; base: number; limit?: number }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const item = useItem();
  const [slot, setSlot] = useState<Slot>('all');
  const [sort, setSort] = useState<Sort>('pickRate');
  const [all, setAll] = useState(false);
  const rows = useMemo(
    () =>
      items
        .filter((i) => slot === 'all' || item(i.itemId)?.slot === slot)
        .sort((a, b) => (sort === 'buyMinute' ? a.buyMinute - b.buyMinute : b[sort] - a[sort])),
    [items, slot, sort, item],
  );
  const cap = limit ?? 40;
  const shown = all ? rows : rows.slice(0, cap);
  const slots: Record<Slot, string> = {
    all: t('slot-all', { defaultValue: 'All' }),
    weapon: t('slot-weapon', { defaultValue: 'Weapon' }),
    vitality: t('slot-vitality', { defaultValue: 'Vitality' }),
    spirit: t('slot-spirit', { defaultValue: 'Spirit' }),
  };
  const cols: { key: Sort; label: string }[] = [
    { key: 'pickRate', label: t('col-pickrate', { defaultValue: 'Pick %' }) },
    { key: 'winRate', label: t('col-winrate', { defaultValue: 'Win %' }) },
    { key: 'buyMinute', label: t('col-bought', { defaultValue: 'Bought at' }) },
    { key: 'games', label: t('col-games', { defaultValue: 'Games' }) },
  ];
  return (
    <>
      <div className="dl-chips" role="group" aria-label={t('slot-label', { defaultValue: 'Item kind' })}>
        {(Object.keys(slots) as Slot[]).map((s) => (
          <button key={s} type="button" className="dl-chip" aria-pressed={slot === s} onClick={() => setSlot(s)}>
            {slots[s]}
          </button>
        ))}
      </div>
      <div className="dl-table-wrap">
        <table className="dl-table dl-table--meta">
          <caption className="dl-visually-hidden">
            {t('items-caption', { defaultValue: 'Items, sorted by the chosen column.' })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t('col-item', { defaultValue: 'Item' })}</th>
              {cols.map((c) => (
                <th
                  key={c.key}
                  scope="col"
                  aria-sort={sort === c.key ? (c.key === 'buyMinute' ? 'ascending' : 'descending') : undefined}
                >
                  <button
                    type="button"
                    className="dl-sort"
                    aria-pressed={sort === c.key}
                    onClick={() => setSort(c.key)}
                  >
                    {c.label}
                  </button>
                </th>
              ))}
              <th scope="col">{t('col-cost', { defaultValue: 'Cost' })}</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((i) => {
              const a = item(i.itemId);
              return (
                <tr key={i.itemId}>
                  <td>
                    <span className="dl-who">
                      <ItemIcon itemId={i.itemId} size="sm" />
                      <span>{a?.name}</span>
                    </span>
                  </td>
                  <td className="dl-num">{f.pct(i.pickRate, 1)}</td>
                  <td className="dl-num">
                    <WinRate rate={i.winRate} games={i.games} base={base} />
                  </td>
                  <td className="dl-num">{t('minute-mark', { defaultValue: '{{m}} min', m: f.int(i.buyMinute) })}</td>
                  <td className="dl-num">{f.compact(i.games)}</td>
                  <td className="dl-num dl-muted">{a?.cost != null ? f.int(a.cost) : '-'}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {rows.length > cap && (
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-more"
          onClick={() => setAll((v) => !v)}
          aria-expanded={all}
        >
          {all
            ? t('items-fewer', { defaultValue: 'Show the top {{n}}', n: cap })
            : t('items-all', { defaultValue: 'Show all {{n}} items', n: rows.length })}
        </button>
      )}
    </>
  );
}
