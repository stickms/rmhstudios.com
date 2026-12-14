/**
 * Record checks (PR3 F3): the notices Crossref holds on a paper, Retraction Watch's among them, and every copy OpenAlex
 * lists with its version and licence. Everything here is record data in the stated hand: the kind, date and link are
 * the source's, and the source is always named. Public: no account and no OpenAlex credit.
 *
 * Absence is never a clean bill: an empty list reads "No notice is recorded in Crossref or Retraction Watch", with
 * "That is not proof none exists.", and a Crossref failure reads "not checked", never "none".
 */
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { bannerGroup, flagWithoutNotice, type Notice, type NoticeKind, type NoticesResponse } from '@/lib/rmh-research/scholar/notices';
import { noticesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Copy, Work } from '@/lib/rmh-research/scholar/types';
import { Differs, Stroke, Tee, Tick } from './notation';
import { PaperA } from './rows';

const NS = 'c-rmh-research';

/** The notices on a paper's DOI. Off for a paper without one. */
export function useNotices(work: Pick<Work, 'ids'>) {
  return useQuery(noticesQueryOptions(work.ids.doi ?? null));
}

export function useKindWord() {
  const { t } = useTranslation(NS);
  return (n: Notice): string => {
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

/**
 * The banner above a paper's title (or, `compact`, above the reader's pages). OpenAlex's own retracted flag shows at
 * once; Crossref's notices refine it when they arrive. Nothing is reserved while loading, so nothing shifts.
 */
export function NoticeBanner({ work, compact = false }: { work: Pick<Work, 'id' | 'ids' | 'retracted'>; compact?: boolean }) {
  const { t } = useTranslation(NS);
  const q = useNotices(work);
  const notices = q.data?.notices ?? [];
  const group = bannerGroup(notices);
  const flagOnly = q.isSuccess && flagWithoutNotice(work.retracted, notices);
  if (!group && !work.retracted) return null;
  const line =
    group === 'withdrawn' || (!group && work.retracted)
      ? t('rr-nc-banner-withdrawn', { defaultValue: 'This paper has been retracted or withdrawn.' })
      : group === 'concern'
        ? t('rr-nc-banner-concern', { defaultValue: 'An expression of concern has been published about this paper.' })
        : t('rr-nc-banner-corrected', { defaultValue: 'This paper has a published correction.' });
  const mark =
    group === 'withdrawn' || (!group && work.retracted) ? (
      <>
        <Tee />
        <Tick label={t('rr-nc-mark-withdrawn', { defaultValue: 'withdrawn' })} />
      </>
    ) : group === 'concern' ? (
      <>
        <Tee />
        <Stroke pattern="dashed" label={t('rr-nc-mark-concern', { defaultValue: 'in question' })} />
      </>
    ) : (
      <>
        <Tee />
        <Differs />
      </>
    );
  return (
    <div className={compact ? 'rr-nc-banner rr-nc-banner--compact' : 'rr-nc-banner'} role="note" data-group={group ?? 'withdrawn'}>
      <p className="rr-nc-banner__line">
        <span className="rr-nc-banner__mark">{mark}</span>
        <strong>{line}</strong>
      </p>
      {flagOnly ? (
        <p className="rr-nc-banner__by">{t('rr-nc-flag-only', { defaultValue: 'OpenAlex marks this paper as retracted. Crossref holds no notice for it.' })}</p>
      ) : !group && work.retracted ? (
        <p className="rr-nc-banner__by">{t('rr-nc-flag-openalex', { defaultValue: 'According to OpenAlex.' })}</p>
      ) : (
        <p className="rr-nc-banner__by">
          {notices.some((n) => n.source === 'retraction-watch')
            ? t('rr-nc-by-rw', { defaultValue: 'Recorded by Retraction Watch, via Crossref' })
            : t('rr-nc-by-publisher', { defaultValue: 'Deposited by the publisher in Crossref' })}
        </p>
      )}
      {compact ? (
        <p className="rr-nc-banner__by">
          <PaperA id={work.id} className="rr-link">
            {t('rr-nc-see-notices', { defaultValue: 'See the notices on the paper page' })}
          </PaperA>
        </p>
      ) : null}
    </div>
  );
}

function NoticeList({ list }: { list: readonly Notice[] }) {
  const { t } = useTranslation(NS);
  const kindWord = useKindWord();
  const day = useDay();
  return (
    <ul className="rr-nc-list">
      {list.map((n, i) => (
        <li key={`${n.doi ?? ''}-${n.kind}-${i}`} className="rr-nc-item">
          <p className="rr-nc-kind">
            <strong>{kindWord(n)}</strong>
            {n.date ? <span className="rr-nc-date rr-num">{day(n.date)}</span> : null}
          </p>
          <p className="rr-nc-by">
            {n.source === 'retraction-watch'
              ? t('rr-nc-by-rw', { defaultValue: 'Recorded by Retraction Watch, via Crossref' })
              : t('rr-nc-by-publisher', { defaultValue: 'Deposited by the publisher in Crossref' })}
          </p>
          {n.doi ? (
            <a className="rr-link rr-nc-link" href={`https://doi.org/${n.doi}`} target="_blank" rel="noopener">
              {t('rr-nc-read', { defaultValue: 'Read the notice' })}
            </a>
          ) : null}
        </li>
      ))}
    </ul>
  );
}

function Body({ data, work }: { data: NoticesResponse; work: Pick<Work, 'retracted'> }) {
  const { t } = useTranslation(NS);
  const kindWord = useKindWord();
  const day = useDay();
  return (
    <>
      {data.noticeFor.length ? (
        <ul className="rr-nc-list">
          {data.noticeFor.map((n, i) => (
            <li key={`${n.doi ?? ''}-${i}`} className="rr-nc-item">
              <p className="rr-nc-kind">
                <strong>{kindWord(n)}</strong>{' '}
                {t('rr-nc-is-notice', { defaultValue: 'This record is a notice about' })}{' '}
                {n.doi ? (
                  <PaperA id={`doi:${n.doi}`} className="rr-link rr-src">
                    {n.doi}
                  </PaperA>
                ) : null}
              </p>
            </li>
          ))}
        </ul>
      ) : null}
      {!data.inCrossref ? (
        <p className="wk-gloss-note">{t('rr-nc-not-in-crossref', { defaultValue: 'Crossref does not hold this DOI. It may be registered elsewhere, such as DataCite.' })}</p>
      ) : data.notices.length ? (
        <NoticeList list={data.notices} />
      ) : (
        <p className="wk-gloss-note">
          {t('rr-nc-none', { defaultValue: 'No notice is recorded in Crossref or Retraction Watch. That is not proof none exists.' })}
        </p>
      )}
      {flagWithoutNotice(work.retracted, data.notices) ? (
        <p className="wk-gloss-note">{t('rr-nc-flag-only', { defaultValue: 'OpenAlex marks this paper as retracted. Crossref holds no notice for it.' })}</p>
      ) : null}
      <p className="wk-gloss-note">{t('rr-nc-checked', { defaultValue: 'Checked on {{date}}.', date: day(data.readAt.slice(0, 10)) })}</p>
      <p className="wk-gloss-note">{t('rr-nc-credit', { defaultValue: 'Retraction data from Retraction Watch, through Crossref.' })}</p>
    </>
  );
}

/** The paper page's record panel for notices: every state in words, the source named. */
export function NoticesPanel({ work }: { work: Pick<Work, 'ids' | 'retracted'> }) {
  const { t } = useTranslation(NS);
  const q = useNotices(work);
  return (
    <section className="wk-panel rr-nc-panel" aria-labelledby="wk-notices-h" aria-busy={q.isFetching}>
      <h2 id="wk-notices-h" className="wk-h">
        {t('rr-nc-title', { defaultValue: 'Notices' })}
      </h2>
      {!work.ids.doi ? (
        <p className="wk-gloss-note">{t('rr-nc-no-doi', { defaultValue: 'This paper has no DOI, so Crossref cannot be asked about notices.' })}</p>
      ) : q.isPending ? (
        <p className="wk-gloss-note" role="status">
          {t('rr-nc-asking', { defaultValue: 'Asking Crossref…' })}
        </p>
      ) : q.isError ? (
        <div role="alert" className="rr-nc-down">
          <p className="wk-gloss-note">{t('rr-nc-down', { defaultValue: 'Crossref did not answer, so notices were not checked.' })}</p>
          <button type="button" className="rr-btn rr-btn--sm" onClick={() => void q.refetch()}>
            {t('rr-retry', { defaultValue: 'Try again' })}
          </button>
        </div>
      ) : (
        <Body data={q.data} work={work} />
      )}
    </section>
  );
}

function useLicenceWord() {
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
 * the paper page's own reading that the site's reader can open this paper).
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
    <section className="wk-panel wk-versions rr-copies" aria-labelledby="wk-copies-h">
      <h2 id="wk-copies-h" className="wk-h">
        {t('rr-cpy-title', { defaultValue: 'Copies' })}
      </h2>
      <ul className="wk-version-list">
        {copies.map((c, i) => (
          <li key={`${c.landingUrl ?? c.pdfUrl ?? ''}-${i}`} className="wk-version">
            <span className="wk-pre">{versionWord(c)}</span>
            {c.landingUrl || c.pdfUrl ? (
              <a className="wk-version-link rr-src" href={(c.landingUrl ?? c.pdfUrl)!} target="_blank" rel="noopener">
                {c.host ?? t('rr-cpy-host-unnamed', { defaultValue: 'Host not named' })}
              </a>
            ) : (
              <span className="rr-src">{c.host ?? t('rr-cpy-host-unnamed', { defaultValue: 'Host not named' })}</span>
            )}
            <span className="rr-copy-terms">
              {c.free ? t('rr-cpy-free', { defaultValue: 'Free to read' }) : t('rr-cpy-not-free', { defaultValue: 'Not listed as free to read' })}
              {' · '}
              {licenceWord(c.licence)}
            </span>
            {c.reusable && readable ? (
              <Link to="/rmh-research/read/$paperId" params={{ paperId: workId }} className="rr-link rr-copy-here">
                {t('rr-cpy-opens-here', { defaultValue: "Opens in the site's reader" })}
              </Link>
            ) : null}
          </li>
        ))}
      </ul>
      <p className="wk-gloss-note">{t('rr-cpy-note', { defaultValue: 'Free to read is not the same as free to reuse. The licence says what you may copy.' })}</p>
    </section>
  );
}
