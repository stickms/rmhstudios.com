/**
 * Notices on saved papers (PR3, F7): the library asks Crossref, once its list has drawn, for the retractions,
 * expressions of concern and corrections on the member's papers. A short list above the shelf names each paper with
 * a notice and links to its page, where the notices are listed in full. Each row of the shelf carries the same mark
 * in words. A line under the shelf says how many papers were checked, so "nothing listed" is never read as "nothing
 * wrong" when Crossref did not answer for some of them.
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { LibraryNotice, LibraryNoticesResponse } from '@/lib/rmh-research/library-notices.contract';
import { libraryNoticesQueryOptions } from '@/lib/rmh-research/library-notices.queries';
import { groupOf, type Notice } from '@/lib/rmh-research/scholar/notices';
import { ARRIVE_CLASS } from './arrive';
import { formatFigure } from './notation';
import { useKindWord } from './RecordChecks';
import { PaperA } from './rows';

const NS = 'c-rmh-research';

/** The notice a row names: the latest of the most severe group, or the latest notice. */
export function leadNotice(item: LibraryNotice): Notice {
  const inGroup = item.group ? item.notices.filter((n) => groupOf(n.kind) === item.group) : [];
  return (inGroup.length ? inGroup : item.notices).at(-1)!;
}

export function useLibraryNotices(enabled: boolean) {
  return useQuery(libraryNoticesQueryOptions(enabled));
}

/** "Has a notice: Retraction", for a row of the shelf. */
export function NoticeMark({ item }: { item: LibraryNotice }) {
  const { t } = useTranslation(NS);
  const kind = useKindWord();
  return (
    <p className="lb-notice" data-group={item.group ?? 'other'} dir="auto">
      <PaperA id={item.workId} className="rr-link">
        {t('rr-lbn-has', { defaultValue: 'Has a notice: {{kind}}', kind: kind(leadNotice(item)) })}
      </PaperA>
    </p>
  );
}

/** The papers with a notice, above the shelf. Nothing is drawn while it is read or when there are none. */
export function NoticesSummary({ data }: { data: LibraryNoticesResponse | undefined }) {
  const { t, i18n } = useTranslation(NS);
  const kind = useKindWord();
  if (!data || data.items.length === 0) return null;
  return (
    <section className={`lb-notices ${ARRIVE_CLASS}`} aria-labelledby="lb-notices-h">
      <h2 id="lb-notices-h" className="lb-notices-h">
        {t('rr-lbn-found', { defaultValue: 'Notices on saved papers: {{n}}', n: formatFigure(data.items.length, i18n.language) })}
      </h2>
      <ul className="lb-notices-list">
        {data.items.map((item) => (
          <li key={item.workId} data-group={item.group ?? 'other'}>
            <PaperA id={item.workId} className="lb-notices-title rr-src">
              <bdi dir="auto">{item.title}</bdi>
            </PaperA>
            <span className="lb-notices-kind" dir="auto">
              {t('rr-lbn-has', { defaultValue: 'Has a notice: {{kind}}', kind: kind(leadNotice(item)) })}
            </span>
          </li>
        ))}
      </ul>
      <p className="lb-notices-src" dir="auto">
        {t('rr-lbn-source', { defaultValue: 'From Crossref, which carries Retraction Watch records.' })}
      </p>
    </section>
  );
}

/** How many saved papers were checked, under the shelf. */
export function NoticesBasis({ data, failed }: { data: LibraryNoticesResponse | undefined; failed: boolean }) {
  const { t, i18n } = useTranslation(NS);
  const fig = (n: number) => formatFigure(n, i18n.language);
  if (failed || data?.status === 'down') {
    return (
      <p className="lb-notices-basis" role="status" dir="auto">
        {t('rr-lbn-down', { defaultValue: 'Crossref did not answer, so notices were not checked.' })}
      </p>
    );
  }
  if (!data || data.withDoi === 0) return null;
  return (
    <p className="lb-notices-basis" dir="auto">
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
