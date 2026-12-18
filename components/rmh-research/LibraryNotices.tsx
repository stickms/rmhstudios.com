/**
 * Notices on kept papers (retractions, expressions of concern, corrections). The library asks Crossref, once its list
 * has drawn, for the notices on the member's papers. A part above the papers names each paper that has one, as a
 * `Notice` with its kind in the stamp; each row of the shelf carries the same stamp. A sentence under the shelf says
 * how many papers were checked, so "nothing listed" is never read as "nothing wrong" when Crossref did not answer.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { LibraryNotice, LibraryNoticesResponse } from '@/lib/rmh-research/library-notices.contract';
import { libraryNoticesQueryOptions } from '@/lib/rmh-research/library-notices.queries';
import { groupOf, type Notice } from '@/lib/rmh-research/scholar/notices';
import { paperLink } from './paper-link';
import { Notice as PaperNotice, Stamp } from './paper/controls';
import { formatFigure } from './paper/figures';
import { useKindWord } from './RecordChecks';

const NS = 'c-rmh-research';

/** The notice a row names: the latest of the most severe group, or the latest notice. */
export function leadNotice(item: LibraryNotice): Notice {
  const inGroup = item.group ? item.notices.filter((n) => groupOf(n.kind) === item.group) : [];
  return (inGroup.length ? inGroup : item.notices).at(-1)!;
}

export function useLibraryNotices(enabled: boolean) {
  return useQuery(libraryNoticesQueryOptions(enabled));
}

/** A paper's name as a link to its page (a DOI goes to the splat route), or plain text when nowhere is safe. */
export function PaperName({ id, className, children }: { id: string; className?: string; children: ReactNode }) {
  const link = paperLink(id);
  if (!link) return <span className={className}>{children}</span>;
  if (link.kind === 'external') {
    return (
      <a className={className} href={link.href} target="_blank" rel="noopener noreferrer">
        {children}
      </a>
    );
  }
  return link.to === '/rmh-research/paper/doi/$' ? (
    <Link className={className} to="/rmh-research/paper/doi/$" params={link.params}>
      {children}
    </Link>
  ) : (
    <Link className={className} to="/rmh-research/paper/$paperId" params={link.params}>
      {children}
    </Link>
  );
}

/** The stamp on a row of the shelf: the notice's kind, framed, in the alert red for a withdrawal. */
export function NoticeMark({ item }: { item: LibraryNotice }) {
  const kind = useKindWord();
  return <Stamp tone={item.group === 'withdrawn' ? 'alert' : 'note'}>{kind(leadNotice(item))}</Stamp>;
}

/** The papers with a notice, one `Notice` each. Nothing is drawn while it is read or when there are none. */
export function NoticesList({ data }: { data: LibraryNoticesResponse | undefined }) {
  const { t } = useTranslation(NS);
  const kind = useKindWord();
  if (!data || data.items.length === 0) return null;
  return (
    <>
      {data.items.map((item) => (
        <PaperNotice key={item.workId} stamp={kind(leadNotice(item))} tone={item.group === 'withdrawn' ? 'stamp' : 'ink'}>
          <p>
            <PaperName id={item.workId} className="pp-lib-link">
              <bdi dir="auto">{item.title}</bdi>
            </PaperName>
          </p>
        </PaperNotice>
      ))}
      <p className="pp-lib-note">{t('rr-lbn-source', { defaultValue: 'From Crossref, which carries Retraction Watch records.' })}</p>
    </>
  );
}

/** How many kept papers were checked, under the shelf. */
export function NoticesBasis({ data, failed }: { data: LibraryNoticesResponse | undefined; failed: boolean }) {
  const { t, i18n } = useTranslation(NS);
  const fig = (n: number) => formatFigure(n, i18n.language);
  if (failed || data?.status === 'down') {
    return (
      <p className="pp-lib-note" role="status" dir="auto">
        {t('rr-lbn-down', { defaultValue: 'Crossref did not answer, so notices were not checked.' })}
      </p>
    );
  }
  if (!data || data.withDoi === 0) return null;
  return (
    <p className="pp-lib-note" dir="auto">
      {data.capped
        ? t('rr-lbn-checked-capped', {
            defaultValue: 'Checked for notices: the {{checked}} most recently touched of your {{withDoi}} saved papers that have a DOI.',
            checked: fig(data.asked),
            withDoi: fig(data.withDoi),
          })
        : t('rr-lbn-checked', {
            defaultValue: 'Checked {{checked}} of your {{withDoi}} saved papers that have a DOI.',
            checked: fig(data.resolved),
            withDoi: fig(data.withDoi),
          })}
      {data.status === 'partial'
        ? ` ${t('rr-lbn-partial', { defaultValue: 'Crossref answered for {{resolved}} of {{asked}}.', resolved: fig(data.resolved), asked: fig(data.asked) })}`
        : null}
    </p>
  );
}
