/**
 * Key passages and the limitations the authors state (PR3, F1), beside the PDF. Each passage is the authors' own
 * sentence, set as a quotation with where it sits ("Discussion, p. 6"); how they were chosen is one sentence of
 * method. The engine runs in a worker on this device (`usePassages`); signed out, the panel offers sign-in and
 * computes nothing.
 */
import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import type { Cue, Passage, PassageReport } from '@/lib/rmh-research/passages';
import { Act, ActLine } from '../paper/controls';
import { formatFigure } from '../paper/figures';
import { useSignInHref } from '../SaveControl';
import { useFollowups } from './Followups';
import { usePassages, type ReaderApi } from './usePassages';

type Shown = Pick<Passage, 'text' | 'section' | 'page'> & { cue?: Cue | null };

function useCueWord() {
  const { t } = useTranslation('c-rmh-research');
  return (cue: Cue | null | undefined): string | null => {
    switch (cue) {
      case 'limitation':
        return t('rr-ps-cue-limitation', { defaultValue: 'Limitation' });
      case 'future':
        return t('rr-ps-cue-future', { defaultValue: 'Further work' });
      case 'uncertain':
        return t('rr-ps-cue-uncertain', { defaultValue: 'Not known' });
      default:
        return null;
    }
  };
}

function Where({ p }: { p: Shown }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const page = formatFigure(p.page, i18n.language);
  return (
    <p className="rd-ps-at">
      {p.section ? (
        <>
          <bdi dir="auto">{p.section}</bdi>
          {t('rr-ps-at-sep', { defaultValue: ', ' })}
        </>
      ) : null}
      {t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: page })}
    </p>
  );
}

function Item({
  p,
  onGo,
  onCopy,
  onKeep,
  kept = false,
  after,
}: {
  p: Shown;
  onGo?: (() => void) | undefined;
  onCopy?: (() => void) | undefined;
  onKeep?: (() => void) | undefined;
  kept?: boolean;
  /** What is drawn under the passage, such as later papers that use a limitation's words. */
  after?: ReactNode;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const cueWord = useCueWord()(p.cue);
  return (
    <li className="rd-ps-item">
      {cueWord ? <p className="rd-ps-cue">{cueWord}</p> : null}
      <blockquote className="rd-ps-q">
        <p dir="auto">{p.text}</p>
      </blockquote>
      <Where p={p} />
      {onGo || onCopy || onKeep ? (
        <ActLine className="rd-ps-acts">
          {onGo ? <Act onClick={onGo}>{t('rr-ps-go', { defaultValue: 'Go to page {{n}}', n: formatFigure(p.page, i18n.language) })}</Act> : null}
          {onCopy ? <Act onClick={onCopy}>{t('rr-rd-quote', { defaultValue: 'Copy as a quote' })}</Act> : null}
          {onKeep ? (
            <Act onClick={onKeep} disabled={kept}>
              {kept ? t('rr-ps-kept', { defaultValue: 'Kept in your highlights' }) : t('rr-ps-keep', { defaultValue: 'Keep' })}
            </Act>
          ) : null}
        </ActLine>
      ) : null}
      {after}
    </li>
  );
}

function Method() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <p className="rd-ps-method">
      {t('rr-ps-method', {
        defaultValue:
          'Worked out on this device from the paper’s own sentences. Each is weighed by how much of it the rest of the paper shares, close repeats are left out, and they are listed in the order they appear. No language model is used.',
      })}
    </p>
  );
}

/** Keeping a key passage as a highlight, for a member reading a paper (a local file has no highlights). */
export interface PassageKeeping {
  keep: (p: Passage) => void;
  kept: (p: Passage) => boolean;
}

function Lists({
  report,
  api,
  quote,
  local,
  keeping,
  followupsFor,
}: {
  report: PassageReport;
  api: ReaderApi;
  quote: (p: Shown) => void;
  local: boolean;
  keeping?: PassageKeeping | undefined;
  followupsFor?: string | undefined;
}) {
  const { t } = useTranslation('c-rmh-research');
  const followups = useFollowups(followupsFor ?? '', followupsFor ? report.limitations : []);
  return (
    <>
      <ol className="rd-ps-list">
        {report.key.map((p) => (
          <Item
            key={`${p.page}:${p.start}`}
            p={p}
            onGo={() => api.show(p)}
            onCopy={() => quote(p)}
            onKeep={keeping ? () => keeping.keep(p) : undefined}
            kept={keeping?.kept(p) ?? false}
          />
        ))}
      </ol>
      <h4 className="rd-ps-h">{t('rr-ps-limits-h', { defaultValue: 'Limitations the authors state' })}</h4>
      {report.stats.cuesApply ? (
        report.limitations.length ? (
          <ol className="rd-ps-list">
            {report.limitations.map((p, i) => (
              <Item
                key={`${p.page}:${p.start}`}
                p={p}
                onGo={() => api.show(p)}
                onCopy={() => quote(p)}
                onKeep={keeping ? () => keeping.keep(p) : undefined}
                kept={keeping?.kept(p) ?? false}
                after={followups.under(i)}
              />
            ))}
          </ol>
        ) : (
          <p className="rd-ps-note">{t('rr-ps-limits-none', { defaultValue: 'No sentence here states a limitation in words the cues recognise.' })}</p>
        )
      ) : (
        <p className="rd-ps-note">
          {t('rr-ps-english-only', { defaultValue: 'Cue phrases are matched in English only, so no limitations are listed for this text.' })}
        </p>
      )}
      {report.stats.cuesApply ? followups.control : null}
      <Method />
      {report.stats.capped ? (
        <p className="rd-ps-note">{t('rr-ps-capped', { defaultValue: 'The paper is long, so passages were chosen within each section first.' })}</p>
      ) : null}
      {report.stats.pagesCapped ? (
        <p className="rd-ps-note">{t('rr-ps-pages-capped', { defaultValue: 'Only the first 400 pages were read.' })}</p>
      ) : null}
      {local ? <p className="rd-ps-note">{t('rr-ps-local', { defaultValue: 'Read on this device. Nothing is uploaded.' })}</p> : null}
    </>
  );
}

/**
 * @param paperKey what the result is held under: the paper id, or `file:name:size:lastModified` for a local PDF
 * @param quoteSource how a copied quote names its source, given its page
 */
export default function PassagesPanel({
  api,
  paperKey,
  quoteSource,
  local = false,
  keeping,
  followupsFor,
}: {
  api: ReaderApi;
  paperKey: string;
  quoteSource: (page: number) => string;
  local?: boolean;
  keeping?: PassageKeeping;
  /** The paper's OpenAlex W id, for "Find later papers"; absent for a local file or a paper OpenAlex does not hold. */
  followupsFor?: string | undefined;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { data: session } = useSession();
  const member = !!session?.session;
  const signIn = useSignInHref();
  const { state, start, stop } = usePassages(member ? api : null, paperKey, 'passages');
  const [said, setSaid] = useState('');

  const quote = (p: Shown) => {
    const text = `“${p.text}” (${quoteSource(p.page)})`;
    void navigator.clipboard?.writeText(text).then(
      () => setSaid(t('rr-rd-quote-copied', { defaultValue: 'Quote copied with its source.' })),
      () => setSaid(t('rr-rd-quote-failed', { defaultValue: 'The browser would not let the quote be copied.' })),
    );
  };

  let body;
  if (!member) {
    body = (
      <p className="rd-ps-lede">
        {t('rr-ps-signed-out', { defaultValue: 'Members can find the key passages and stated limitations of any PDF they read here.' })}{' '}
        <a className="pp-act" href={signIn}>
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </a>
      </p>
    );
  } else if (state.kind === 'idle') {
    body = (
      <>
        <ActLine>
          <Act primary onClick={() => void start()}>
            {t('rr-ps-find', { defaultValue: 'Find key passages' })}
          </Act>
        </ActLine>
        <Method />
      </>
    );
  } else if (state.kind === 'reading' || state.kind === 'ranking') {
    const reading = state.kind === 'reading';
    body = (
      <div className="rd-ps-busy" role="status">
        <p>
          {reading
            ? t('rr-ps-reading', {
                defaultValue: 'Reading page {{n}} of {{total}}',
                n: formatFigure(state.done, i18n.language),
                total: formatFigure(state.total, i18n.language),
              })
            : t('rr-ps-ranking', { defaultValue: 'Comparing the sentences' })}
        </p>
        {reading ? <progress className="rd-ps-progress" max={state.total} value={state.done} /> : null}
        <Act onClick={stop}>{t('rr-ps-stop', { defaultValue: 'Stop' })}</Act>
      </div>
    );
  } else if (state.kind === 'failed') {
    body = (
      <div role="alert">
        <p className="rd-ps-note">{t('rr-ps-failed', { defaultValue: 'The passages could not be found.' })}</p>
        <Act onClick={() => void start()}>{t('rr-retry', { defaultValue: 'Try again' })}</Act>
      </div>
    );
  } else if (state.report.status === 'no-text') {
    body = <p className="rd-ps-note">{t('rr-ps-no-text', { defaultValue: 'This PDF has no text layer. It may be a scanned image.' })}</p>;
  } else if (state.report.status === 'too-little-text') {
    body = <p className="rd-ps-note">{t('rr-ps-too-little', { defaultValue: 'Too little running text to choose from.' })}</p>;
  } else {
    body = <Lists report={state.report} api={api} quote={quote} local={local} keeping={keeping} followupsFor={local ? undefined : followupsFor} />;
  }

  return (
    <div className="rd-ps">
      {body}
      <p className="pp-vh" aria-live="polite">
        {said}
      </p>
    </div>
  );
}
