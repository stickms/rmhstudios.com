/**
 * One community build: its name, hero, favourites and age, the author's notes, and each phase's items in order. The
 * build's id can be copied, to find it in the game's own build browser. Every word is the author's, shown as text.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { HeroBuild } from '@features/deadlock/engine/meta';
import { toast } from '@/lib/shared/app-toast';
import { useDlFormat } from './format';
import { HeroIcon, useHeroName } from './assets';
import { ItemIcon } from './meta-parts';

export function BuildCard({ build, showHero = true }: { build: HeroBuild; showHero?: boolean }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const [open, setOpen] = useState(false);
  const items = build.phases.reduce((n, p) => n + p.items.length, 0);
  const shown = open ? build.phases : build.phases.slice(0, 2);

  async function copyId() {
    try {
      await navigator.clipboard.writeText(String(build.buildId));
      toast.success(t('build-copied', { defaultValue: 'Build id copied' }));
    } catch {
      toast.error(t('build-copy-failed', { defaultValue: 'Could not copy. The id is {{id}}.', id: build.buildId }));
    }
  }

  return (
    <article className="dl-panel dl-build">
      <header className="dl-build__head">
        {showHero && <HeroIcon heroId={build.heroId} />}
        <div className="dl-build__who">
          <h3 className="dl-build__name">{build.name}</h3>
          <p className="dl-build__meta">
            {showHero && <span>{heroName(build.heroId)}</span>}
            {build.weeklyFavorites != null && (
              <span>
                {t('build-weekly-favs', {
                  defaultValue: '{{n}} favourites this week',
                  n: f.compact(build.weeklyFavorites),
                })}
              </span>
            )}
            {build.favorites != null && (
              <span>{t('build-favorites', { defaultValue: '{{n}} favourites', n: f.compact(build.favorites) })}</span>
            )}
            <span>{t('build-updated', { defaultValue: 'Updated {{when}}', when: f.relative(build.updatedAt) })}</span>
          </p>
        </div>
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm dl-build__id"
          onClick={() => void copyId()}
          aria-label={t('build-copy', { defaultValue: 'Copy build id {{id}}', id: build.buildId })}
        >
          {t('build-id', { defaultValue: 'ID {{id}}', id: build.buildId })}
        </button>
      </header>
      {build.description && <p className="dl-build__desc">{build.description}</p>}
      <ol className="dl-build__phases">
        {shown.map((p, i) => (
          <li key={`${p.name}-${i}`} className="dl-build__phase">
            <h4 className="dl-label">{p.name || t('build-phase', { defaultValue: 'Phase {{n}}', n: i + 1 })}</h4>
            {p.note && <p className="dl-build__note">{p.note}</p>}
            <ul className="dl-build__items">
              {p.items.map((it, j) => (
                <li key={`${it.itemId}-${j}`}>
                  <ItemIcon itemId={it.itemId} note={it.note} />
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ol>
      {build.phases.length > 2 && (
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm"
          aria-expanded={open}
          onClick={() => setOpen((v) => !v)}
        >
          {open
            ? t('build-less', { defaultValue: 'Show the first two phases' })
            : t('build-more', {
                defaultValue: 'Show all {{phases}} phases, {{items}} items',
                phases: build.phases.length,
                items,
              })}
        </button>
      )}
    </article>
  );
}
