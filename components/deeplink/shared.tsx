/**
 * RMH Deeplink's shared pieces: links, and (until the pages that use them are redesigned) page heroes, citations and
 * section heads. The bar, menu and footer are in `Chrome.tsx`.
 * Everything renders complete in server HTML; scripts only add behaviour.
 */
import type { AnchorHTMLAttributes, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { CapabilityId, DeeplinkPage, RegionId } from '@/lib/deeplink/site';
import { citation, shortCite } from './data/citations';
import type { CitationId } from './data/citations';
import { Astrolabe, Cartouche, GiltRule } from './ornament';

export type DlTo =
  | '/deeplink'
  | `/deeplink/${DeeplinkPage}`
  | `/deeplink/capabilities/${CapabilityId}`
  | `/deeplink/atlas/${RegionId}`;

type DlLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href'> & { to: DlTo; hash?: string };

/** A router `Link` for any Deeplink path; the parameterised ones become their `$param` route. */
export function DlLink({ to, hash, ...rest }: DlLinkProps) {
  const cap = /^\/deeplink\/capabilities\/([^/]+)$/.exec(to);
  if (cap) return <Link to="/deeplink/capabilities/$id" params={{ id: cap[1]! }} hash={hash} {...rest} />;
  const reg = /^\/deeplink\/atlas\/([^/]+)$/.exec(to);
  if (reg) return <Link to="/deeplink/atlas/$region" params={{ region: reg[1]! }} hash={hash} {...rest} />;
  // The redesigned pages are static routes of their own, ahead of the `$page` record.
  if (to === '/deeplink/glossary') return <Link to="/deeplink/glossary" hash={hash} {...rest} />;
  if (to === '/deeplink/bibliography') return <Link to="/deeplink/bibliography" hash={hash} {...rest} />;
  if (to === '/deeplink/charter') return <Link to="/deeplink/charter" hash={hash} {...rest} />;
  if (to === '/deeplink/atlas') return <Link to="/deeplink/atlas" hash={hash} {...rest} />;
  if (to === '/deeplink/capabilities') return <Link to="/deeplink/capabilities" hash={hash} {...rest} />;
  if (to === '/deeplink/co-scientist') return <Link to="/deeplink/co-scientist" hash={hash} {...rest} />;
  const page = /^\/deeplink\/([^/]+)$/.exec(to);
  if (page) return <Link to="/deeplink/$page" params={{ page: page[1]! }} hash={hash} {...rest} />;
  return <Link to="/deeplink" hash={hash} {...rest} />;
}

/* ── page furniture ──────────────────────────────────────────────────────── */

/** The opening of an interior page: a plate number, a title in a cartouche, and a lede. */
export function PageHero({ plate, label, title, lede }: { plate: string; label: string; title: string; lede?: ReactNode }) {
  return (
    <header className="dl-phero">
      <Astrolabe className="dl-phero-astrolabe" />
      <div className="dl-wrap dl-phero-inner">
        <p className="dl-sc dl-phero-plate">{plate}</p>
        <Cartouche as="h1" label={label}>
          {title}
        </Cartouche>
        {lede ? <p className="dl-lede dl-phero-lede">{lede}</p> : null}
      </div>
    </header>
  );
}

/** A numbered section head on the page's spine. */
export function SectionHead({ id, label, title }: { id?: string; label: string; title: string }) {
  return (
    <div className="dl-shead dl-rise">
      <span className="dl-sc dl-shead-label">{label}</span>
      <h2 id={id} className="dl-shead-title">
        {title}
      </h2>
      <GiltRule className="dl-shead-rule" />
    </div>
  );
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

/** A list of references in full, for the foot of a plate. */
export function References({ ids, title }: { ids: readonly CitationId[]; title: string }) {
  return (
    <aside className="dl-refs">
      <h3 className="dl-sc dl-refs-title">{title}</h3>
      <ol className="dl-refs-list">
        {ids.map((id) => {
          const c = citation(id);
          return (
            <li key={id}>
              <span className="dl-ref-authors">{c.authors}</span> ({c.year}). <cite>{c.title}</cite>.{' '}
              <span className="dl-ref-venue">{c.venue}</span>
              {c.where ? ` ${c.where}` : ''}.
            </li>
          );
        })}
      </ol>
    </aside>
  );
}

/** A labelled pair of links to go on at the foot of a page. */
export function NextPlates({ links }: { links: { to: DlTo; label: string; line: string }[] }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <nav className="dl-next dl-wrap" aria-label={t('next.label', { defaultValue: 'Where to go next' })}>
      {links.map((l) => (
        <DlLink key={l.to} to={l.to} className="dl-next-card dl-rise">
          <span className="dl-next-label">{l.label}</span>
          <span className="dl-next-line">{l.line}</span>
        </DlLink>
      ))}
    </nav>
  );
}
