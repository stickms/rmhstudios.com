import { memo, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { estimateWidth, fitText, headerLetters, type BingoCard, type BingoSetup } from '@/lib/toolbox/bingo';
import { cardVars, cellRatio, maxFit, titleSize } from './card-style';
import './bingo.css';

interface BingoCardViewProps {
  card: BingoCard;
  /** Counted from 0; printed as its number so a caller can check it. */
  index: number;
  setup: Pick<BingoSetup, 'title' | 'header' | 'freeText' | 'accent' | 'seed'>;
  /** The marked squares. Free squares are always marked once this is given. */
  marked?: ReadonlySet<number> | undefined;
  won?: readonly number[] | undefined;
  /** Makes every square a toggle. */
  onToggle?: ((cell: number) => void) | undefined;
  /** Squares that are marked for the player and cannot be unmarked. */
  locked?: ReadonlySet<number> | undefined;
}

/** One card, sized to its container. Memoised: a print run holds up to 200 of them. */
export const BingoCardView = memo(function BingoCardView({
  card,
  index,
  setup,
  marked,
  won,
  onToggle,
  locked,
}: BingoCardViewProps) {
  const { t } = useTranslation('toolbox');
  const freeLabel = setup.freeText.trim() || t('bingo-free-default', { defaultValue: 'Free' });
  const header = setup.header.trim();
  const letters = headerLetters(header, card.cols);
  const ratio = cellRatio(card);

  return (
    <div className="bingo-card" style={cardVars(card, setup.accent)}>
      <div className="bingo-card__sheet">
        {setup.title.trim() && (
          <div className="bingo-card__title" dir="auto" style={{ fontSize: `${titleSize(setup.title.trim())}cqw` }}>
            {setup.title.trim()}
          </div>
        )}
        {header && !letters && (
          <div
            className="bingo-card__banner"
            dir="auto"
            style={{ fontSize: `${Math.min(5.6, 80 / Math.max(1, estimateWidth(header)))}cqw` }}
          >
            {header}
          </div>
        )}
        <div role="table" dir="ltr" aria-label={t('bingo-card-n', { defaultValue: 'Card {{n}}', n: index + 1 })}>
          {letters && (
            <div role="row" className="bingo-card__row">
              {letters.map((letter, i) => (
                <span key={i} role="columnheader" className="bingo-card__letter">
                  {letter}
                </span>
              ))}
            </div>
          )}
          <div role="rowgroup" className="bingo-card__body">
            {Array.from({ length: card.rows }, (_, r) => (
              <div key={r} role="row" className="bingo-card__row">
                {card.cells.slice(r * card.cols, (r + 1) * card.cols).map((cell, c) => {
                  const i = r * card.cols + c;
                  if (cell.type === 'blank')
                    return <div key={i} role="cell" className="bingo-card__cell" data-type="blank" />;
                  const text = cell.type === 'free' ? freeLabel : cell.value;
                  const fit = fitText(text, { max: maxFit(text), height: ratio });
                  const isMarked = marked !== undefined && (cell.type === 'free' || marked.has(i));
                  const face = {
                    className: 'bingo-card__face',
                    'data-marked': isMarked || undefined,
                    style: { '--bingo-fit': fit.size } as CSSProperties,
                  };
                  // The lines are broken here and not by the browser, so the screen, the paper and the picture agree.
                  const lines = fit.lines.map((line, l) => (
                    <span key={l} dir="auto">
                      {line}
                      {l < fit.lines.length - 1 ? ' ' : ''}
                    </span>
                  ));
                  return (
                    <div
                      key={i}
                      role="cell"
                      className="bingo-card__cell"
                      data-type={cell.type}
                      data-won={won?.includes(i) || undefined}
                    >
                      {onToggle && cell.type === 'item' && !locked?.has(i) ? (
                        // ui-handrolled-ok: a square of the card is part of its artwork, sized in the card's own units
                        <button
                          type="button"
                          aria-pressed={isMarked}
                          aria-label={text}
                          onClick={() => onToggle(i)}
                          {...face}
                        >
                          {lines}
                        </button>
                      ) : (
                        <div {...face}>
                          {lines}
                          {isMarked && <span className="sr-only">{t('bingo-marked', { defaultValue: 'Marked' })}</span>}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
        </div>
        <div className="bingo-card__foot">
          <span>{t('bingo-card-n', { defaultValue: 'Card {{n}}', n: index + 1 })}</span>
          <span>{t('bingo-set-code', { defaultValue: 'Set {{code}}', code: setup.seed })}</span>
        </div>
      </div>
    </div>
  );
});
