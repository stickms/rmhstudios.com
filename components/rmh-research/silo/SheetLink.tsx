/**
 * A sheet of the wall as a real link, shared by the home document (SiloHome.tsx) and every place's document
 * (paper/PlaceSheet.tsx): the same sheet reaches the same address through the same typed route, so the room and the
 * document never disagree. A plain click is the room's trip; a modified one is the browser's own.
 */
import { type FocusEvent, type ReactNode } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { paperLink } from '../paper-link';
import { PAGE_TO, type SiloTarget } from './silo-data';
import type { SiloRecord } from './silo-types';

export type OnFocus = (e: FocusEvent<HTMLElement>) => void;
type OnClick = () => void;

export interface SheetLinkProps {
  target: SiloTarget;
  className: string;
  onFocus?: OnFocus;
  /** Focus left the link: the room takes the ring off its sheet. */
  onBlur?: () => void;
  onClick?: OnClick;
  /** The one sheet of a failed place asks again. */
  retry?: () => void;
  'aria-current'?: 'true';
  children: ReactNode;
}

/** A sheet that leaves the page, as a real link. */
export function SheetLink({ target, className, onFocus, onBlur, onClick, retry, children, ...aria }: SheetLinkProps) {
  const router = useRouter();
  const rest = { className, onFocus, onBlur, onClick, ...aria };
  switch (target.kind) {
    case 'retry':
      return (
        // ui-handrolled-ok: the microsite's own paper kit draws this control, it takes no site-tier primitive
        <button type="button" className={className} onFocus={onFocus} onBlur={onBlur} onClick={() => retry?.()} {...aria}>
          {children}
        </button>
      );
    case 'field':
      return (
        <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: target.slug }} {...rest}>
          {children}
        </Link>
      );
    case 'researcher':
      return (
        <Link to="/rmh-research/authors/$authorId" params={{ authorId: target.id }} {...rest}>
          {children}
        </Link>
      );
    case 'reader':
      return (
        <Link to="/rmh-research/read/$paperId" params={{ paperId: target.workId }} {...rest}>
          {children}
        </Link>
      );
    case 'search':
      return (
        <Link to="/rmh-research/search" search={{ q: target.q }} {...rest}>
          {children}
        </Link>
      );
    case 'page':
      return (
        <Link to={PAGE_TO[target.page]} {...rest}>
          {children}
        </Link>
      );
    case 'paper':
      return <PaperLink workId={target.workId} {...rest}>{children}</PaperLink>;
    case 'href':
      return (
        <a
          href={target.href}
          className={className}
          onFocus={onFocus}
          onBlur={onBlur}
          {...aria}
          onClick={(e) => {
            // a plain click is the room's trip; a modified one is the browser's own
            if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            e.preventDefault();
            onClick?.();
            void router.navigate({ href: target.href });
          }}
        >
          {children}
        </a>
      );
    case 'external':
      return (
        <a href={target.href} rel="noopener noreferrer" {...rest}>
          {children}
        </a>
      );
  }
}

/** A link to a paper's own page, through `paperLink`, so a DOI never lands in the `$paperId` segment. */
function PaperLink({ workId, className, onFocus, onBlur, onClick, children }: { workId: string; className: string; onFocus?: OnFocus; onBlur?: () => void; onClick?: OnClick; children: ReactNode }) {
  const link = paperLink(workId);
  if (!link) return null;
  if (link.kind === 'external') {
    return (
      <a href={link.href} rel="noopener noreferrer" className={className} onFocus={onFocus} onBlur={onBlur}>
        {children}
      </a>
    );
  }
  return link.to === '/rmh-research/paper/doi/$' ? (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus} onBlur={onBlur} onClick={onClick}>
      {children}
    </Link>
  ) : (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus} onBlur={onBlur} onClick={onClick}>
      {children}
    </Link>
  );
}

/** A sheet's wall face as a row: its title, then the kind and the meta line in the typed hand. */
export function Face({ record }: { record: SiloRecord }) {
  return (
    <>
      <bdi dir="auto" className="pp-home-title">
        {record.title}
      </bdi>
      <span className="pp-home-typed">
        <span className="pp-home-kind">{record.kind}</span>
        {record.meta ? (
          <bdi dir="auto" className="pp-home-meta">
            {record.meta}
          </bdi>
        ) : null}
        {record.note ? (
          <bdi dir="auto" className="pp-home-note">
            {record.note}
          </bdi>
        ) : null}
      </span>
    </>
  );
}

