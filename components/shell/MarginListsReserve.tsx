import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { MARGIN_IDS, MARGIN_ROWS, type MarginSectionId } from '@/lib/prepaint/margin-lists';

/** The sections whose rows are two lines tall (site-shell.css `--margin-row`). */
const TALL: ReadonlySet<MarginSectionId> = new Set(['posts', 'people']);

/**
 * The margin sections' space, held from the first paint. They are their own chunk and fetch once the browser is idle;
 * mounting into nothing they pushed what is under them down a moment after the page arrived. The server draws this at
 * the most rows each section can have, in the sections' own classes (the titles for real, the rows as still blocks);
 * each is cut to `--margin-<id>` rows, which the pre-paint step (lib/prepaint/margin-lists.ts) sets to what this device
 * last saw, so the rows land where the blocks were. Nothing set, nothing held: a first visit reserves nothing
 * (design-language.md: "A block that may turn out empty reserves only what this device last saw"). Supplementary, so
 * hidden from the reader's tree.
 */
export function MarginListsReserve({ only = MARGIN_IDS }: { only?: readonly MarginSectionId[] }) {
  const { t } = useTranslation('feed');
  const title: Record<MarginSectionId, string> = {
    today: t('today-title', { defaultValue: 'Today' }),
    tags: t('trending', { defaultValue: 'Trending' }),
    posts: t('margin-popular', { defaultValue: 'Popular posts' }),
    people: t('who-to-follow', { defaultValue: 'Who to follow' }),
    communities: t('margin-communities', { defaultValue: 'Communities' }),
    library: t('margin-library', { defaultValue: 'From the library' }),
  };
  return (
    <div aria-hidden className="site-margin__reserve">
      {only.map((id) => (
        <section
          key={id}
          className="site-margin__group"
          data-tall={TALL.has(id) || undefined}
          style={{ '--rows': `var(--margin-${id}, 0)` } as CSSProperties}
        >
          <h2 className="site-margin__head">{title[id]}</h2>
          <ul>
            {Array.from({ length: MARGIN_ROWS[id] }, (_, i) => (
              <li key={i} className="site-margin__row">
                {id === 'people' && <Skeleton className="size-8 shrink-0 rounded-full" />}
                <Skeleton className="h-3" style={{ inlineSize: i % 2 ? '62%' : '46%' }} />
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
