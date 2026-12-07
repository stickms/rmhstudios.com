/**
 * Careers: the founding roles, how we hire, how we work. Applying is by email.
 */
import { useTranslation } from 'react-i18next';
import { CAREERS_EMAIL, ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, Neuron, PunchCard } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';

const APPLY = (role: string) =>
  `mailto:${CAREERS_EMAIL}?subject=${encodeURIComponent(`Careers — Adaptive Intelligence — ${role}`)}`;

export default function CareersPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const roles = [
    {
      id: 'ledger',
      title: t('careers.role.ledger.title', { defaultValue: 'Founding engineer, Ledger and runtime' }),
      work: t('careers.role.ledger.work', {
        defaultValue:
          'Content-addressed storage, the hash-chained record of every run, and the engine that re-executes it and compares outputs.',
      }),
      bring: t('careers.role.ledger.bring', {
        defaultValue:
          'Systems programming, storage that has survived production, and strong opinions about reproducible builds.',
      }),
      specimen: <PunchCard text="ledger" className="k-role-specimen" draw />,
    },
    {
      id: 'numerics',
      title: t('careers.role.numerics.title', { defaultValue: 'Numerics and HPC engineer' }),
      work: t('careers.role.numerics.work', {
        defaultValue:
          'Integrators, event-driven schemes, parallel spike exchange and the memory layout that decides how big a network fits on a node.',
      }),
      bring: t('careers.role.numerics.bring', {
        defaultValue:
          'You have profiled a simulator on a cluster and can explain why a run was slow in terms of bandwidth, not guesswork.',
      }),
      specimen: <Gear teeth={22} className="k-role-specimen" draw />,
    },
    {
      id: 'modeller',
      title: t('careers.role.modeller.title', { defaultValue: 'Computational neuroscientist' }),
      work: t('careers.role.modeller.work', {
        defaultValue:
          'The reference models, the validation statistics and the benchmarks the Emulator is scored against.',
      }),
      bring: t('careers.role.modeller.bring', {
        defaultValue:
          'Published network or single-cell models you would defend in review, and the habit of asking what a result would look like if it were wrong.',
      }),
      specimen: <Neuron seed={82} depth={4} className="k-role-specimen" draw />,
    },
    {
      id: 'neuromorphic',
      title: t('careers.role.neuromorphic.title', { defaultValue: 'Neuromorphic software engineer' }),
      work: t('careers.role.neuromorphic.work', {
        defaultValue:
          'Quantisation, partitioning and the toolchain that takes a validated network onto a chip and measures what changed.',
      }),
      bring: t('careers.role.neuromorphic.bring', {
        defaultValue:
          'Experience with spiking hardware or its toolchains, and care about the difference between a measured number and a datasheet number.',
      }),
      specimen: <PunchCard text="chip" className="k-role-specimen" draw />,
    },
  ];
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="X"
        family="Operarii"
        title={t('careers.hero.title', { defaultValue: 'Careers' })}
        line={t('careers.hero.line', {
          defaultValue:
            'We are hiring founding engineers and scientists to build the simulator, the record and the validation behind a brain on a computer.',
        })}
        specimen={<Neuron seed={88} depth={5} className="k-phero-svg" />}
      >
        <a
          className="k-cta k-cta--lume"
          href={`mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`}
        >
          <span>{t('were-hiring', { defaultValue: "We're hiring" })}</span>
        </a>
      </PageHero>
      <section className="k-sec" aria-labelledby="roles-h">
        <div className="k-wrap">
          <PlateHead
            id="roles-h"
            plate="I"
            family="Munera"
            title={t('careers.roles.title', { defaultValue: 'Founding roles' })}
          />
          <div className="k-jobs" data-stagger="">
            {roles.map((r) => (
              <Frame as="article" key={r.id} className="k-job">
                {r.specimen}
                <h3 className="k-heading">{r.title}</h3>
                <dl className="k-role-dl">
                  <div>
                    <dt>{t('careers.role.work', { defaultValue: 'The work' })}</dt>
                    <dd>{r.work}</dd>
                  </div>
                  <div>
                    <dt>{t('careers.role.bring', { defaultValue: 'You bring' })}</dt>
                    <dd>{r.bring}</dd>
                  </div>
                </dl>
                <a className="k-link k-more" href={APPLY(r.title)}>
                  {t('careers.role.apply', { defaultValue: 'Write to us about this role' })}
                </a>
              </Frame>
            ))}
          </div>
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="hire-h">
        <div className="k-wrap k-two">
          <div>
            <PlateHead
              id="hire-h"
              plate="II"
              family="Ratio"
              title={t('careers.hire.title', { defaultValue: 'How we hire' })}
            />
            <ol className="k-numbered" data-stagger="">
              <li>
                {t('careers.hire.1', {
                  defaultValue: 'Write to us with something you built and what you would do differently now.',
                })}
              </li>
              <li>{t('careers.hire.2', { defaultValue: 'A conversation about it.' })}</li>
              <li>
                {t('careers.hire.3', {
                  defaultValue: 'A work sample on a real problem from our backlog, sized to take an afternoon.',
                })}
              </li>
              <li>{t('careers.hire.4', { defaultValue: 'Meet the team, then a decision.' })}</li>
            </ol>
          </div>
          <div>
            <PlateHead
              id="work-h"
              plate="III"
              family="Mores"
              title={t('careers.work.title', { defaultValue: 'How we work' })}
            />
            <ul className="k-list" data-stagger="">
              <li>
                {t('careers.work.1', {
                  defaultValue: 'We run our own simulations through the Ledger before we ask anyone else to.',
                })}
              </li>
              <li>
                {t('careers.work.2', {
                  defaultValue: 'Decisions are written down with their reasons, like everything else here.',
                })}
              </li>
              <li>
                {t('careers.work.3', {
                  defaultValue: 'Scientists and engineers sit on the same team and review each other’s work.',
                })}
              </li>
            </ul>
          </div>
        </div>
      </section>
      <ClosingBand
        line={t('careers.close.line', { defaultValue: 'Help build a brain you can check.' })}
        body={t('hiring-note', { defaultValue: 'Hiring founding engineers.' })}
      >
        <a
          className="k-cta k-cta--lume"
          href={`mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`}
        >
          <span>{CAREERS_EMAIL}</span>
        </a>
        <Cta to="/adaptive-intelligence/method" variant="line">
          {t('careers.close.method', { defaultValue: 'Read how we validate' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
