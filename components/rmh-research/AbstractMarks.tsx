/**
 * The abstract, with an option for members to mark the sentences whose words state a finding, a limitation, further
 * work or what is not known (PR3, F1, finding marks). The authors' words stay as they are, in the stated hand; a mark
 * is RMH's, so it is a stroke under the sentence and a cue word after it in the worked-out italic, never a colour
 * alone. The toggle is component state: off on every visit, stored nowhere.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { markAbstract, type Cue } from '@/lib/rmh-research/passages';
import { useSignInHref } from './SaveControl';

function useMarkWord() {
  const { t } = useTranslation('c-rmh-research');
  return (cue: Cue): string => {
    switch (cue) {
      case 'finding':
        return t('rr-am-finding', { defaultValue: 'finding phrase' });
      case 'limitation':
        return t('rr-am-limitation', { defaultValue: 'limitation phrase' });
      case 'future':
        return t('rr-am-future', { defaultValue: 'further work' });
      case 'uncertain':
        return t('rr-am-uncertain', { defaultValue: 'not known' });
    }
  };
}

function Marked({ paragraph }: { paragraph: string }) {
  const word = useMarkWord();
  return (
    <p>
      {markAbstract(paragraph).map((s, i) =>
        s.cue ? (
          <span key={i} className="wk-mark" data-cue={s.cue}>
            <span className="wk-mark-s">{s.text}</span>
            <span className="wk-mark-word" dir="auto">
              <span aria-hidden="true">∴ </span>
              {word(s.cue)}
            </span>
          </span>
        ) : (
          <span key={i}>{s.text}</span>
        ),
      )}
    </p>
  );
}

export default function AbstractMarks({ abstract }: { abstract: string }) {
  const { t } = useTranslation('c-rmh-research');
  const { data: session } = useSession();
  const member = !!session?.session;
  const signIn = useSignInHref();
  const [on, setOn] = useState(false);
  const paragraphs = abstract.split(/\n+/).filter((p) => p.trim());
  const any = on && paragraphs.some((p) => markAbstract(p).some((s) => s.cue));

  return (
    <>
      <div className="rr-hand-stated wk-abstract rr-src" data-marked={on ? 'true' : undefined}>
        {paragraphs.map((p, i) => (on ? <Marked key={i} paragraph={p} /> : <p key={i}>{p}</p>))}
      </div>
      {member ? (
        <div className="wk-marks">
          <button type="button" className="rr-btn rr-btn--sm" aria-pressed={on} onClick={() => setOn((v) => !v)}>
            {t('rr-am-toggle', { defaultValue: 'Mark finding phrases' })}
          </button>
          {on ? (
            <p className="wk-marks-note rr-hand-worked">
              {any
                ? t('rr-am-method', {
                    defaultValue: 'Marked by English cue phrases such as “we found” and “was associated with”. The sentences are the authors’, unchanged.',
                  })
                : t('rr-am-none', { defaultValue: 'No sentence in the abstract uses a finding phrase.' })}
            </p>
          ) : null}
        </div>
      ) : (
        <p className="wk-marks-note">
          {t('rr-am-signed-out', { defaultValue: 'Members can mark the sentences that state findings.' })}{' '}
          <a className="rr-link" href={signIn}>
            {t('rr-sign-in', { defaultValue: 'Sign in' })}
          </a>
        </p>
      )}
    </>
  );
}
