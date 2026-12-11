/**
 * RMH Deeplink's shared pieces: links and the inline citation. The bar, menu and footer are in `Chrome.tsx`; the
 * reference list is `RefList.tsx`.
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import type { AnchorHTMLAttributes } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { CapabilityId, DeeplinkPage, RegionId } from '@/lib/deeplink/site';
import { citation, shortCite } from './data/citations';
import type { CitationId } from './data/citations';

export type DlTo =
  | '/deeplink'
  | `/deeplink/${DeeplinkPage}`
  | `/deeplink/capabilities/${CapabilityId}`
  | `/deeplink/atlas/${RegionId}`;

type DlLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & {
  to: DlTo;
  hash?: string;
  /** `exact` keeps a link from counting as the current page on the pages beneath it (the navigation sets it). */
  activeOptions?: { exact?: boolean; includeHash?: boolean };
};

/** A router `Link` for any Deeplink path; the parameterised ones become their `$param` route. */
export function DlLink({ to, hash, ...rest }: DlLinkProps) {
  const cap = /^\/deeplink\/capabilities\/([^/]+)$/.exec(to);
  if (cap) return <Link to="/deeplink/capabilities/$id" params={{ id: cap[1]! }} hash={hash} {...rest} />;
  const reg = /^\/deeplink\/atlas\/([^/]+)$/.exec(to);
  if (reg) return <Link to="/deeplink/atlas/$region" params={{ region: reg[1]! }} hash={hash} {...rest} />;
  // Every single page is a static route of its own; `$page` only answers the retired addresses.
  if (to === '/deeplink/overview') return <Link to="/deeplink/overview" hash={hash} {...rest} />;
  if (to === '/deeplink/instrument') return <Link to="/deeplink/instrument" hash={hash} {...rest} />;
  if (to === '/deeplink/methods') return <Link to="/deeplink/methods" hash={hash} {...rest} />;
  if (to === '/deeplink/ethics') return <Link to="/deeplink/ethics" hash={hash} {...rest} />;
  if (to === '/deeplink/open-problems') return <Link to="/deeplink/open-problems" hash={hash} {...rest} />;
  if (to === '/deeplink/glossary') return <Link to="/deeplink/glossary" hash={hash} {...rest} />;
  if (to === '/deeplink/bibliography') return <Link to="/deeplink/bibliography" hash={hash} {...rest} />;
  if (to === '/deeplink/charter') return <Link to="/deeplink/charter" hash={hash} {...rest} />;
  if (to === '/deeplink/atlas') return <Link to="/deeplink/atlas" hash={hash} {...rest} />;
  if (to === '/deeplink/capabilities') return <Link to="/deeplink/capabilities" hash={hash} {...rest} />;
  if (to === '/deeplink/co-scientist') return <Link to="/deeplink/co-scientist" hash={hash} {...rest} />;
  return <Link to="/deeplink" hash={hash} {...rest} />;
}

/** An inline citation: "Gilja et al. 2012", linking to its bibliography entry, with the full reference as a title. */
export function Cite({ id }: { id: CitationId }) {
  const c = citation(id);
  return (
    <DlLink to="/deeplink/bibliography" hash={c.id} className="dl-cite" title={`${c.authors} (${c.year}). ${c.title}. ${c.venue}.`}>
      {shortCite(id)}
    </DlLink>
  );
}

/**
 * The trailing source list of a section: its own row, labelled "Sources:" in small caps, so it reads as a list of the
 * works the section rests on and not as a repeat of any parenthetical citation in the prose above it.
 */
export function Sources({ ids }: { ids: CitationId[] }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <p className="dl-sources">
      <span className="dl-sources-label">{t('shared.sources', { defaultValue: 'Sources' })}:</span>{' '}
      {ids.map((id, i) => (
        <span key={id}>
          {i ? ' · ' : ''}
          <Cite id={id} />
        </span>
      ))}
    </p>
  );
}
