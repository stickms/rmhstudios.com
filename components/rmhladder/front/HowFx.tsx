/**
 * How it works: the evidence scale opened by a clip-path (ClipReveal), the crew of a run assembled by a swarm of
 * labelled cursors (AgenticBuild), and the three verdicts a posting can earn as engravings that break up and re-form
 * as you scroll (Disintegrate).
 */
import { useTranslation } from 'react-i18next';
import { AgenticBuild } from '@/components/venture-fx/AgenticBuild';
import { ClipReveal } from '@/components/venture-fx/ClipReveal';
import { Disintegrate } from '@/components/venture-fx/Disintegrate';
import { Engrave } from '../motion/Engrave';
import { Plate } from '../site/ornament';
import { SectionHead } from './shared';
import { EVIDENCE_POINTS } from './HowItWorksPage';

/** The 100 points as one engraved bar, opened left to right (right to left in Arabic). */
export function EvidenceScale() {
  const { t } = useTranslation('c-rmhladder');
  const P = EVIDENCE_POINTS;
  const parts = [
    { key: 'feed', label: t('fx.scale.feed', { defaultValue: 'Official feed' }), n: P.officialFeed },
    { key: 'title', label: t('fx.scale.title', { defaultValue: 'Title' }), n: P.title },
    { key: 'us', label: t('fx.scale.us', { defaultValue: 'US' }), n: P.us },
    { key: 'company', label: t('fx.scale.company', { defaultValue: 'Company' }), n: P.company },
    { key: 'apply', label: t('fx.scale.apply', { defaultValue: 'Apply' }), n: P.apply },
    { key: 'req', label: t('fx.scale.req', { defaultValue: 'Req. ID' }), n: P.requisition },
    { key: 'open', label: t('fx.scale.open', { defaultValue: 'Open' }), n: P.noClosedLanguage },
  ];
  return (
    <Engrave as="section" className="lx-band" aria-labelledby="lx-scale-title">
      <SectionHead
        numeral="II½"
        id="lx-scale-title"
        title={t('fx.scale.heading', { defaultValue: 'A hundred points, to scale' })}
        line={t('fx.scale.line', {
          defaultValue: 'The same evidence table as a bar: each part as wide as the points it earns.',
        })}
      />
      <ClipReveal shape="wipe" duration={1.3}>
        <ol className="lx-scale">
          {parts.map((p) => (
            <li key={p.key} className="lx-scale__part" style={{ flexGrow: p.n }}>
              <span className="lx-scale__n">{p.n}</span>
              <span className="lx-scale__label">{p.label}</span>
            </li>
          ))}
        </ol>
      </ClipReveal>
    </Engrave>
  );
}

/** Four hands on one run, built by cursors. */
export function CrewBand() {
  const { t } = useTranslation('c-rmhladder');
  const crew = [
    {
      name: t('fx.crew.reader', { defaultValue: 'Reader' }),
      text: t('fx.crew.readerText', { defaultValue: 'Reads each board’s own feed at 11:00 and 23:00 UTC.' }),
    },
    {
      name: t('fx.crew.checker', { defaultValue: 'Checker' }),
      text: t('fx.crew.checkerText', { defaultValue: 'Fetches the live page and scores the evidence out of 100.' }),
    },
    {
      name: t('fx.crew.ranker', { defaultValue: 'Ranker' }),
      text: t('fx.crew.rankerText', {
        defaultValue: 'Orders what survives by programme, freshness, deadline and you.',
      }),
    },
    {
      name: t('fx.crew.keeper', { defaultValue: 'Keeper' }),
      text: t('fx.crew.keeperText', {
        defaultValue: 'Retires anything unseen for 30 days and hands thin evidence to a person.',
      }),
    },
  ];
  return (
    <section className="lx-band" aria-labelledby="lx-crew-title">
      <AgenticBuild
        className="lx-crew"
        agents={[
          { name: crew[0].name, color: '#8f2d1c' },
          { name: crew[1].name, color: '#2f5a4e' },
          { name: crew[2].name, color: '#9a7428' },
          { name: crew[3].name, color: '#5a4430' },
        ]}
      >
        <div className="lx-sechead" data-fx-build="">
          <h2 className="lx-display lx-display--md" id="lx-crew-title">
            {t('fx.crew.title', { defaultValue: 'Four hands on every run' })}
          </h2>
          <p className="lx-lede">
            {t('fx.crew.line', { defaultValue: 'Each run is the same four jobs, done in the same order.' })}
          </p>
        </div>
        <ol className="lx-crew__list">
          {crew.map((c, i) => (
            <li key={c.name} data-fx-build={c.name}>
              <Plate numeral={`Tav. ${i + 1}`}>
                <h3 className="lx-heading">{c.name}</h3>
                <p>{c.text}</p>
              </Plate>
            </li>
          ))}
        </ol>
      </AgenticBuild>
    </section>
  );
}

/** The three verdicts, each an engraving of the stair at a different height. */
export function VerdictChapters() {
  const { t } = useTranslation('c-rmhladder');
  const chapters = [
    {
      id: 'verified',
      image: '/images/rmhladder/stair-summit.svg',
      alt: t('fx.verdict.summitAlt', { defaultValue: 'An engraving of a tall stair reaching the top of a vault.' }),
      title: t('fx.verdict.verified', { defaultValue: '85 to 100: verified' }),
      text: t('fx.verdict.verifiedText', {
        defaultValue: 'Shown as verified, eligible for alerts and ranked on the board.',
      }),
    },
    {
      id: 'probable',
      image: '/images/rmhladder/stair-flight.svg',
      alt: t('fx.verdict.flightAlt', { defaultValue: 'An engraving of a flight of stairs half-way up.' }),
      title: t('fx.verdict.probable', { defaultValue: '60 to 84: probable' }),
      text: t('fx.verdict.probableText', {
        defaultValue: 'Shown, marked probable, and never alerted on until the next run firms it up.',
      }),
    },
    {
      id: 'review',
      image: '/images/rmhladder/stair-foot.svg',
      alt: t('fx.verdict.footAlt', { defaultValue: 'An engraving of the first steps at the foot of a stair.' }),
      title: t('fx.verdict.review', { defaultValue: 'Below 60: a person reads it' }),
      text: t('fx.verdict.reviewText', {
        defaultValue: 'Held off the board and opened as a review task for an admin.',
      }),
    },
  ];
  return (
    <Disintegrate
      background="#1b130c"
      className="lx-verdicts"
      copyClassName="lx-verdicts__copy"
      chapters={chapters.map((c) => ({
        id: c.id,
        image: c.image,
        alt: c.alt,
        content: (
          <>
            <h2 className="lx-display lx-display--sm">{c.title}</h2>
            <p>{c.text}</p>
          </>
        ),
      }))}
    />
  );
}
