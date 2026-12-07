/**
 * Rebar & Rutabaga: the typed link and kronor formatter every page uses. The nav, overlay, footer and wipe are in
 * Chrome.tsx. Everything renders whole in server HTML; scripts only add behaviour.
 */
import { useCallback } from 'react';
import type { AnchorHTMLAttributes } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';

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

/** Format kronor in the reader's locale: the restaurant charges SEK wherever you read from. */
export function useKronor(): (amount: number) => string {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  return useCallback(
    (amount: number) =>
      new Intl.NumberFormat(i18n.language || 'en', {
        style: 'currency',
        currency: 'SEK',
        maximumFractionDigits: 0,
      }).format(amount),
    [i18n.language],
  );
}
