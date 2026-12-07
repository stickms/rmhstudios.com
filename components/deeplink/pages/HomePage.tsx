/**
 * The frontispiece. "The future is neural." over a lapis night with a turning astrolabe; the statement; the pinned tour
 * of the eight atlas plates around the engraved brain; the six capabilities; the research loop as an orrery; one
 * computed figure; what the co-scientist will not do; and the close.
 */
import { useTranslation } from 'react-i18next';
import { Genie, LiquidReveal, Tunnel } from '@/components/venture-fx';
import { BrainTour } from '../brain/BrainTour';
import { useCapabilityList } from '../data/capabilities';
import { useLoop } from '../data/loop';
import { useRegionList } from '../data/regions';
import { OscilloscopeFigure, RasterMarginalia } from '../figures/figures';
import { LoopOrrery } from '../LoopOrrery';
import { useGsapScope } from '../motion/useGsapScope';
import { usePageMotion } from '../motion/usePageMotion';
import { Astrolabe, Cartouche, GiltRule, Illuminated, PlateFrame, Rosette, roman } from '../ornament';
import { DlLink, NextPlates, SectionHead } from '../shared';

function Hero() {
  const { t } = useTranslation('c-deeplink');
  // The astrolabe turns and the title sinks a little as the frontispiece scrolls away (scrubbed, so it runs backwards
  // too). Server HTML is the resting state.
  const scope = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const el = scope.current;
    if (reduced || !el) return;
    const tl = gsap.timeline({
      scrollTrigger: { trigger: el, start: 'top top', end: 'bottom top', scrub: 0.5 },
    });
    tl.to('.dl-hero-astrolabe', { rotation: 48, scale: 1.12, ease: 'none' }, 0)
      .to('.dl-hero-astrolabe .dl-alidade', { rotation: -120, svgOrigin: '500 500', ease: 'none' }, 0)
      .to('.dl-hero-title', { yPercent: 18, autoAlpha: 0.2, ease: 'none' }, 0)
      .to('.dl-hero-marginalia', { yPercent: -30, ease: 'none' }, 0);
    gsap.from('.dl-hero-line', { yPercent: 110, autoAlpha: 0, duration: 1.2, ease: 'power4.out', stagger: 0.12, delay: 0.1 });
  });

  return (
    <header ref={scope} className="dl-hero">
      <Astrolabe className="dl-hero-astrolabe" />
      <div className="dl-hero-marginalia" aria-hidden="true">
        <RasterMarginalia />
      </div>
      <div className="dl-wrap dl-hero-inner">
        <p className="dl-sc dl-hero-eyebrow">
          {t('home.eyebrow', { defaultValue: 'RMH Deeplink · a co-scientist for neural interfaces' })}
        </p>
        <h1 className="dl-hero-title">
          <span className="dl-hero-line">{t('home.title-1', { defaultValue: 'The future' })}</span>{' '}
          <span className="dl-hero-line">{t('home.title-2', { defaultValue: 'is neural.' })}</span>
        </h1>
        <p className="dl-hero-statement">
          {t('home.statement', { defaultValue: 'One instrument. Every experiment. Honest error bars.' })}
        </p>
        <p className="dl-lede dl-hero-lede">
          {t('home.lede', {
            defaultValue:
              'An AI research partner for the computational side of brain–computer interfaces: it proposes decoders and calibration protocols, runs closed-loop simulations, audits datasets and metrics, and writes up results with their uncertainty.',
          })}
        </p>
        <div className="dl-actions">
          <DlLink to="/deeplink/co-scientist" className="dl-button">
            {t('home.cta-primary', { defaultValue: 'Meet the co-scientist' })}
          </DlLink>
          <DlLink to="/deeplink/instrument" className="dl-button-line">
            {t('home.cta-secondary', { defaultValue: 'Try the instrument' })}
          </DlLink>
        </div>
      </div>
      <p className="dl-hero-scroll dl-sc" aria-hidden="true">
        {t('home.scroll', { defaultValue: 'Turn the plates' })}
      </p>
    </header>
  );
}

function Statement() {
  const { t } = useTranslation('c-deeplink');
  return (
    <section className="dl-statement dl-wrap" aria-labelledby="dl-statement-title">
      <Cartouche label={t('home.statement-label', { defaultValue: 'The premise' })} id="dl-statement-title">
        {t('home.statement-title', { defaultValue: 'A partner for the experiment, not a promise about the brain' })}
      </Cartouche>
      <div className="dl-columns dl-rise">
        <Illuminated
          text={t('home.statement-1', {
            defaultValue:
              'Neural interfaces are an engineering problem as much as a neuroscience one. Electrodes record a noisy sum of currents; algorithms turn it into spikes, spikes into features, features into a cursor or a word. Each step has a model, and each model has assumptions that can be written down, simulated and tested.',
          })}
        />
        <p>
          {t('home.statement-2', {
            defaultValue:
              'RMH Deeplink is a co-scientist for that work. It drafts hypotheses and protocols, runs them on simulated data with a known answer before anyone records anything, and audits the analysis when real data arrive: leakage between training and test sets, chance levels for the number of trials actually run, intervals on every number. It writes the report; a human author signs it.',
          })}
        </p>
        <p>
          {t('home.statement-3', {
            defaultValue:
              'It stays on the computational side. It does not design surgery, recommend treatment, or claim to read minds. Where the literature is uncertain it says so, and every reference it cites can be checked against the original.',
          })}
        </p>
      </div>
      <figure className="dl-liquid dl-rise">
        <LiquidReveal
          base="/deeplink/brain-plate.webp"
          reveal="/deeplink/brain-plate-vellum.webp"
          alt={t('home.liquid-alt', { defaultValue: 'The engraved brain, lateral view, drawn as gilt stipple on lapis and as ink on vellum' })}
          tint="#d9b65c"
          className="dl-liquid-stage"
        />
        <figcaption className="dl-figure-caption">
          {t('home.liquid-caption', {
            defaultValue: 'One plate, two printings: move across it to wipe the lapis state away and uncover the vellum proof. The stipple is a drawing, not a scan.',
          })}
        </figcaption>
      </figure>
    </section>
  );
}

function Capabilities() {
  const { t } = useTranslation('c-deeplink');
  const caps = useCapabilityList();
  return (
    <section className="dl-section dl-wrap" aria-labelledby="dl-caps-title">
      <SectionHead
        id="dl-caps-title"
        label={t('home.caps-label', { defaultValue: 'Six capabilities' })}
        title={t('home.caps-title', { defaultValue: 'What the co-scientist does' })}
      />
      <Genie>
      <ol className="dl-cap-grid">
        {caps.map((c, i) => (
          <PlateFrame key={c.id} as="li" className="dl-cap-card dl-rise">
            <p className="dl-sc dl-cap-num">{t('home.cap-plate', { defaultValue: 'Plate {{n}}', n: roman(i + 1) })}</p>
            <h3 className="dl-cap-name">
              <DlLink to={`/deeplink/capabilities/${c.id}`} className="dl-stretch">
                {c.name}
              </DlLink>
            </h3>
            <p className="dl-cap-motto">{c.motto}</p>
            <p className="dl-cap-summary">{c.summary}</p>
          </PlateFrame>
        ))}
      </ol>
      </Genie>
    </section>
  );
}

function Instruments() {
  const { t } = useTranslation('c-deeplink');
  return (
    <section className="dl-section dl-wrap dl-split" aria-labelledby="dl-figs-title">
      <div className="dl-split-copy dl-rise">
        <SectionHead
          id="dl-figs-title"
          label={t('home.figs-label', { defaultValue: 'Computed, not drawn' })}
          title={t('home.figs-title', { defaultValue: 'Every figure is a function of its formula' })}
        />
        <p>
          {t('home.figs-1', {
            defaultValue:
              'The trace beside this paragraph is synthetic: Gaussian noise at 10 µV plus two units with spikes of known shape at known times, sampled at 30 kHz. A threshold at −4 times the noise estimate (the median absolute value divided by 0.6745) finds the crossings. Because the truth is planted, the detector can be scored.',
          })}
        </p>
        <p>
          {t('home.figs-2', {
            defaultValue:
              'That is the co-scientist’s habit in miniature: before trusting a method on real data, run it where the answer is known. Every figure on this site is computed in the page from the formula or simulation it illustrates, and the numbers sit in a table beneath it.',
          })}
        </p>
        <DlLink to="/deeplink/methods" className="dl-button-line">
          {t('home.figs-cta', { defaultValue: 'Read the methods' })}
        </DlLink>
      </div>
      <OscilloscopeFigure n="I" />
    </section>
  );
}

function WillNot() {
  const { t } = useTranslation('c-deeplink');
  const items = [
    t('home.not-1', { defaultValue: 'Give medical advice, design procedures on people, or recommend treatments.' }),
    t('home.not-2', { defaultValue: 'Claim to read thoughts. Decoders read task variables they were trained on, in the task they were trained in.' }),
    t('home.not-3', { defaultValue: 'Hold raw neural data. Labs keep their recordings; the co-scientist works on what they choose to release.' }),
    t('home.not-4', { defaultValue: 'Report a number without its interval, or a result without its chance level.' }),
    t('home.not-5', { defaultValue: 'Sign a paper. A human author answers for every claim.' }),
  ];
  return (
    <PlateFrame as="section" tone="lapis" className="dl-willnot dl-wrap" labelledBy="dl-willnot-title">
      <Rosette className="dl-willnot-rosette" />
      <Cartouche label={t('home.not-label', { defaultValue: 'The limits, first' })} id="dl-willnot-title">
        {t('home.not-title', { defaultValue: 'What it will not do' })}
      </Cartouche>
      <ul className="dl-willnot-list">
        {items.map((s) => (
          <li key={s} className="dl-rise">
            {s}
          </li>
        ))}
      </ul>
      <DlLink to="/deeplink/ethics" className="dl-button-line">
        {t('home.not-cta', { defaultValue: 'Ethics, neuro-rights and data governance' })}
      </DlLink>
    </PlateFrame>
  );
}

function Close() {
  const { t } = useTranslation('c-deeplink');
  return (
    <section className="dl-close" aria-labelledby="dl-close-title">
      <Tunnel colors={['#8f6d27', '#d9b65c', '#fff1c4']} background="#050b24" className="dl-tunnel">
        <div className="dl-wrap dl-close-inner">
          <GiltRule />
          <h2 id="dl-close-title" className="dl-close-title">
            {t('home.close-title', { defaultValue: 'The future is neural. The error bars are ours.' })}
          </h2>
          <p className="dl-lede">
            {t('home.close-lede', {
              defaultValue: 'Start with the worked example: a decoder that drifts, a protocol that catches it, and a report that says how sure it is.',
            })}
          </p>
        </div>
      </Tunnel>
      <Astrolabe className="dl-close-astrolabe" />
      <NextPlates
        links={[
          {
            to: '/deeplink/co-scientist',
            label: t('home.next-co', { defaultValue: 'The co-scientist' }),
            line: t('home.next-co-line', { defaultValue: 'The loop and a worked example, end to end.' }),
          },
          {
            to: '/deeplink/atlas',
            label: t('home.next-atlas', { defaultValue: 'The atlas' }),
            line: t('home.next-atlas-line', { defaultValue: 'Eight regions, what is decoded there, and the caveats.' }),
          },
          {
            to: '/deeplink/open-problems',
            label: t('home.next-open', { defaultValue: 'Open problems' }),
            line: t('home.next-open-line', { defaultValue: 'What nobody, the co-scientist included, has solved.' }),
          },
        ]}
      />
    </section>
  );
}

export default function HomePage() {
  const regions = useRegionList();
  const loop = useLoop();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-home">
      <Hero />
      <Statement />
      <BrainTour regions={regions} />
      <Capabilities />
      <LoopOrrery stages={loop} pinned />
      <Instruments />
      <WillNot />
      <Close />
    </div>
  );
}
