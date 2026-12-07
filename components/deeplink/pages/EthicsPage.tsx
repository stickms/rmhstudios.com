/**
 * Ethics, neuro-rights and data governance: the rights proposed in the literature, the priorities a group of
 * researchers set out, the OECD recommendation, and the co-scientist's own data rules.
 */
import { useTranslation } from 'react-i18next';
import { usePageMotion } from '../motion/usePageMotion';
import { Illuminated, PlateFrame, roman } from '../ornament';
import { Cite, NextPlates, PageHero, References, SectionHead } from '../shared';

export function EthicsPage() {
  const { t } = useTranslation('c-deeplink');
  const scope = usePageMotion<HTMLDivElement>();
  const rights = [
    { name: t('eth.right.liberty', { defaultValue: 'Cognitive liberty' }), def: t('eth.right.liberty-def', { defaultValue: 'The freedom to decide whether and how to use neurotechnology on one’s own mind, and to refuse it.' }) },
    { name: t('eth.right.privacy', { defaultValue: 'Mental privacy' }), def: t('eth.right.privacy-def', { defaultValue: 'Protection of information recorded from the brain against collection and use without consent.' }) },
    { name: t('eth.right.integrity', { defaultValue: 'Mental integrity' }), def: t('eth.right.integrity-def', { defaultValue: 'Protection against unauthorised intrusion into, or harmful alteration of, neural processes.' }) },
    { name: t('eth.right.continuity', { defaultValue: 'Psychological continuity' }), def: t('eth.right.continuity-def', { defaultValue: 'Protection of a person’s sense of identity against changes they did not choose.' }) },
  ];
  const priorities = [
    t('eth.prio.privacy', { defaultValue: 'Privacy and consent: neural data should be opt-in by default, with limits on its sale and transfer.' }),
    t('eth.prio.agency', { defaultValue: 'Agency and identity: people should keep the sense that their actions are their own.' }),
    t('eth.prio.augmentation', { defaultValue: 'Augmentation: limits and fair access should be set before enhancement uses arrive.' }),
    t('eth.prio.bias', { defaultValue: 'Bias: the people and data that shape these systems should be broad enough not to encode one group’s norms.' }),
  ];
  const rules = [
    t('eth.rule.1', { defaultValue: 'The co-scientist never holds raw neural recordings. It works on derived data a lab chooses to release, for a stated question.' }),
    t('eth.rule.2', { defaultValue: 'It asks for the minimum: the features and labels an analysis needs, not the recording they came from.' }),
    t('eth.rule.3', { defaultValue: 'It proposes privacy-preserving aggregates, such as differentially private statistics, where they answer the question.' }),
    t('eth.rule.4', { defaultValue: 'Every dataset it touches has a datasheet, and every analysis a log a human can audit and delete.' }),
    t('eth.rule.5', { defaultValue: 'It does not design procedures on people. Any protocol involving participants is written, reviewed and approved by humans and the bodies they answer to.' }),
    t('eth.rule.6', { defaultValue: 'It makes no medical claims and gives no medical advice. Nothing on this site is either.' }),
  ];
  return (
    <div ref={scope} className="dl-page dl-ethics">
      <PageHero
        plate={t('eth.plate', { defaultValue: 'Plate X' })}
        label={t('eth.label', { defaultValue: 'The conscience of the cabinet' })}
        title={t('eth.title', { defaultValue: 'Ethics, neuro-rights and data governance' })}
        lede={t('eth.lede', {
          defaultValue:
            'Neural data are unlike other data: they are recorded from the organ that makes the person. The literature proposes new rights and priorities; the co-scientist adds rules for its own conduct.',
        })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-eth-rights">
        <SectionHead
          id="dl-eth-rights"
          label={t('eth.rights-label', { defaultValue: 'Ienca and Andorno, 2017' })}
          title={t('eth.rights-title', { defaultValue: 'Four proposed rights' })}
        />
        <Illuminated
          text={t('eth.rights-intro', {
            defaultValue:
              'Ienca and Andorno argued that existing human rights do not fully cover what neurotechnology makes possible, and proposed four that would. They are proposals in the scholarly literature, not settled law everywhere.',
          })}
        />
        <dl className="dl-rights">
          {rights.map((r, i) => (
            <PlateFrame key={r.name} className="dl-right dl-rise">
              <dt>
                <span className="dl-sc">{roman(i + 1)}</span> {r.name}
              </dt>
              <dd>{r.def}</dd>
            </PlateFrame>
          ))}
        </dl>
        <p>
          <Cite id="ienca2017" />
        </p>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-eth-prio">
        <SectionHead
          id="dl-eth-prio"
          label={t('eth.prio-label', { defaultValue: 'Yuste et al., 2017' })}
          title={t('eth.prio-title', { defaultValue: 'Four priorities' })}
        />
        <ol className="dl-limits">
          {priorities.map((p) => (
            <li key={p} className="dl-rise">
              {p}
            </li>
          ))}
        </ol>
        <p>
          <Cite id="yuste2017" />
        </p>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-eth-oecd">
        <SectionHead
          id="dl-eth-oecd"
          label={t('eth.oecd-label', { defaultValue: 'OECD, 2019' })}
          title={t('eth.oecd-title', { defaultValue: 'An intergovernmental standard' })}
        />
        <p className="dl-rise">
          {t('eth.oecd', {
            defaultValue:
              'The OECD Council’s Recommendation on Responsible Innovation in Neurotechnology sets out principles for governments and innovators, among them safeguarding personal brain data and promoting trust, inclusivity and oversight.',
          })}{' '}
          <Cite id="oecd2019" />
        </p>
      </section>
      <PlateFrame as="section" tone="lapis" className="dl-wrap dl-willnot" labelledBy="dl-eth-rules">
        <h2 id="dl-eth-rules" className="dl-cap-section-title">
          {t('eth.rules-title', { defaultValue: 'The co-scientist’s data rules' })}
        </h2>
        <ol className="dl-willnot-list">
          {rules.map((r) => (
            <li key={r} className="dl-rise">
              {r}
            </li>
          ))}
        </ol>
      </PlateFrame>
      <div className="dl-wrap">
        <References title={t('eth.refs', { defaultValue: 'References' })} ids={['ienca2017', 'yuste2017', 'oecd2019', 'dwork2014', 'gebru2021']} />
      </div>
      <NextPlates
        links={[
          {
            to: '/deeplink/charter',
            label: t('eth.next-charter', { defaultValue: 'Charter' }),
            line: t('eth.next-charter-line', { defaultValue: 'The commitments in full.' }),
          },
          {
            to: '/deeplink/open-problems',
            label: t('eth.next-open', { defaultValue: 'Open problems' }),
            line: t('eth.next-open-line', { defaultValue: 'Privacy for neural data is one of them.' }),
          },
        ]}
      />
    </div>
  );
}
