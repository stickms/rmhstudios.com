import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { House, Minus, Plus, Search, Star } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { listCuratedBuilds, type CuratedBuild } from '@/lib/builds/curated';
import { filterRail, splitByKind, type LibraryKind } from '@/lib/games/library';
import { readJson, writeJson } from '@/lib/core/persist';
import { useKeepScroll } from '@/hooks/useKeepScroll';
import { useLibraryCollections } from '@/hooks/useLibraryCollections';
import { FAVORITES, type Collection } from '@/lib/games/collections';
import { TitleArt } from './TitleArt';
import { AccessEmpty, AccessFilters } from './AccessFilters';
import { isAccessFilterActive, type AccessFilter } from '@/lib/games/access-filter';

/**
 * The library's left list, the way Steam's is: Home, a search box, a kind filter,
 * then one list under small caps headings — Favorites, your collections, then every
 * other title sorted into Games and Apps by what the catalog says it is, A to Z. A
 * heading folds its section, and the folds are kept on the device. The open title is
 * the highlighted row.
 */
export function LibraryList({
  kind,
  onKindChange,
  accessFilter,
  onAccessChange,
  collections: serverCollections,
  signedIn,
  activeId,
  onIndex,
}: {
  kind: LibraryKind;
  onKindChange: (k: LibraryKind) => void;
  accessFilter: AccessFilter;
  onAccessChange: (next: AccessFilter) => void;
  collections: Collection[];
  signedIn: boolean;
  activeId: string | null;
  onIndex: boolean;
}) {
  const { t } = useTranslation('games-hub');
  const [search, setSearch] = useState('');
  const listRef = useRef<HTMLDivElement>(null);
  useKeepScroll(listRef);
  const { collections, toggle: toggleIn } = useLibraryCollections(serverCollections, signedIn);
  const favoriteIds = useMemo(() => collections.find((c) => c.name === FAVORITES)?.ids ?? [], [collections]);
  const toggle = (id: string) => void toggleIn(FAVORITES, id);
  const custom = collections.filter((c) => c.name !== FAVORITES);

  const all = useMemo(() => listCuratedBuilds(), []);
  const visible = useMemo(
    () => filterRail(all, { kind, search, access: accessFilter }),
    [all, kind, search, accessFilter],
  );
  const favorites = useMemo(() => visible.filter((b) => favoriteIds.includes(b.id)), [visible, favoriteIds]);
  const rest = useMemo(
    () =>
      splitByKind(visible.filter((b) => !favoriteIds.includes(b.id)).sort((a, b) => a.title.localeCompare(b.title))),
    [visible, favoriteIds],
  );
  const { folded, toggleFold } = useFolds();
  // A search or a filter shows what it found, folded or not.
  const searching = search.trim() !== '' || isAccessFilterActive(accessFilter);
  const section = (id: string) => ({
    activeId,
    favoriteIds,
    toggle,
    open: searching || !folded.includes(id),
    onFold: () => toggleFold(id),
  });

  const kinds: { id: LibraryKind; label: string }[] = [
    { id: 'all', label: t('steam-filter-all', { defaultValue: 'All' }) },
    { id: 'game', label: t('steam-filter-games', { defaultValue: 'Games' }) },
    { id: 'app', label: t('steam-filter-apps', { defaultValue: 'Apps' }) },
  ];

  return (
    <nav
      className="stm-side"
      data-hide-on-phone={onIndex ? 'false' : 'true'}
      aria-label={t('steam-list-label', { defaultValue: 'Games and apps' })}
    >
      <div className="stm-side-head">
        <Link to="/games" className="stm-home-row" aria-current={onIndex ? 'page' : undefined}>
          <House aria-hidden />
          {t('steam-library-home', { defaultValue: 'Home' })}
        </Link>
        <label className="stm-search">
          <Search aria-hidden />
          <span className="stm-sr">{t('steam-search', { defaultValue: 'Search games and apps' })}</span>
          <input
            type="search"
            className="field-bare"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('steam-search', { defaultValue: 'Search games and apps' })}
          />
        </label>
        <div className="stm-kinds" role="group" aria-label={t('steam-filter-label', { defaultValue: 'Show' })}>
          {kinds.map((k) => (
            <button key={k.id} type="button" aria-pressed={kind === k.id} onClick={() => onKindChange(k.id)}>
              {k.label}
            </button>
          ))}
        </div>
        <AccessFilters filter={accessFilter} onChange={onAccessChange} matches={visible.length} />
      </div>

      <div className="stm-list" ref={listRef}>
        <Section label={t('steam-section-favorites', { defaultValue: 'Favorites' })} items={favorites} {...section('favorites')} />
        {custom.map((c) => {
          const items = visible.filter((b) => c.ids.includes(b.id)).sort((a, b) => a.title.localeCompare(b.title));
          return <Section key={c.name} label={c.name} items={items} {...section(`c:${c.name}`)} />;
        })}
        <Section
          label={t('steam-section-games', { defaultValue: 'Games' })}
          items={rest.games}
          {...section('games')}
        />
        <Section label={t('steam-section-apps', { defaultValue: 'Apps' })} items={rest.apps} {...section('apps')} />
        {visible.length === 0 ? (
          <p className="stm-empty">{isAccessFilterActive(accessFilter) ? (
            <AccessEmpty />
          ) : (
            t('steam-empty', { defaultValue: 'Nothing matches that search.' })
          )}</p>
        ) : null}
      </div>
    </nav>
  );
}

function Section({
  label,
  items,
  activeId,
  favoriteIds,
  toggle,
  open,
  onFold,
}: {
  label: string;
  items: CuratedBuild[];
  activeId: string | null;
  favoriteIds: string[];
  toggle: (id: string) => void;
  open: boolean;
  onFold: () => void;
}) {
  const { t } = useTranslation('games-hub');
  const listId = useId();
  if (items.length === 0) return null;
  return (
    <section>
      <h2>
        <button type="button" className="stm-fold" aria-expanded={open} aria-controls={listId} onClick={onFold}>
          {open ? <Minus aria-hidden /> : <Plus aria-hidden />}
          {label} <span>({items.length})</span>
        </button>
      </h2>
      <ul id={listId} hidden={!open}>
        {items.map((b) => {
          const favorite = favoriteIds.includes(b.id);
          return (
            <li key={b.id} className="stm-row-wrap">
              <Link
                to="/games/$gameId"
                params={{ gameId: b.id }}
                className="stm-row"
                aria-current={b.id === activeId ? 'page' : undefined}
              >
                <TitleArt build={b} width={22} height={22} icon />
                <span>{b.title}</span>
              </Link>
              <button
                type="button"
                className="stm-fav"
                aria-pressed={favorite}
                aria-label={
                  favorite
                    ? t('steam-unfavorite', { defaultValue: 'Remove {{title}} from favorites', title: b.title })
                    : t('steam-favorite', { defaultValue: 'Add {{title}} to favorites', title: b.title })
                }
                onClick={() => toggle(b.id)}
              >
                <Star aria-hidden />
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

const FOLDS_KEY = 'rmh-library-folds';

/** Which sections the reader has folded, kept on this device. Read after mount, so the server's open list hydrates. */
function useFolds() {
  const [folded, setFolded] = useState<string[]>([]);
  useEffect(() => {
    const saved = readJson<unknown>(FOLDS_KEY, []);
    if (Array.isArray(saved)) setFolded(saved.filter((x): x is string => typeof x === 'string'));
  }, []);
  const toggleFold = (id: string) =>
    setFolded((now) => {
      const next = now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
      writeJson(FOLDS_KEY, next);
      return next;
    });
  return { folded, toggleFold };
}
