/**
 * The page kit of the keynote scheme: the few recipes every Adaptive Intelligence page is composed from, so the fourteen
 * pages read as one product site (references in REFERENCES.md: Apple's product pages for the measure and the type,
 * CoffeeTech for the centred launch headline, the oversize line and the ruled link rows, Wembi for numbered chapters and
 * text that fills as it is read).
 *
 *   Band        a full-width section on one of the three grounds, with a content width
 *   Hero        a page's first screen: eyebrow, a large two-tone title, a lede, actions, an optional figure
 *   SectionHead the head of a band: eyebrow, title (two tones), lede
 *   Tiles/Tile  the bento grid: rounded tiles laid on the ground, each a small story with an optional figure
 *   Stats       large figures with their labels
 *   Chapter     a numbered chapter: the number, ruled title lines, a body, a figure beside it
 *   Rows        large ruled rows, each one link with an arrow
 *   Oversize    one very large line that drifts across the band as it scrolls past
 *   Cta         the closing call: a centred line, a sentence, two actions
 *   Fill        a paragraph whose ink fills in from the top as it is read
 *   Chevron     the arrow after a text link (`.ai-more`), mirrored in Arabic
 *
 * Every block that should arrive carries `data-rise`; AiPage arms them once (useReveal). Under Still nothing is armed,
 * nothing drifts and every Fill is ink: the page is complete without motion. Styles are kit.css.
 */
import { Fragment } from 'react';
import type { ReactNode } from 'react';
import type { AiGround } from './registry';
import './kit.css';

type Width = 'text' | 'base' | 'wide' | 'full';

export function Band({
  ground,
  width = 'base',
  id,
  labelledBy,
  className = '',
  tight,
  children,
}: {
  ground?: AiGround;
  width?: Width;
  id?: string;
  labelledBy?: string;
  className?: string;
  /** less space above and below, for a band that continues the one before it */
  tight?: boolean;
  children: ReactNode;
}) {
  return (
    <section
      id={id}
      aria-labelledby={labelledBy}
      className={`ai-band ${className}`.trim()}
      data-ground={ground}
      data-tight={tight ? '' : undefined}
    >
      <div className="ai-band-in" data-width={width}>
        {children}
      </div>
    </section>
  );
}

export function Hero({
  id = 'ai-h1',
  eyebrow,
  title,
  turn,
  lede,
  actions,
  media,
  align = 'center',
  meta,
}: {
  id?: string;
  eyebrow?: ReactNode;
  title: ReactNode;
  /** the second tone of the title, set grey after it */
  turn?: ReactNode;
  lede?: ReactNode;
  actions?: ReactNode;
  media?: ReactNode;
  align?: 'center' | 'start';
  /** a small line under the actions: a count, a status, a source */
  meta?: ReactNode;
}) {
  return (
    <header className="ai-hero2" data-align={align}>
      <div className="ai-hero2-text">
        {eyebrow ? <p className="ai-eyebrow ai-hero2-in" style={{ '--i': 0 } as never}>{eyebrow}</p> : null}
        <h1 id={id} className="ai-hero2-title ai-hero2-in" style={{ '--i': 1 } as never}>
          {title}
          {turn ? (
            <>
              {' '}
              <span className="ai-turn">{turn}</span>
            </>
          ) : null}
        </h1>
        {lede ? (
          <p className="ai-hero2-lede ai-hero2-in" style={{ '--i': 2 } as never}>
            {lede}
          </p>
        ) : null}
        {actions ? (
          <div className="ai-actions ai-hero2-in" style={{ '--i': 3 } as never}>
            {actions}
          </div>
        ) : null}
        {meta ? (
          <p className="ai-hero2-meta ai-hero2-in" style={{ '--i': 4 } as never}>
            {meta}
          </p>
        ) : null}
      </div>
      {media ? (
        <div className="ai-hero2-media ai-hero2-in" style={{ '--i': 4 } as never}>
          {media}
        </div>
      ) : null}
    </header>
  );
}

export function SectionHead({
  id,
  eyebrow,
  title,
  turn,
  lede,
  align = 'start',
  level = 2,
  children,
}: {
  id?: string;
  eyebrow?: ReactNode;
  title: ReactNode;
  turn?: ReactNode;
  lede?: ReactNode;
  align?: 'center' | 'start';
  level?: 2 | 3;
  /** a link or actions under the lede */
  children?: ReactNode;
}) {
  const H = level === 2 ? 'h2' : 'h3';
  return (
    <div className="ai-head" data-align={align} data-rise="">
      {eyebrow ? <p className="ai-eyebrow">{eyebrow}</p> : null}
      <H id={id} className="ai-head-title">
        {title}
        {turn ? (
          <>
            {' '}
            <span className="ai-turn">{turn}</span>
          </>
        ) : null}
      </H>
      {lede ? <p className="ai-head-lede">{lede}</p> : null}
      {children ? <div className="ai-head-more">{children}</div> : null}
    </div>
  );
}

export function Tiles({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <div className={`ai-tiles ${className}`.trim()}>{children}</div>;
}

export function Tile({
  span = 6,
  tone,
  eyebrow,
  title,
  titleId,
  body,
  media,
  mediaFirst,
  more,
  tall,
  className = '',
  as = 'article',
  children,
}: {
  /** columns of twelve from 760px up; below that every tile is the full width */
  span?: 3 | 4 | 5 | 6 | 7 | 8 | 12;
  /** `stage` sets a black tile on a light ground; `accent` a blue one */
  tone?: 'stage' | 'accent';
  eyebrow?: ReactNode;
  title?: ReactNode;
  titleId?: string;
  body?: ReactNode;
  media?: ReactNode;
  /** the figure above the words, not below */
  mediaFirst?: boolean;
  /** a text link (`.ai-more`) at the foot */
  more?: ReactNode;
  /** two rows high in the grid */
  tall?: boolean;
  className?: string;
  as?: 'article' | 'li' | 'div';
  children?: ReactNode;
}) {
  const As = as;
  return (
    <As
      className={`ai-tile ${className}`.trim()}
      data-span={span}
      data-tone={tone}
      data-tall={tall ? '' : undefined}
      data-media-first={mediaFirst ? '' : undefined}
      data-rise=""
    >
      <div className="ai-tile-words">
        {eyebrow ? <p className="ai-tile-eyebrow">{eyebrow}</p> : null}
        {title ? (
          <h3 id={titleId} className="ai-tile-title">
            {title}
          </h3>
        ) : null}
        {body ? <div className="ai-tile-body">{body}</div> : null}
        {children}
        {more ? <p className="ai-tile-more">{more}</p> : null}
      </div>
      {media ? <div className="ai-tile-media">{media}</div> : null}
    </As>
  );
}

export type StatItem = { value: ReactNode; label: ReactNode; note?: ReactNode; key: string };

export function Stats({ items, label }: { items: StatItem[]; label?: string }) {
  return (
    <dl className="ai-stats" aria-label={label}>
      {items.map((s) => (
        <div key={s.key} className="ai-stat" data-rise="">
          <dt className="ai-stat-label">{s.label}</dt>
          <dd className="ai-stat-value">{s.value}</dd>
          {s.note ? <dd className="ai-stat-note">{s.note}</dd> : null}
        </div>
      ))}
    </dl>
  );
}

export function Chapter({
  n,
  id,
  lines,
  body,
  media,
  flip,
  children,
}: {
  /** "01", "02" ... */
  n: string;
  id?: string;
  /** one to three title lines, each on its own rule; the first in ink, the rest in the second tone */
  lines: ReactNode[];
  body?: ReactNode;
  media?: ReactNode;
  /** the figure on the inline-start side */
  flip?: boolean;
  children?: ReactNode;
}) {
  return (
    <article className="ai-chapter" data-flip={flip ? '' : undefined} aria-labelledby={id}>
      <div className="ai-chapter-words" data-rise="">
        <p className="ai-chapter-n" aria-hidden="true">
          {n}
        </p>
        <h3 id={id} className="ai-chapter-title">
          {lines.map((l, i) => (
            // the space keeps the lines apart for a screen reader; each line is a block, so it is never seen
            <Fragment key={i}>
              {i > 0 ? ' ' : null}
              <span className="ai-chapter-line" data-turn={i > 0 ? '' : undefined}>
                {l}
              </span>
            </Fragment>
          ))}
        </h3>
        {body ? <div className="ai-chapter-body">{body}</div> : null}
        {children}
      </div>
      {media ? (
        <div className="ai-chapter-media" data-rise="">
          {media}
        </div>
      ) : null}
    </article>
  );
}

/** Large ruled rows. Pass `<li>` children that each hold one link with class `ai-row`. */
export function Rows({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <ul className="ai-rows" aria-label={label}>
      {children}
    </ul>
  );
}

/** The inner layout of one row link: the words, an optional meta on the far side, the arrow. */
export function RowInner({ title, meta }: { title: ReactNode; meta?: ReactNode }) {
  return (
    <>
      <span className="ai-row-title">{title}</span>
      {meta ? <span className="ai-row-meta">{meta}</span> : null}
      <span className="ai-row-arrow" aria-hidden="true">
        →
      </span>
    </>
  );
}

export function Oversize({ children }: { children: ReactNode }) {
  return (
    <p className="ai-oversize" aria-hidden="true">
      <span className="ai-oversize-line">{children}</span>
    </p>
  );
}

export function Cta({
  title,
  turn,
  body,
  actions,
  id,
}: {
  title: ReactNode;
  turn?: ReactNode;
  body?: ReactNode;
  actions?: ReactNode;
  id?: string;
}) {
  return (
    <div className="ai-cta" data-rise="">
      <h2 id={id} className="ai-cta-title">
        {title}
        {turn ? (
          <>
            {' '}
            <span className="ai-turn">{turn}</span>
          </>
        ) : null}
      </h2>
      {body ? <p className="ai-cta-body">{body}</p> : null}
      {actions ? <div className="ai-actions">{actions}</div> : null}
    </div>
  );
}

export function Fill({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <p className={`ai-fill ${className}`.trim()}>{children}</p>;
}

export function Chevron() {
  return (
    <span className="ai-chev" aria-hidden="true">
      {' ›'}
    </span>
  );
}
