/**
 * Ethics: claims discipline and the moral status of simulated minds, presented
 * as open questions. The site makes no claim that any simulation is conscious.
 */
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { RefList } from '../Refs';

export default function EthicsPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const rules = [
    t('ethics.rule.1', {
      defaultValue: 'We say “a model of” and “a simulation of”, never “a copy of”, for anything we run.',
    }),
    t('ethics.rule.2', {
      defaultValue:
        'Every result states the model level, the scale, the parameters that were assumed and the statistics that were checked.',
    }),
    t('ethics.rule.3', {
      defaultValue:
        'A miniature is labelled as a miniature, and a point-neuron cost is labelled as a point-neuron cost.',
    }),
    t('ethics.rule.4', {
      defaultValue: 'We do not use a result about a worm or a fly to suggest something about a person.',
    }),
    t('ethics.rule.5', {
      defaultValue:
        'We make no medical claims. This is software for studying models of nervous systems as mathematics and code, and it has no medical use.',
    }),
  ];
  const questions = [
    {
      id: 'status',
      title: t('ethics.q.status.title', {
        defaultValue: 'If a simulation could have experience, what would we owe it?',
      }),
      body: t('ethics.q.status.body', {
        defaultValue:
          'No one knows whether any computation of this kind could have experiences, and the theories that bear on the question disagree. Nothing we simulate is a candidate, and we do not claim it is. The question matters because the answer could change how larger simulations should be treated, and it is cheaper to ask before the capability than after.',
      }),
    },
    {
      id: 'evidence',
      title: t('ethics.q.evidence.title', { defaultValue: 'What would count as evidence either way?' }),
      body: t('ethics.q.evidence.body', {
        defaultValue:
          'A behavioural match is not obviously enough, and a mismatch is not obviously a proof of absence. Until there is an accepted test, the honest position is that we cannot tell, and that claims in either direction go beyond the evidence.',
      }),
    },
    {
      id: 'copies',
      title: t('ethics.q.copies.title', {
        defaultValue: 'Is running many copies, or pausing and resetting one, a moral act?',
      }),
      body: t('ethics.q.copies.body', {
        defaultValue:
          'Simulations are routinely copied, paused, rewound and deleted. If experience were ever in question, each of those would need an answer. For the models on this site they are routine software operations.',
      }),
    },
    {
      id: 'data',
      title: t('ethics.q.data.title', { defaultValue: 'Whose data would a detailed emulation be built from?' }),
      body: t('ethics.q.data.body', {
        defaultValue:
          'Detailed models are built from measurements of a particular organism. Consent, ownership and the right to be left out would have to be settled for any individual’s data, long before such a model is run.',
      }),
    },
  ];
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="IX"
        family="Ethica"
        title={t('ethics.hero.title', { defaultValue: 'Ethics' })}
        line={t('ethics.hero.line', {
          defaultValue:
            'How we keep our claims honest, and the questions about simulated minds that are open and that we do not pretend to have answered.',
        })}
        specimen={<Gear teeth={18} spokes={3} className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="claims-h">
        <div className="k-wrap k-split">
          <div className="k-split-specimen" aria-hidden="true">
            <Gear teeth={24} spokes={6} className="k-big-specimen" draw />
          </div>
          <div>
            <PlateHead
              id="claims-h"
              plate="I"
              family="Disciplina"
              title={t('ethics.rules.title', { defaultValue: 'Claims discipline' })}
            />
            <ul className="k-limits" data-stagger="">
              {rules.map((r) => (
                <li key={r}>{r}</li>
              ))}
            </ul>
          </div>
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="q-h">
        <div className="k-wrap">
          <PlateHead
            id="q-h"
            plate="II"
            family="Quaestiones"
            title={t('ethics.q.title', { defaultValue: 'Open questions about simulated minds' })}
            lede={t('ethics.q.lede', {
              defaultValue:
                'We list these as questions because they are. The roadmap literature raises them for whole brain emulation, which has not been achieved.',
            })}
          />
          <div className="k-organ-grid k-organ-grid--two" data-stagger="">
            {questions.map((q) => (
              <Frame as="article" key={q.id} className="k-organ">
                <h3 className="k-heading">{q.title}</h3>
                <p className="k-body">{q.body}</p>
              </Frame>
            ))}
          </div>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="eth-refs-h">
        <div className="k-wrap">
          <PlateHead
            id="eth-refs-h"
            plate="III"
            family="Fontes"
            title={t('ethics.refs.title', { defaultValue: 'Further reading' })}
          />
          <RefList ids={['sandberg-bostrom-2008']} />
        </div>
      </section>
      <ClosingBand line={t('ethics.close.line', { defaultValue: 'The responsible claim is usually the smaller one.' })}>
        <Cta to="/adaptive-intelligence/open-problems">{t('ethics.close.open', { defaultValue: 'Open problems' })}</Cta>
        <Cta to="/adaptive-intelligence/contact" variant="line">
          {t('ethics.close.contact', { defaultValue: 'Write to us' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
