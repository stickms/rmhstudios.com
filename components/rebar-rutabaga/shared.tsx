/**
 * Rebar & Rutabaga: the furniture of the pages not yet redesigned (page heads, the
 * closing band) and the typed link and kronor formatter every page uses. The nav,
 * overlay, footer and wipe are in Chrome.tsx.
 *
 * Everything renders whole in server HTML; scripts only add behaviour.
 */
import { useCallback } from 'react';
import type { AnchorHTMLAttributes, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Candle, Cartouche, PeelRule } from './ornament';

/** Every fixed page of the site. Course pages are `/rebar-rutabaga/menu/<id>`. */
export type RrStaticTo =
  | '/rebar-rutabaga'
  | '/rebar-rutabaga/menu'
  | '/rebar-rutabaga/house'
  | '/rebar-rutabaga/rooms'
  | '/rebar-rutabaga/kitchen'
  | '/rebar-rutabaga/cellar'
  | '/rebar-rutabaga/reservations'
  | '/rebar-rutabaga/private-dining'
  | '/rebar-rutabaga/visit';
export type RrTo = RrStaticTo | `/rebar-rutabaga/menu/${string}`;

type RrLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & { to: RrTo };

/** A `Link` for any page of the site; a course path becomes the `$course` route. */
export function RrLink({ to, ...rest }: RrLinkProps) {
  const course = /^\/rebar-rutabaga\/menu\/([^/]+)$/.exec(to);
  if (course) return <Link to="/rebar-rutabaga/menu/$course" params={{ course: course[1]! }} {...rest} />;
  return <Link to={to as RrStaticTo} {...rest} />;
}

/* ── page furniture ────────────────────────────────────────────────────── */

/**
 * The opening of an interior page: kicker in a cartouche, title, standfirst, and
 * an optional tableau (an ornament or picture) beside it.
 */
export function PageHead({
  kicker,
  title,
  lede,
  aside,
  children,
}: {
  kicker: string;
  title: string;
  lede?: ReactNode;
  aside?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="rr-phead">
      <div className="rr-phead-light" aria-hidden="true" />
      <div className="rr-wrap rr-phead-inner">
        <div className="rr-phead-text">
          <Cartouche>{kicker}</Cartouche>
          <h1 className="rr-display" data-rr-rise="">
            {title}
          </h1>
          {lede ? (
            <p className="rr-lede" data-rr-rise="">
              {lede}
            </p>
          ) : null}
          {children}
        </div>
        {aside ? <div className="rr-phead-aside">{aside}</div> : null}
      </div>
      <div className="rr-wrap">
        <PeelRule />
      </div>
    </section>
  );
}

/** A section title with its kicker, used down every page. */
export function SectionHead({ kicker, title, id, lede }: { kicker?: string; title: string; id?: string; lede?: ReactNode }) {
  return (
    <header className="rr-shead">
      {kicker ? <Cartouche>{kicker}</Cartouche> : null}
      <h2 className="rr-title" id={id} data-rr-rise="">
        {title}
      </h2>
      {lede ? (
        <p className="rr-lede" data-rr-rise="">
          {lede}
        </p>
      ) : null}
    </header>
  );
}

/** The foot of a page: a closing line under candlelight, then the way to a table. */
export function ClosingBand({ line, body, children }: { line: string; body?: string; children?: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-closing">
      <div className="rr-closing-light" aria-hidden="true" />
      <div className="rr-wrap rr-closing-inner">
        <Candle className="rr-closing-candle" />
        <p className="rr-title rr-closing-line" data-rr-rise="">
          {line}
        </p>
        {body ? (
          <p className="rr-lede" data-rr-rise="">
            {body}
          </p>
        ) : null}
        <div className="rr-closing-actions">
          {children ?? (
            <Link to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-gilt">
              {t('site.closing.reserve', { defaultValue: 'Take a table' })}
            </Link>
          )}
        </div>
      </div>
    </section>
  );
}

/** Format kronor in the reader's locale: the restaurant charges SEK wherever you read from. */
export function useKronor(): (amount: number) => string {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  return useCallback(
    (amount: number) =>
      new Intl.NumberFormat(i18n.language || 'en', { style: 'currency', currency: 'SEK', maximumFractionDigits: 0 }).format(amount),
    [i18n.language],
  );
}
