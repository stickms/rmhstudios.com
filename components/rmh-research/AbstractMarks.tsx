/**
 * The abstract, with an option for members to mark the sentences whose words state a finding, a limitation, further
 * work or what is not known (PR3, F1, finding marks). The authors' words stay as they are; a mark is RMH's, so it is a
 * line under the sentence and a cue word after it in the typed hand, never a colour alone. The toggle is component
 * state: off on every visit, stored nowhere.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { markAbstract, type Cue } from '@/lib/rmh-research/passages';
import { Check } from './paper/controls';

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
    <p dir="auto">
      {markAbstract(paragraph).map((s, i) =>
        s.cue ? (
          <span key={i} className="pp-wk-mark" data-cue={s.cue}>
            <span className="pp-wk-mark-s">{s.text}</span>{' '}
            <span className="pp-wk-mark-cue" dir="auto">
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
  const [on, setOn] = useState(false);
  const paragraphs = abstract.split(/\n+/).filter((p) => p.trim());
  const any = on && paragraphs.some((p) => markAbstract(p).some((s) => s.cue));

  return (
    <>
      <div className="pp-prose">
        {paragraphs.map((p, i) => (on ? <Marked key={i} paragraph={p} /> : <p key={i} dir="auto">{p}</p>))}
      </div>
      {member ? (
        <div className="pp-wk-marks">
          <Check label={t('pp-am-toggle', { defaultValue: 'Mark findings and limits' })} checked={on} onChange={(e) => setOn(e.target.checked)} />
          {on ? (
            <p className="pp-wk-note">
              {any
                ? t('rr-am-method', {
                    defaultValue: 'Marked by English cue phrases such as “we found” and “was associated with”. The sentences are the authors’, unchanged.',
                  })
                : t('rr-am-none', { defaultValue: 'No sentence in the abstract uses a finding phrase.' })}
            </p>
          ) : null}
        </div>
      ) : null}
    </>
  );
}
