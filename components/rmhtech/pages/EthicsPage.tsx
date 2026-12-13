/**
 * Ethics, as a product page on the kit (kit.tsx): sentences the site may and may not say about minds. A launch line, then
 * the claims discipline on the stage, one pair to a screen: the claim we do not make, set large, and the sentence we do
 * make. As the claim passes through the middle of the screen an orange line strikes it out and the second sentence
 * arrives beneath it (CSS scroll-driven animation, no script). Where that is unsupported, or under Still, the page shows
 * the final state: struck, and replaced. The open questions about simulated minds follow as four tiles, then further
 * reading and the close. The site makes no claim that any simulation is conscious.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Cta, Hero, SectionHead, Tile } from '../kit';
import { RefList } from '../Refs';
import './ethics.css';


export default function EthicsPage() {
  const { t } = useTranslation('c-rmhtech');
  const notClaimed = t('ethics.not', { defaultValue: 'Not claimed:' });
  const weSay = t('ethics.say', { defaultValue: 'We say:' });
  const pairs = [
    {
      id: 'model',
      claim: t('ethics.claim.1', { defaultValue: 'This is a copy of a worm.' }),
      rule: t('ethics.rule.1', {
        defaultValue: 'We say “a model of” and “a simulation of”, never “a copy of”, for anything we run.',
      }),
    },
    {
      id: 'stated',
      claim: t('ethics.claim.2', { defaultValue: 'It matches.' }),
      rule: t('ethics.rule.2', {
        defaultValue:
          'Every result states the model level, the scale, the parameters that were assumed and the statistics that were checked.',
      }),
    },
    {
      id: 'mini',
      claim: t('ethics.claim.3', { defaultValue: 'We simulated a cortex.' }),
      rule: t('ethics.rule.3', {
        defaultValue:
          'A miniature is labelled as a miniature, and a point-neuron cost is labelled as a point-neuron cost.',
      }),
    },
    {
      id: 'species',
      claim: t('ethics.claim.4', { defaultValue: 'What a fly does, a person does.' }),
      rule: t('ethics.rule.4', {
        defaultValue: 'We do not use a result about a worm or a fly to suggest something about a person.',
      }),
    },
    {
      id: 'medical',
      claim: t('ethics.claim.5', { defaultValue: 'It is a tool for repairing brains.' }),
      rule: t('ethics.rule.5', {
        defaultValue:
          'We make no medical claims. This is software for studying models of nervous systems as mathematics and code, and it has no medical use.',
      }),
    },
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
    <AiPage id="ethics" ground="paper" className="et">
      {/* ── the launch line ── */}
      <Band ground="paper" width="wide" className="et-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('ethics.hero.title', { defaultValue: 'Ethics' })}
          title={t('ethics.hero.title-2', { defaultValue: 'Five claims we do not make.' })}
          turn={t('ethics.hero.turn', { defaultValue: 'And what we say instead.' })}
          lede={t('ethics.hero.line', {
            defaultValue:
              'How we keep our claims honest, and the questions about simulated minds that are open and that we do not pretend to have answered.',
          })}
        />
      </Band>

      {/* ── the claims discipline, one pair to a screen ── */}
      <Band ground="screen" width="wide" className="et-rules" labelledBy="et-rules-h">
        <SectionHead
          id="et-rules-h"
          align="center"
          eyebrow={t('ethics.kicker', { defaultValue: 'Five sentences, one at a time' })}
          title={t('ethics.rules.title', { defaultValue: 'Claims discipline' })}
        />
        <ol className="et-stack">
          {pairs.map((p, i) => (
            <li key={p.id} className="et-line">
              <p className="et-count" aria-hidden="true">
                <span>{String(i + 1).padStart(2, '0')}</span>
                <span className="et-count-of">
                  {t('ethics.of', { defaultValue: 'of {{n}}', n: String(pairs.length).padStart(2, '0') })}
                </span>
              </p>
              <div className="et-pair">
                <p className="et-claim">
                  <span className="et-tag">{notClaimed}</span>
                  <s>
                    <span className="et-struck">{p.claim}</span>
                  </s>
                </p>
                <p className="et-rule">
                  <span className="et-tag">{weSay}</span>
                  {p.rule}
                </p>
              </div>
            </li>
          ))}
        </ol>
      </Band>

      {/* ── the open questions, as four tiles, and further reading ── */}
      <Band ground="sheet" width="wide" className="et-q" labelledBy="q-h">
        <SectionHead
          id="q-h"
          eyebrow={t('ethics.q.eyebrow', { defaultValue: 'Open questions' })}
          title={t('ethics.q.title', { defaultValue: 'Open questions about simulated minds' })}
          lede={t('ethics.q.lede', {
            defaultValue:
              'We list these as questions because they are. The roadmap literature raises them for whole brain emulation, which has not been achieved.',
          })}
        />
        <ol className="ai-tiles et-qlist">
          {questions.map((q, i) => (
            <Tile
              key={q.id}
              as="li"
              span={6}
              className="et-qitem"
              eyebrow={<span className="et-q-n">{String(i + 1).padStart(2, '0')}</span>}
              title={q.title}
              body={<p>{q.body}</p>}
            />
          ))}
        </ol>
        <div className="et-read">
          <SectionHead
            id="eth-refs-h"
            level={3}
            title={t('ethics.refs.title', { defaultValue: 'Further reading' })}
          />
          <div data-rise="">
            <RefList ids={['sandberg-bostrom-2008']} className="et-refs" />
          </div>
        </div>
      </Band>

      {/* ── the close ── */}
      <Band ground="screen" width="base" className="et-close" labelledBy="et-close-h">
        <Cta
          id="et-close-h"
          title={t('ethics.close.line', { defaultValue: 'The responsible claim is usually the smaller one.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/open-problems" className="ai-btn">
                {t('ethics.close.open', { defaultValue: 'Open problems' })}
              </Link>
              <Link to="/adaptive-intelligence/contact" className="ai-btn ai-btn--ghost">
                {t('ethics.close.contact', { defaultValue: 'Write to us' })}
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
