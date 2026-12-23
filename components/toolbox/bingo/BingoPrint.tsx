import type { CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { callLetter, type BingoCard, type BingoSetup } from '@/lib/toolbox/bingo';
import { BingoCardView } from './BingoCardView';
import { paperVars } from './card-style';

/** How a page is filled: cards on it, columns, the widest a card may be, and which way the paper goes. */
interface PageLayout {
  perPage: number;
  across: number;
  width: string;
  landscape: boolean;
}

/** Widths leave a card with a two-line title inside both A4 and Letter at a 1 cm margin. */
export function pageLayouts(kind: BingoSetup['kind']): PageLayout[] {
  return kind === 'balls90'
    ? [
        { perPage: 1, across: 1, width: '26cm', landscape: true },
        { perPage: 3, across: 1, width: '11.7cm', landscape: false },
        { perPage: 8, across: 2, width: '8.4cm', landscape: false },
      ]
    : [
        { perPage: 1, across: 1, width: '17.5cm', landscape: false },
        { perPage: 2, across: 2, width: '12.2cm', landscape: true },
        { perPage: 4, across: 2, width: '8.8cm', landscape: false },
      ];
}

/** The printed sheets: a portal on the body that only paper shows (bingo.css). */
export function BingoPrint({
  cards,
  setup,
  layout,
  callList,
}: {
  cards: readonly BingoCard[];
  setup: BingoSetup;
  layout: PageLayout;
  /** Everything that can be called, for a page the caller ticks off. */
  callList: readonly string[] | null;
}) {
  const { t } = useTranslation('toolbox');
  const pages = Array.from({ length: Math.ceil(cards.length / layout.perPage) }, (_, p) =>
    cards.slice(p * layout.perPage, (p + 1) * layout.perPage),
  );
  return createPortal(
    <div className="bingo-print" style={paperVars}>
      <style>{`@page { size: ${layout.landscape ? 'landscape' : 'portrait'}; margin: 1cm; }`}</style>
      {pages.map((page, p) => (
        <div
          key={p}
          className="bingo-print__page"
          style={{ '--bingo-across': layout.across, '--bingo-width': layout.width } as CSSProperties}
        >
          {page.map((card, i) => (
            <BingoCardView key={i} card={card} index={p * layout.perPage + i} setup={setup} />
          ))}
        </div>
      ))}
      {callList && (
        <div>
          <h1 className="t-heading pb-4">
            {t('bingo-call-list-title', { defaultValue: 'Call list, set {{code}}', code: setup.seed })}
          </h1>
          <ul className="bingo-print__list" data-dense={setup.kind !== 'words' || undefined}>
            {callList.map((value) => (
              <li key={value}>
                {callLetter(setup.kind, value)} {value}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>,
    document.body,
  );
}
