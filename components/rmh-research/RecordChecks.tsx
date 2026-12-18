/**
 * Record checks (PR3 F3): the notices Crossref holds on a paper, Retraction Watch's among them, and every copy OpenAlex
 * lists with its version and licence. Everything here is record data: the kind, date and link are the source's, and the
 * source is always named. Public: no account and no OpenAlex credit.
 *
 * Absence is never a clean bill: an empty list reads "No notice is recorded in Crossref or Retraction Watch", with
 * "That is not proof none exists.", and a Crossref failure reads "not checked", never "none".
 */
import type { ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { bannerGroup, flagWithoutNotice, type Notice as NoticeRecord, type NoticeKind, type NoticesResponse } from '@/lib/rmh-research/scholar/notices';
import { noticesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Copy, Work } from '@/lib/rmh-research/scholar/types';
import { Act, Notice } from './paper/controls';
import { Row, Rows } from './paper/lists';
import { Part } from './paper/Sheet';
import { paperTarget } from './paper-link';

const NS = 'c-rmh-research';

/** The notices on a paper's DOI. Off for a paper without one. */
export function useNotices(work: Pick<Work, 'ids'>) {
  return useQuery(noticesQueryOptions(work.ids.doi ?? null));
}

export function useKindWord() {
  const { t } = useTranslation(NS);
  return (n: NoticeRecord): string => {
    const words: Record<NoticeKind, string> = {
      retraction: t('rr-nc-kind-retraction', { defaultValue: 'Retraction' }),
      'partial-retraction': t('rr-nc-kind-partial', { defaultValue: 'Partial retraction' }),
      withdrawal: t('rr-nc-kind-withdrawal', { defaultValue: 'Withdrawal' }),
      removal: t('rr-nc-kind-removal', { defaultValue: 'Removal' }),
      'expression-of-concern': t('rr-nc-kind-concern', { defaultValue: 'Expression of concern' }),
      correction: t('rr-nc-kind-correction', { defaultValue: 'Correction' }),
      erratum: t('rr-nc-kind-erratum', { defaultValue: 'Erratum' }),
      addendum: t('rr-nc-kind-addendum', { defaultValue: 'Addendum' }),
      reinstatement: t('rr-nc-kind-reinstatement', { defaultValue: 'Reinstatement' }),
      'new-version': t('rr-nc-kind-new-version', { defaultValue: 'New version' }),
      other: n.label || t('rr-nc-kind-other', { defaultValue: 'Notice' }),
    };
    return words[n.kind];
  };
}

function useDay() {
  const { i18n } = useTranslation(NS);
  return (iso: string | null): string | null => {
    if (!iso) return null;
    if (/^\d{4}$/.test(iso)) return iso;
    const d = new Date(iso.length === 7 ? `${iso}-01T00:00:00Z` : iso.length === 10 ? `${iso}T00:00:00Z` : iso);
    if (Number.isNaN(d.getTime())) return iso;
    return new Intl.DateTimeFormat(i18n.language, iso.length === 7 ? { year: 'numeric', month: 'long', timeZone: 'UTC' } : { dateStyle: 'long', timeZone: 'UTC' }).format(d);
  };
}

type Group = ReturnType<typeof bannerGroup>;

/** The word a stamp carries for a group of notices, and whether it is the red one. Null when there is nothing to stamp. */
export function useNoticeStamp(work: Pick<Work, 'ids' | 'retracted'>): { word: string; alert: boolean } | null {
  const { t } = useTranslation(NS);
  const group = bannerGroup(useNotices(work).data?.notices ?? []);
  if (group === 'withdrawn' || (!group && work.retracted)) return { word: t('rr-row-retracted', { defaultValue: 'Retracted' }), alert: true };
  if (group === 'concern') return { word: t('pp-nc-stamp-concern', { defaultValue: 'Concern' }), alert: true };
  if (group) return { word: t('pp-nc-stamp-corrected', { defaultValue: 'Corrected' }), alert: false };
  return null;
}

function useBannerLine() {
  const { t } = useTranslation(NS);
  return (group: Group, retractedFlag: boolean): string =>
    group === 'withdrawn' || (!group && retractedFlag)
      ? t('rr-nc-banner-withdrawn', { defaultValue: 'This paper has been retracted or withdrawn.' })
      : group === 'concern'
        ? t('rr-nc-banner-concern', { defaultValue: 'An expression of concern has been published about this paper.' })
        : t('rr-nc-banner-corrected', { defaultValue: 'This paper has a published correction.' });
}

/**
 * The notice above a paper's title (or, `compact`, above the reader's pages). OpenAlex's own retracted flag shows at
 * once; Crossref's notices refine it when they arrive. Nothing is reserved while loading, so nothing shifts.
 */
export function NoticeBanner({ work, compact = false }: { work: Pick<Work, 'id' | 'ids' | 'retracted'>; compact?: boolean }) {
  const { t } = useTranslation(NS);
  const q = useNotices(work);
  const stamp = useNoticeStamp(work);
  const bannerLine = useBannerLine();
  const notices = q.data?.notices ?? [];
  const group = bannerGroup(notices);
  const flagOnly = q.isSuccess && flagWithoutNotice(work.retracted, notices);
  if (!stamp) return null;
  const target = paperTarget(work.id);
  return (
    <Notice stamp={stamp.word} tone={stamp.alert ? 'stamp' : 'ink'}>
      <p>
        <strong>{bannerLine(group, work.retracted)}</strong>
      </p>
      {flagOnly ? (
        <p>{t('rr-nc-flag-only', { defaultValue: 'OpenAlex marks this paper as retracted. Crossref holds no notice for it.' })}</p>
      ) : !group && work.retracted ? (
        <p>{t('rr-nc-flag-openalex', { defaultValue: 'According to OpenAlex.' })}</p>
      ) : (
        <p>
          {notices.some((n) => n.source === 'retraction-watch')
            ? t('rr-nc-by-rw', { defaultValue: 'Recorded by Retraction Watch, via Crossref' })
            : t('rr-nc-by-publisher', { defaultValue: 'Deposited by the publisher in Crossref' })}
        </p>
      )}
      {compact && target ? <Act {...target}>{t('rr-nc-see-notices', { defaultValue: 'See the notices on the paper page' })}</Act> : null}
    </Notice>
  );
}

/** Where a notice came from, in words. */
function useBy() {
  const { t } = useTranslation(NS);
  return (n: NoticeRecord): string =>
    n.source === 'retraction-watch'
      ? t('rr-nc-by-rw', { defaultValue: 'Recorded by Retraction Watch, via Crossref' })
      : t('rr-nc-by-publisher', { defaultValue: 'Deposited by the publisher in Crossref' });
}
function NoticeList({ list }: { list: readonly NoticeRecord[] }) {
  const { t } = useTranslation(NS);
  const kindWord = useKindWord();
  const day = useDay();
  const by = useBy();
  return (
    <Rows>
      {list.map((n, i) => (
        <Row key={`${n.doi ?? ''}-${n.kind}-${i}`}>
          <p>
            <strong>{kindWord(n)}</strong>
            {n.date ? <span className="pp-wk-typed">{day(n.date)}</span> : null}
          </p>
          <p className="pp-wk-note">{by(n)}</p>
          {n.doi ? (
            <Act href={`https://doi.org/${n.doi}`} external>
              {t('rr-nc-read', { defaultValue: 'Read the notice' })}
            </Act>
          ) : null}
        </Row>
      ))}
    </Rows>
  );
}

/** Whether the paper has a notice to show in the Notice part: a notice in Crossref, a notice about it, or OpenAlex's flag. */
function hasNotice(data: NoticesResponse | undefined, work: Pick<Work, 'retracted'>): boolean {
  return work.retracted || !!data?.notices.length || !!data?.noticeFor.length;
}

/**
 * The paper's Notice part: the banner, then each notice with its kind, date, source and link. Absent when there is
 * none; the Record then says so in a row (`useNoticeRow`), because absence is never a clean bill.
 */
export function NoticesPart({ work }: { work: Pick<Work, 'id' | 'ids' | 'retracted'> }) {
  const { t } = useTranslation(NS);
  const q = useNotices(work);
  const kindWord = useKindWord();
  const day = useDay();
  if (!hasNotice(q.data, work)) return null;
  const data = q.data;
  return (
    <Part label={t('pp-wk-part-notice', { defaultValue: 'Notice' })} id="notice">
      <NoticeBanner work={work} />
      {data?.noticeFor.length ? (
        <Rows>
          {data.noticeFor.map((n, i) => (
            <Row key={`${n.doi ?? ''}-${i}`}>
              <p>
                <strong>{kindWord(n)}</strong> {t('rr-nc-is-notice', { defaultValue: 'This record is a notice about' })}{' '}
                {n.doi ? <Act {...paperTarget(`doi:${n.doi}`)!}>{n.doi}</Act> : null}
              </p>
            </Row>
          ))}
        </Rows>
      ) : null}
      {data?.notices.length ? <NoticeList list={data.notices} /> : null}
      {data ? (
        <p className="pp-wk-note">
          {t('rr-nc-checked', { defaultValue: 'Checked on {{date}}.', date: day(data.readAt.slice(0, 10)) })}{' '}
          {t('rr-nc-credit', { defaultValue: 'Retraction data from Retraction Watch, through Crossref.' })}
        </p>
      ) : null}
    </Part>
  );
}

/**
 * The Record's "Notices" row for a paper with no notice: what was and was not checked, never "none" for a check that
 * failed. Null while Crossref is being asked, and when the Notice part shows instead.
 */
export function useNoticeRow(work: Pick<Work, 'ids' | 'retracted'>): { label: string; value: ReactNode } | null {
  const { t } = useTranslation(NS);
  const q = useNotices(work);
  const label = t('rr-nc-title', { defaultValue: 'Notices' });
  if (!work.ids.doi) return { label, value: t('rr-nc-no-doi', { defaultValue: 'This paper has no DOI, so Crossref cannot be asked about notices.' }) };
  if (q.isPending) return null;
  if (q.isError) {
    return {
      label,
      value: (
        <span role="alert">
          {t('rr-nc-down', { defaultValue: 'Crossref did not answer, so notices were not checked.' })}{' '}
          <Act onClick={() => void q.refetch()}>{t('rr-retry', { defaultValue: 'Try again' })}</Act>
        </span>
      ),
    };
  }
  if (hasNotice(q.data, work)) return null;
  return {
    label,
    value: !q.data.inCrossref
      ? t('rr-nc-not-in-crossref', { defaultValue: 'Crossref does not hold this DOI. It may be registered elsewhere, such as DataCite.' })
      : t('rr-nc-none', { defaultValue: 'No notice is recorded in Crossref or Retraction Watch. That is not proof none exists.' }),
  };
}

export function useLicenceWord() {
  const { t } = useTranslation(NS);
  return (licence: string | null): string => {
    if (!licence) return t('rr-cpy-licence-none', { defaultValue: 'No licence stated' });
    if (licence === 'publisher-specific-oa' || licence === 'other-oa') return t('rr-cpy-licence-own', { defaultValue: "The publisher's own terms" });
    if (licence === 'public-domain') return t('rr-cpy-licence-pd', { defaultValue: 'Public domain' });
    // `cc-by-nc-nd` and the like are names in their own right; they are shown as the licence writes them.
    return licence.toUpperCase().replace(/^CC-/, 'CC ');
  };
}

/**
 * Every copy OpenAlex lists, when there is more than one: version, host, licence, and whether it opens here (`readable`:
 * the paper page's own reading that the site's reader can open this paper). A list for the Record's copies row.
 */
export function CopiesPanel({ copies, workId, readable }: { copies: readonly Copy[]; workId: string; readable: boolean }) {
  const { t } = useTranslation(NS);
  const licenceWord = useLicenceWord();
  if (copies.length < 2) return null;
  const versionWord = (c: Copy) =>
    c.version === 'submitted'
      ? t('rr-cpy-submitted', { defaultValue: 'Submitted version (preprint)' })
      : c.version === 'accepted'
        ? t('rr-cpy-accepted', { defaultValue: 'Accepted manuscript' })
        : c.version === 'published'
          ? t('rr-cpy-published', { defaultValue: 'Published version' })
          : t('rr-cpy-version-unstated', { defaultValue: 'Version not stated' });
  return (
    <ul className="pp-wk-copies">
      {copies.map((c, i) => {
        const href = c.landingUrl ?? c.pdfUrl;
        const host = c.host ?? t('rr-cpy-host-unnamed', { defaultValue: 'Host not named' });
        return (
          <li key={`${c.landingUrl ?? c.pdfUrl ?? ''}-${i}`}>
            <span className="pp-wk-typed">{versionWord(c)}</span>
            {href ? (
              <Act href={href} external>
                {host}
              </Act>
            ) : (
              <span>{host}</span>
            )}
            <span className="pp-wk-note">
              {c.free ? t('rr-cpy-free', { defaultValue: 'Free to read' }) : t('rr-cpy-not-free', { defaultValue: 'Not listed as free to read' })}
              {' · '}
              {licenceWord(c.licence)}
            </span>
            {c.reusable && readable ? (
              <Act to="/rmh-research/read/$paperId" params={{ paperId: workId }}>
                {t('rr-cpy-opens-here', { defaultValue: "Opens in the site's reader" })}
              </Act>
            ) : null}
          </li>
        );
      })}
    </ul>
  );
}
