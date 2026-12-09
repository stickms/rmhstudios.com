import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { MARGIN_PEOPLE_ROWS, MARGIN_TAG_ROWS } from '@/lib/prepaint/margin-lists';

/** One line box of a margin row's text, at that text's own type (`1lh`), with a still block in it. */
function Line({ className, width }: { className: string; width: string }) {
  return (
    <span className={`${className} flex h-[1lh] items-center`}>
      <Skeleton className="h-[0.72em] max-w-full" style={{ inlineSize: width }} />
    </span>
  );
}

/**
 * The margin lists' space, held from the first paint. The lists are their own chunk and fetch once the browser is idle;
 * mounting into nothing they pushed "Write a post" and the foot links down (124px at 1280 with one trending tag) a
 * moment after the page arrived. The server draws this at the most rows each list can have, hidden, in the lists' own
 * classes (the headings for real, the rows as still blocks in the rows' own line boxes); the pre-paint step
 * (lib/prepaint/margin-lists.ts) marks how many rows of each this device last saw, and site-shell.css shows exactly
 * those, so the rows land where the blocks were and nothing under them moves. A first visit reserves nothing
 * (design-language.md: "A block that may turn out empty reserves only what this device last saw"). Supplementary, so
 * hidden from the reader's tree.
 */
export function MarginListsReserve() {
  const { t } = useTranslation('feed');
  return (
    <div aria-hidden className="site-margin__reserve">
      <section className="site-margin__group" data-reserve="tags">
        <h2 className="site-margin__head">{t('trending', { defaultValue: 'Trending' })}</h2>
        <ul className="site-margin__list">
          {Array.from({ length: MARGIN_TAG_ROWS }, (_, i) => (
            <li key={i}>
              <div className="site-margin__row">
                <Line className="site-margin__row-title" width={i % 2 ? '52%' : '40%'} />
                <Line className="site-margin__row-meta" width="28%" />
              </div>
            </li>
          ))}
        </ul>
      </section>
      <section className="site-margin__group" data-reserve="people">
        <h2 className="site-margin__head">{t('who-to-follow', { defaultValue: 'Who to follow' })}</h2>
        <ul className="site-margin__list">
          {Array.from({ length: MARGIN_PEOPLE_ROWS }, (_, i) => (
            <li key={i}>
              <div className="site-margin__row site-margin__person">
                <div className="site-margin__person-link">
                  <Skeleton className="size-10 shrink-0 rounded-full" />
                  <span className="site-margin__person-text">
                    <Line className="site-margin__row-title" width={i % 2 ? '70%' : '56%'} />
                    <Line className="site-margin__row-meta" width="44%" />
                  </span>
                </div>
              </div>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
