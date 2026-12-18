/**
 * "Find later papers" under the limitations the authors state (PR3, F6), for a member reading a paper OpenAlex holds.
 * One press sends the listed limitations (at most six) and lists, under each, the papers among the 100 most cited
 * that cite this one whose title, keywords or abstract use its distinctive words. The words shown are the
 * limitation's own. The rows are records (set as sources); the "uses the words" line is worked out, so it is set in
 * the worked hand. It never claims a paper answers the limitation. Hidden for a local file, which has no W id.
 */
import { useMutation } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Passage } from '@/lib/rmh-research/passages';
import { FOLLOWUP_CITERS, type FollowupsResponse } from '@/lib/rmh-research/cosci.contract';
import { findFollowups } from '@/lib/rmh-research/cosci-actions';
import { Act, ActLine } from '../paper/controls';
import { formatFigure } from '../paper/figures';
import { Failed, Loading } from '../paper/lists';
import { paperLink } from '../paper-link';
import { useSpendReason } from '../NeighboursPanel';

const NS = 'c-rmh-research';
/** What the server takes: at most six sentences of 20 to 600 characters. */
const MAX_SENTENCES = 6;
const fits = (s: string) => s.length >= 20 && s.length <= 600;

export interface Followups {
  /** The matches to draw under the limitation at this index, or nothing before the member asks. */
  under: (index: number) => ReactNode;
  /** The button, its method and any refusal, drawn after the list. */
  control: ReactNode;
}

/** A later paper's title, a link to its sheet (or to its index's page when the site has no address for it). */
function PaperTitle({ id, children }: { id: string; children: ReactNode }) {
  const link = paperLink(id);
  if (!link) return <span className="rd-fu-title">{children}</span>;
  if (link.kind === 'external') {
    return (
      <a className="rd-fu-title" href={link.href} target="_blank" rel="noopener noreferrer">
        {children}
      </a>
    );
  }
  return (
    <Link className="rd-fu-title" to={link.to} params={link.params as never}>
      {children}
    </Link>
  );
}

/** Drawn only after the member pressed and waited, so it always arrives. */
function Matches({ data, at }: { data: FollowupsResponse; at: number }) {
  const { t, i18n } = useTranslation(NS);
  const fig = (n: number) => formatFigure(n, i18n.language);
  const list = new Intl.ListFormat(i18n.language, { type: 'conjunction' });
  const matches = data.matches[at] ?? [];
  if (data.among === null) return null;
  if (matches.length === 0) {
    return (
      <p className="rd-fu-none" dir="auto">
        {t('rr-fu-none', { defaultValue: 'None of the {{among}} most cited papers that cite this one use these words.', among: fig(data.among) })}
      </p>
    );
  }
  return (
    <ol className="rd-fu-list pp-row-in" aria-label={t('rr-fu-list', { defaultValue: 'Later papers that use these words' })}>
      {matches.map((m) => (
        <li key={m.work.id} className="rd-fu-row">
          <PaperTitle id={m.work.id}>
            <bdi dir="auto">{m.work.title}</bdi>
          </PaperTitle>
          {m.work.year ? <span className="rd-fu-year"> {m.work.year}</span> : null}
          <span className="rd-fu-words" dir="auto">
            {t('rr-fu-words', { defaultValue: 'Uses the words {{words}}', words: list.format(m.words) })}
            {m.from === 'title-keywords' ? ` ${t('rr-fu-title-only', { defaultValue: '(title and keywords only)' })}` : null}
          </span>
        </li>
      ))}
    </ol>
  );
}

/** The follow-ups for the limitations of the paper `workId`, which must be an OpenAlex W id. */
export function useFollowups(workId: string, limitations: readonly Pick<Passage, 'text'>[]): Followups {
  const { t, i18n } = useTranslation(NS);
  const fig = (n: number) => formatFigure(n, i18n.language);
  const reasonFor = useSpendReason();
  const asked = limitations
    .map((p, index) => ({ index, text: p.text.trim() }))
    .filter((p) => fits(p.text))
    .slice(0, MAX_SENTENCES);
  const find = useMutation({ mutationFn: () => findFollowups(workId, asked.map((p) => p.text)) });
  const data = find.data;
  const reason = data ? reasonFor(data.status.openalex, data.status.until) : null;

  const under = (index: number): ReactNode => {
    if (!data || reason) return null;
    const at = asked.findIndex((p) => p.index === index);
    return at < 0 ? null : <Matches data={data} at={at} />;
  };

  let control: ReactNode = null;
  if (asked.length > 0) {
    if (find.isPending) {
      control = <Loading lines={3} />;
    } else if (find.isError) {
      control = <Failed onRetry={() => find.mutate()}>{t('pp-fu-failed', { defaultValue: 'The index did not answer.' })}</Failed>;
    } else if (reason) {
      control = (
        <p className="rd-fu-reason" role="status" dir="auto">
          {reason}
        </p>
      );
    } else if (!data) {
      control = (
        <div className="rd-fu">
          <ActLine>
            <Act primary onClick={() => find.mutate()}>
              {t('rr-fu-open', { defaultValue: 'Find later papers' })}
            </Act>
          </ActLine>
          <p className="rd-ps-method" dir="auto">
            {t('rr-fu-method', {
              defaultValue:
                "Among the {{among}} most cited papers that cite this one, those whose title, keywords or abstract use this limitation's words.",
              among: fig(FOLLOWUP_CITERS),
            })}
          </p>
        </div>
      );
    }
  }
  return { under, control };
}
