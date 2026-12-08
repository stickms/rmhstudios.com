/**
 * Ethics, neuro-rights and data governance, set as a deed of data use. At the start, under the title, is the deed itself:
 * the lab's request (four things it might offer to release, each answered at once by the rules) and a wax seal that is
 * whole when nothing refused was offered and broken, with the word "Withheld", when something was. Nothing is sent or
 * stored. Below the deed are the sources (four proposed rights, four priorities, an intergovernmental standard); the
 * co-scientist's six data rules sit in the end column, sticky from 1000px wide, and under the deed on a phone.
 */
import type { ReactNode } from 'react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Check, X } from 'lucide-react';
import { Cite, DlLink } from '../shared';
import { RefList } from '../RefList';
import { TitleBand } from '../pieces';

type ReleaseId = 'raw' | 'derived' | 'ids' | 'times';
type Verdict = 'accepted' | 'refused' | 'aggregate';

const VERDICT: Record<ReleaseId, { v: Verdict; rules: number[] }> = {
  raw: { v: 'refused', rules: [1] },
  derived: { v: 'accepted', rules: [1, 2] },
  ids: { v: 'refused', rules: [2] },
  times: { v: 'aggregate', rules: [3] },
};

function Field({ no, label, children }: { no: string; label: string; children: ReactNode }) {
  return (
    <div className="et-field">
      <p className="et-field-label">
        <span className="et-field-no">{no}</span> {label}
      </p>
      <div className="et-field-value">{children}</div>
    </div>
  );
}

function Release({ id, label, on, onChange, reason }: { id: ReleaseId; label: string; on: boolean; onChange: (v: boolean) => void; reason: string }) {
  const { t } = useTranslation('c-deeplink');
  const lid = useId();
  const v = VERDICT[id];
  const word =
    v.v === 'refused'
      ? t('eth.verdict.refused', { defaultValue: 'Refused' })
      : v.v === 'accepted'
        ? t('eth.verdict.accepted', { defaultValue: 'Accepted' })
        : t('eth.verdict.aggregate', { defaultValue: 'Accepted as aggregates only' });
  return (
    <li className="et-release" data-on={on || undefined}>
      <div className="et-release-row">
        <span id={lid} className="et-release-label">
          {label}
        </span>
        <button type="button" role="switch" aria-checked={on} aria-labelledby={lid} className="et-switch" onClick={() => onChange(!on)}>
          <span className="et-switch-word">{on ? t('eth.offer', { defaultValue: 'Offered' }) : t('eth.withhold', { defaultValue: 'Not offered' })}</span>
          <span className="et-switch-box" aria-hidden="true">
            {on ? <Check size={16} strokeWidth={3} /> : null}
          </span>
        </button>
      </div>
      <div className="et-verdict" data-v={on ? v.v : 'none'}>
        {on ? (
          <>
            {v.v === 'refused' ? <X size={18} strokeWidth={3} aria-hidden="true" /> : <Check size={18} strokeWidth={3} aria-hidden="true" />}
            <p>
              <strong>{word}.</strong> {reason}{' '}
              <span className="et-rules">
                (
                {v.rules.map((r, i) => (
                  <span key={r}>
                    {i ? ', ' : ''}
                    <a href={`#et-rule-${r}`}>{t('eth.rule-n', { defaultValue: 'rule {{n}}', n: r })}</a>
                  </span>
                ))}
                )
              </span>
            </p>
          </>
        ) : (
          <p className="et-none">{t('eth.not-asked', { defaultValue: 'Not requested. Nothing to rule on.' })}</p>
        )}
      </div>
    </li>
  );
}

/** The wax seal: whole and "Sealed" when nothing refused was offered; broken in two and "Withheld" otherwise. The word and the shape both say it. */
function Seal({ sealed }: { sealed: boolean }) {
  const { t } = useTranslation('c-deeplink');
  const word = sealed ? t('eth.seal-sealed', { defaultValue: 'Sealed' }) : t('eth.seal-withheld', { defaultValue: 'Withheld' });
  return (
    <div className="et-seal" data-sealed={sealed}>
      <span className="et-seal-ribbon" aria-hidden="true" />
      <span className="et-seal-wax" aria-hidden="true">
        <span className="et-seal-half et-seal-a" />
        <span className="et-seal-half et-seal-b" />
      </span>
      <span className="et-seal-word dl-sc">{word}</span>
      <p className="dl-sr" role="status" aria-live="polite">
        {t('eth.seal-live', { defaultValue: 'Seal: {{state}}', state: word })}
      </p>
    </div>
  );
}

export function EthicsPage() {
  const { t } = useTranslation('c-deeplink');
  const [offer, setOffer] = useState<Record<ReleaseId, boolean>>({ raw: true, derived: true, ids: true, times: true });
  const set = (id: ReleaseId) => (v: boolean) => setOffer((o) => ({ ...o, [id]: v }));
  const rights = [
    { name: t('eth.right.liberty', { defaultValue: 'Cognitive liberty' }), def: t('eth.right.liberty-def', { defaultValue: 'The freedom to decide whether and how to use neurotechnology on one’s own mind, and to refuse it.' }) },
    { name: t('eth.right.privacy', { defaultValue: 'Mental privacy' }), def: t('eth.right.privacy-def', { defaultValue: 'Protection of information recorded from the brain against collection and use without consent.' }) },
    { name: t('eth.right.integrity', { defaultValue: 'Mental integrity' }), def: t('eth.right.integrity-def', { defaultValue: 'Protection against unauthorised intrusion into, or harmful alteration of, neural processes.' }) },
    { name: t('eth.right.continuity', { defaultValue: 'Psychological continuity' }), def: t('eth.right.continuity-def', { defaultValue: 'Protection of a person’s sense of identity against changes they did not choose.' }) },
  ];
  const priorities = [
    { name: t('eth.prio2.privacy', { defaultValue: 'Privacy and consent' }), def: t('eth.prio2.privacy-def', { defaultValue: 'Neural data should be opt-in by default, with limits on its sale and transfer.' }) },
    { name: t('eth.prio2.agency', { defaultValue: 'Agency and identity' }), def: t('eth.prio2.agency-def', { defaultValue: 'People should keep the sense that their actions are their own.' }) },
    { name: t('eth.prio2.augmentation', { defaultValue: 'Augmentation' }), def: t('eth.prio2.augmentation-def', { defaultValue: 'Limits and fair access should be set before enhancement uses arrive.' }) },
    { name: t('eth.prio2.bias', { defaultValue: 'Bias' }), def: t('eth.prio2.bias-def', { defaultValue: 'The people and data that shape these systems should be broad enough not to encode one group’s norms.' }) },
  ];
  const rules = [
    t('eth.rule.1', { defaultValue: 'The co-scientist never holds raw neural recordings. It works on derived data a lab chooses to release, for a stated question.' }),
    t('eth.rule.2', { defaultValue: 'It asks for the minimum: the features and labels an analysis needs, not the recording they came from.' }),
    t('eth.rule.3', { defaultValue: 'It proposes privacy-preserving aggregates, such as differentially private statistics, where they answer the question.' }),
    t('eth.rule.4', { defaultValue: 'Every dataset it touches has a datasheet, and every analysis a log a human can audit and delete.' }),
    t('eth.rule.5', { defaultValue: 'It does not design procedures on people. Any protocol involving participants is written, reviewed and approved by humans and the bodies they answer to.' }),
    t('eth.rule.6', { defaultValue: 'It makes no medical claims and gives no medical advice. Nothing on this site is either.' }),
  ];
  const reasons: Record<ReleaseId, string> = {
    raw: t('eth.why.raw', { defaultValue: 'It never holds raw recordings.' }),
    derived: t('eth.why.derived', { defaultValue: 'Accepted for a stated question, as features and labels.' }),
    ids: t('eth.why.ids', { defaultValue: 'It asks for the minimum, and identifiers are not needed.' }),
    times: t('eth.why.times', { defaultValue: 'Per-trial timestamps come only as aggregates.' }),
  };
  const accepted = (Object.keys(offer) as ReleaseId[]).filter((k) => offer[k] && VERDICT[k].v !== 'refused').length;
  const refused = (Object.keys(offer) as ReleaseId[]).filter((k) => offer[k] && VERDICT[k].v === 'refused').length;
  return (
    <div className="et">
      <div className="et-grid">
        <div className="et-main">
          <TitleBand
            className="et-head"
            size="lg"
            title={t('eth.title', { defaultValue: 'Ethics, neuro-rights and data governance' })}
            eyebrow={t('eth.form-no', { defaultValue: 'Form DL-7 · Neural data and conduct' })}
            lede={t('eth.lede', {
              defaultValue:
                'Neural data are unlike other data: they are recorded from the organ that makes the person. The literature proposes new rights and priorities; the co-scientist adds rules for its own conduct.',
            })}
          />

          <div className="et-deed-wrap">
            <form className="et-form dl-plate" data-dl-leaf="vellum" aria-labelledby="et-req" onSubmit={(e) => e.preventDefault()}>
              <p className="et-form-no">{t('eth.req-no', { defaultValue: 'Form DL-7A' })}</p>
              <h2 id="et-req" className="et-req-title">
                {t('eth.req-title', { defaultValue: 'Data use request' })}
              </h2>
              <p className="et-deed-open">{t('eth.deed-open', { defaultValue: 'This deed records what the lab would release and what the co-scientist would do with it.' })}</p>
              <p className="et-req-lede">{t('eth.req-lede', { defaultValue: 'A lab asks the co-scientist to work on its data. Tick what the lab would release. The rules answer at once. Nothing is sent or stored.' })}</p>
              <p className="et-req-q">{t('eth.req-q', { defaultValue: 'What the lab would release' })}</p>
              <ul className="et-releases" aria-live="polite">
                <Release id="raw" label={t('eth.rel.raw', { defaultValue: 'Raw recording' })} on={offer.raw} onChange={set('raw')} reason={reasons.raw} />
                <Release id="derived" label={t('eth.rel.derived', { defaultValue: 'Derived features and labels' })} on={offer.derived} onChange={set('derived')} reason={reasons.derived} />
                <Release id="ids" label={t('eth.rel.ids', { defaultValue: 'Participant identifiers' })} on={offer.ids} onChange={set('ids')} reason={reasons.ids} />
                <Release id="times" label={t('eth.rel.times', { defaultValue: 'Per-trial timestamps' })} on={offer.times} onChange={set('times')} reason={reasons.times} />
              </ul>
              <p className="et-tally">{t('eth.tally', { defaultValue: 'Ruling: {{a}} accepted, {{r}} refused.', a: accepted, r: refused })}</p>
            </form>
            <Seal sealed={refused === 0} />
          </div>

          <div className="et-doc">
          <section className="et-sec" aria-labelledby="dl-eth-rights">
            <h2 id="dl-eth-rights" className="et-h2">
              <span className="et-sec-no">A</span> {t('eth.rights-title', { defaultValue: 'Four proposed rights' })}
            </h2>
            <p className="et-source">{t('eth.rights-label', { defaultValue: 'Ienca and Andorno, 2017' })}</p>
            <p>
              {t('eth.rights-intro', {
                defaultValue:
                  'Ienca and Andorno argued that existing human rights do not fully cover what neurotechnology makes possible, and proposed four that would. They are proposals in the scholarly literature, not settled law everywhere.',
              })}
            </p>
            <div className="et-fields">
              {rights.map((r, i) => (
                <Field key={r.name} no={`A${i + 1}`} label={r.name}>
                  {r.def}
                </Field>
              ))}
            </div>
            <p className="et-cite">
              <Cite id="ienca2017" />
            </p>
          </section>

          <section className="et-sec" aria-labelledby="dl-eth-prio">
            <h2 id="dl-eth-prio" className="et-h2">
              <span className="et-sec-no">B</span> {t('eth.prio-title', { defaultValue: 'Four priorities' })}
            </h2>
            <p className="et-source">{t('eth.prio-label', { defaultValue: 'Yuste et al., 2017' })}</p>
            <div className="et-fields">
              {priorities.map((p, i) => (
                <Field key={p.name} no={`B${i + 1}`} label={p.name}>
                  {p.def}
                </Field>
              ))}
            </div>
            <p className="et-cite">
              <Cite id="yuste2017" />
            </p>
          </section>

          <section className="et-sec" aria-labelledby="dl-eth-oecd">
            <h2 id="dl-eth-oecd" className="et-h2">
              <span className="et-sec-no">C</span> {t('eth.oecd-title', { defaultValue: 'An intergovernmental standard' })}
            </h2>
            <p className="et-source">{t('eth.oecd-label', { defaultValue: 'OECD, 2019' })}</p>
            <p>
              {t('eth.oecd', {
                defaultValue:
                  'The OECD Council’s Recommendation on Responsible Innovation in Neurotechnology sets out principles for governments and innovators, among them safeguarding personal brain data and promoting trust, inclusivity and oversight.',
              })}{' '}
              <Cite id="oecd2019" />
            </p>
          </section>

          <RefList className="et-refs" title={t('eth.refs', { defaultValue: 'References' })} ids={['ienca2017', 'yuste2017', 'oecd2019', 'dwork2014', 'gebru2021']} />
          <p className="et-next">
            <DlLink to="/deeplink/charter">{t('eth.next-charter', { defaultValue: 'Charter' })}</DlLink>
            {' · '}
            <DlLink to="/deeplink/open-problems">{t('eth.next-open', { defaultValue: 'Open problems' })}</DlLink>
          </p>
          </div>
        </div>

        <aside className="et-side" aria-label={t('eth.rules-title', { defaultValue: 'The co-scientist’s data rules' })}>
          <section className="et-sec et-rules-sec" aria-labelledby="dl-eth-rules">
            <h2 id="dl-eth-rules" className="et-h2">
              <span className="et-sec-no">D</span> {t('eth.rules-title', { defaultValue: 'The co-scientist’s data rules' })}
            </h2>
            <ol className="et-rules-list">
              {rules.map((r, i) => (
                <li key={r} id={`et-rule-${i + 1}`}>
                  <span className="et-rule-no">{i + 1}</span>
                  <span>{r}</span>
                </li>
              ))}
            </ol>
          </section>

        </aside>
      </div>
    </div>
  );
}
