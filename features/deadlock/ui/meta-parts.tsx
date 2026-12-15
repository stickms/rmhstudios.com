/**
 * Pieces the global pages share (heroes, a hero, items, builds, leaderboard, patches): the rank and window choice kept
 * in the address, the line saying what the figures are over, a win rate drawn about the even line, item icons and the
 * hero picker.
 */
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import {
  META_WINDOWS,
  RANK_BRACKETS,
  THIN_SAMPLE,
  metaFilters,
  type MetaFilters,
  type MetaScope,
  type MetaWindow,
  type RankBracket,
} from '@features/deadlock/engine/meta';
import type { MetaSearch } from './route-loaders';
import { useAssets } from './assets';
import { useDlFormat } from './format';

/** The page's search, as the route kept it (`metaSearch`). */
export function useMetaSearch(): MetaSearch {
  return useSearch({ strict: false }) as MetaSearch;
}

/** Change some of the page's search in place, without a new history entry or a jump to the top. */
export function useSetSearch() {
  const navigate = useNavigate();
  return (patch: MetaSearch) =>
    void navigate({
      to: '.',
      search: ((prev: MetaSearch) => {
        const next: MetaSearch = { ...prev, ...patch };
        for (const k of Object.keys(next) as (keyof MetaSearch)[]) if (!next[k]) delete next[k];
        return next;
      }) as never,
      replace: true,
      resetScroll: false,
    });
}

export function useMetaFilters(): MetaFilters {
  const s = useMetaSearch();
  return metaFilters({ rank: s.rank, window: s.window });
}

/** The rank bracket and window, as two rows of chips. The default choice leaves the address clean. */
export function MetaFilterBar() {
  const { t } = useTranslation('deadlock');
  const f = useMetaFilters();
  const set = useSetSearch();
  const ranks: Record<RankBracket, string> = {
    all: t('meta-rank-all', { defaultValue: 'Every rank' }),
    emissary: t('meta-rank-emissary', { defaultValue: 'Emissary and up' }),
    oracle: t('meta-rank-oracle', { defaultValue: 'Oracle and up' }),
    ascendant: t('meta-rank-ascendant', { defaultValue: 'Ascendant and up' }),
  };
  const windows: Record<MetaWindow, string> = {
    patch: t('meta-window-patch', { defaultValue: 'Since the patch' }),
    week: t('meta-window-week', { defaultValue: '7 days' }),
    month: t('meta-window-month', { defaultValue: '30 days' }),
  };
  return (
    <div className="dl-meta-filters">
      <div className="dl-chips" role="group" aria-label={t('meta-rank-label', { defaultValue: 'Rank of the match' })}>
        {RANK_BRACKETS.map((r) => (
          <button
            key={r}
            type="button"
            className="dl-chip"
            aria-pressed={f.rank === r}
            onClick={() => set({ rank: r === 'all' ? undefined : r })}
          >
            {ranks[r]}
          </button>
        ))}
      </div>
      <div className="dl-chips" role="group" aria-label={t('meta-window-label', { defaultValue: 'Games from' })}>
        {META_WINDOWS.map((w) => (
          <button
            key={w}
            type="button"
            className="dl-chip"
            aria-pressed={f.window === w}
            onClick={() => set({ window: w === 'patch' ? undefined : w })}
          >
            {windows[w]}
          </button>
        ))}
      </div>
    </div>
  );
}

/** "Over 1.4M matches since Sep 29, 2026". */
export function ScopeLine({ scope }: { scope: MetaScope }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  return (
    <p className="dl-scope">
      {t('meta-scope', {
        defaultValue: 'Over {{matches}} matchmade 6v6 matches since {{date}}, every player in them counted.',
        matches: f.compact(scope.matches),
        date: f.date(scope.since),
      })}
    </p>
  );
}

/**
 * A win rate as its number and a bar drawn out from the even line: right of it for above 50%, left for below, full
 * at eight points either way. The number carries the meaning; the bar and its tone repeat it. Under `THIN_SAMPLE`
 * games the number is marked as resting on few games.
 */
export function WinRate({ rate, games, base = 0.5 }: { rate: number; games: number; base?: number }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const delta = rate - base;
  const reach = Math.min(1, Math.abs(delta) / 0.08) * 50;
  const thin = games < THIN_SAMPLE;
  return (
    <span className="dl-wr">
      <span className={delta >= 0 ? 'dl-win' : 'dl-loss'}>{f.pct(rate, 1)}</span>
      <span className="dl-wr__track" aria-hidden="true">
        <i
          className={delta >= 0 ? 'dl-wr__up' : 'dl-wr__down'}
          style={
            delta >= 0
              ? { insetInlineStart: '50%', inlineSize: `${reach}%` }
              : { insetInlineEnd: '50%', inlineSize: `${reach}%` }
          }
        />
      </span>
      {thin && (
        <abbr
          className="dl-thin"
          title={t('meta-thin', { defaultValue: 'Under a thousand games, so read it with care' })}
        >
          {t('meta-thin-mark', { defaultValue: 'few' })}
        </abbr>
      )}
    </span>
  );
}

export function useItem() {
  const assets = useAssets();
  return (itemId: number) => assets.items[itemId];
}

/** An item's shop picture with its name as the text, or the name alone when there is no picture. */
export function ItemIcon({ itemId, note, size = 'md' }: { itemId: number; note?: string | null; size?: 'sm' | 'md' }) {
  const { t } = useTranslation('deadlock');
  const item = useItem()(itemId);
  const name = item?.name || t('item-unknown', { defaultValue: 'Item {{id}}', id: itemId });
  const label = note ? `${name}: ${note}` : name;
  const cls = `dl-item dl-item--${size}${item?.slot ? ` dl-item--${item.slot}` : ''}`;
  if (!item?.image) return <span className={`${cls} dl-item--blank`}>{name.slice(0, 2)}</span>;
  return <img className={cls} src={item.image} alt={label} title={label} loading="lazy" decoding="async" />;
}

/** A labelled select of every hero, by name. */
export function HeroSelect({
  id,
  label,
  value,
  onChange,
  allLabel,
}: {
  id: string;
  label: string;
  value: number | undefined;
  onChange: (heroId: number | undefined) => void;
  allLabel: string;
}) {
  const assets = useAssets();
  const heroes = Object.values(assets.heroes).sort((a, b) => a.name.localeCompare(b.name));
  return (
    <div className="dl-field">
      <label className="dl-label" htmlFor={id}>
        {label}
      </label>
      <select
        id={id}
        name="hero"
        className="dl-select"
        value={value ?? ''}
        onChange={(e) => onChange(e.target.value ? Number(e.target.value) : undefined)}
      >
        <option value="">{allLabel}</option>
        {heroes.map((h) => (
          <option key={h.id} value={h.id}>
            {h.name}
          </option>
        ))}
      </select>
    </div>
  );
}

/** A whole number from the search, or undefined. */
export function searchNumber(v: string | undefined): number | undefined {
  const n = v ? Number(v) : NaN;
  return Number.isInteger(n) && n > 0 ? n : undefined;
}
