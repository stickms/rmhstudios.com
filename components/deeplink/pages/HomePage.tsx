/**
 * The front page, a frontispiece: the headline in foil over a real astrolabe, a vellum plate of a 64-channel synthetic
 * recording in the margin. Below it: the claim in two columns with marginal counts;
 * a decoder that is wrong by a known amount; the six capabilities as a ledger; a contents ruler of the site's pages; and
 * what the co-scientist will not do, in a deep-lapis band.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CAPABILITY_IDS, DEEPLINK_PAGES, REGION_IDS } from '@/lib/deeplink/site';
import type { DeeplinkPage } from '@/lib/deeplink/site';
import { HeroRaster } from '../HeroRaster';
import { useCapabilityList } from '../data/capabilities';
import { CITATIONS } from '../data/citations';
import { kalmanDemo } from '../math/kalman';
import { Ornament, Plate } from '../pieces';
import { DlLink } from '../shared';
import type { DlTo } from '../shared';

const DEMO_SEED = 7;
/** The sessions the interval is taken over: twelve other seeds, run once when the page is idle. */
const SPREAD_SEEDS = Array.from({ length: 12 }, (_, i) => i + 1);

function Hero() {
  const { t } = useTranslation('c-deeplink');
  const hero = useRef<HTMLElement>(null);
  const plate = useRef<HTMLDivElement>(null);
  return (
    <header ref={hero} className="ix-hero">
      <Ornament kind="astrolabe" className="ix-astro" />
      <div className="ix-hero-inner">
        <p className="ix-eyebrow dl-sc">{t('home.eyebrow-plain', { defaultValue: 'RMH Deeplink, a co-scientist for neural interfaces' })}</p>
        <h1 className="ix-title dl-foil-text">
          <span className="ix-line">
            <span>{t('home.t-the', { defaultValue: 'The' })}</span> <span>{t('home.t-future', { defaultValue: 'future' })}</span>
          </span>{' '}
          <span className="ix-line ix-is">
            <span>{t('home.t-is', { defaultValue: 'is' })}</span> <span>{t('home.t-neural', { defaultValue: 'neural.' })}</span>
          </span>
        </h1>
        <p className="ix-sub">{t('home.statement', { defaultValue: 'One instrument. Every experiment. Honest error bars.' })}</p>
        <div className="ix-ctas">
          <DlLink to="/deeplink/co-scientist" className="dl-btn dl-btn-gilt">
            {t('home.cta-primary', { defaultValue: 'Meet the co-scientist' })}
          </DlLink>
          <DlLink to="/deeplink/instrument" className="dl-btn">
            {t('home.cta-secondary', { defaultValue: 'Try the instrument' })}
          </DlLink>
        </div>
      </div>
      <Plate as="figure" className="ix-marginalia">
        <div className="ix-raster-box" ref={plate}>
          <HeroRaster hero={plate} />
        </div>
        <figcaption className="ix-honest">{t('home.honest', { defaultValue: '64 channels, synthetic, seed 7. Not a recording of a person.' })}</figcaption>
      </Plate>
    </header>
  );
}

function Claim() {
  const { t } = useTranslation('c-deeplink');
  const margin = [
    { n: CITATIONS.length, label: t('home.n-works', { defaultValue: 'works cited, every one real' }) },
    { n: CAPABILITY_IDS.length, label: t('home.n-caps', { defaultValue: 'capabilities, each with its limits' }) },
    { n: REGION_IDS.length, label: t('home.n-regions', { defaultValue: 'brain regions in the atlas' }) },
    { n: DEEPLINK_PAGES.length, label: t('home.n-pages', { defaultValue: 'pages besides this one' }) },
  ];
  return (
    <section className="ix-claim" aria-labelledby="ix-claim-title">
      <div className="ix-claim-main">
        <h2 id="ix-claim-title" className="ix-h2 ix-h2-big">
          {t('home.statement-title', { defaultValue: 'A partner for the experiment, not a promise about the brain' })}
        </h2>
        <div className="ix-cols">
          <p>
            {t('home.statement-1', {
              defaultValue:
                'Neural interfaces are an engineering problem as much as a neuroscience one. Electrodes record a noisy sum of currents; algorithms turn it into spikes, spikes into features, features into a cursor or a word. Each step has a model, and each model has assumptions that can be written down, simulated and tested.',
            })}
          </p>
          <p>
            {t('home.statement-2', {
              defaultValue:
                'RMH Deeplink is a co-scientist for that work. It drafts hypotheses and protocols, runs them on simulated data with a known answer before anyone records anything, and audits the analysis when real data arrive: leakage between training and test sets, chance levels for the number of trials actually run, intervals on every number. It writes the report; a human author signs it.',
            })}
          </p>
          <p className="ix-pull">{t('home.pull', { defaultValue: 'It does not read minds.' })}</p>
          <p>
            {t('home.statement-3', {
              defaultValue:
                'It stays on the computational side. It does not design surgery, recommend treatment, or claim to read minds. Where the literature is uncertain it says so, and every reference it cites can be checked against the original.',
            })}
          </p>
        </div>
      </div>
      <ul className="ix-margin" aria-label={t('home.margin-label', { defaultValue: 'In numbers' })}>
        {margin.map((m) => (
          <li key={m.label}>
            <span className="ix-n">n = {m.n}</span>
            <span>{m.label}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Two hairlines on one axis: what the cursor really did, and what the decoder said it did. */
function DecoderPanel() {
  const { t } = useTranslation('c-deeplink');
  const [seed, setSeed] = useState(DEMO_SEED);
  const demo = useMemo(() => kalmanDemo(seed), [seed]);
  const [spread, setSpread] = useState<[number, number] | null>(null);
  useEffect(() => {
    const run = () => {
      const r = SPREAD_SEEDS.map((s) => kalmanDemo(s).r2);
      setSpread([Math.min(...r), Math.max(...r)]);
    };
    const idle = typeof window.requestIdleCallback === 'function';
    const id = idle ? window.requestIdleCallback(run) : setTimeout(run, 200);
    return () => {
      if (idle) window.cancelIdleCallback(id as number);
      else clearTimeout(id);
    };
  }, []);

  const W = 720;
  const H = 220;
  const pad = { l: 36, r: 8, t: 12, b: 26 };
  const n = demo.truth.length;
  let hi = 0;
  for (let i = 0; i < n; i++) hi = Math.max(hi, Math.abs(demo.truth[i]!), Math.abs(demo.decoded[i]!));
  const x = (i: number) => pad.l + (i / (n - 1)) * (W - pad.l - pad.r);
  const y = (v: number) => pad.t + (1 - (v / hi + 1) / 2) * (H - pad.t - pad.b);
  const path = (a: Float64Array) => a.reduce((d, v, i) => `${d}${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`, '');
  const seconds = n * demo.dt;

  return (
    <section className="ix-decoder" aria-labelledby="ix-decoder-title">
      <h2 id="ix-decoder-title" className="ix-h2">
        {t('home.dec-title', { defaultValue: 'Watch a decoder be wrong' })}
      </h2>
      <Plate className="ix-decoder-grid">
        <figure className="ix-plot">
          <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('home.dec-alt', { defaultValue: 'Two traces of horizontal cursor velocity over one minute: the true one and the decoded one, following each other closely but not exactly.' })}>
            <line className="ix-zero" x1={pad.l} x2={W - pad.r} y1={y(0)} y2={y(0)} />
            <line className="ix-axisline" x1={pad.l} x2={W - pad.r} y1={H - pad.b} y2={H - pad.b} />
            {[0, 10, 20, 30, 40, 50, 60].map((s) => (
              <g key={s}>
                <line className="ix-axisline" x1={pad.l + (s / seconds) * (W - pad.l - pad.r)} x2={pad.l + (s / seconds) * (W - pad.l - pad.r)} y1={H - pad.b} y2={H - pad.b + 4} />
                <text className="ix-tick" x={pad.l + (s / seconds) * (W - pad.l - pad.r)} y={H - 8} textAnchor={s === 0 ? 'start' : s === 60 ? 'end' : 'middle'}>
                  {s} s
                </text>
              </g>
            ))}
            <path className="ix-true" d={path(demo.truth)} />
            <path className="ix-decoded" d={path(demo.decoded)} />
          </svg>
          <figcaption className="ix-legend">
            <span className="ix-key ix-key-true">{t('home.dec-true', { defaultValue: 'true x-velocity' })}</span>
            <span className="ix-key ix-key-decoded">{t('home.dec-decoded', { defaultValue: 'decoded' })}</span>
          </figcaption>
        </figure>
        <div className="ix-reading">
          <p className="ix-r2">
            <span className="ix-r2-label">R²</span> <span className="ix-r2-value">{demo.r2.toFixed(2)}</span>
          </p>
          <p className="ix-reading-line">
            {spread
              ? t('home.dec-spread', { defaultValue: 'Across twelve other simulated sessions the same decoder scores {{lo}} to {{hi}}.', lo: spread[0].toFixed(2), hi: spread[1].toFixed(2) })
              : t('home.dec-spread-wait', { defaultValue: 'Running twelve other simulated sessions for the interval.' })}
          </p>
          <p className="ix-reading-line">
            {t('home.figs-1b', {
              defaultValue: 'A Kalman filter, fitted on three minutes of 32 simulated units and tested on the next minute. Seed {{seed}}. The truth is planted, so the error can be scored.',
              seed,
            })}
          </p>
          <button type="button" className="dl-btn ix-seed" onClick={() => setSeed((s) => (s % 999) + 1)}>
            {t('home.dec-new', { defaultValue: 'New seed' })}
          </button>
          <DlLink to="/deeplink/methods" className="ix-more">
            {t('home.figs-cta', { defaultValue: 'Read the methods' })}
          </DlLink>
        </div>
      </Plate>
    </section>
  );
}

function Capabilities() {
  const { t } = useTranslation('c-deeplink');
  const caps = useCapabilityList();
  return (
    <section className="ix-caps" aria-labelledby="ix-caps-title">
      <h2 id="ix-caps-title" className="ix-h2">
        {t('home.caps-title', { defaultValue: 'What the co-scientist does' })}
      </h2>
      <ol className="ix-ledger">
        {caps.map((c, i) => (
          <li key={c.id}>
            <DlLink to={`/deeplink/capabilities/${c.id}`} className="ix-row">
              <span className="ix-row-n">{String(i + 1).padStart(2, '0')}</span>
              <span className="ix-row-name">{c.name}</span>
              <span className="ix-row-motto">{c.motto}</span>
              <span className="ix-row-summary">{c.summary}</span>
            </DlLink>
          </li>
        ))}
      </ol>
      <p className="ix-loop-line">
        {t('home.loop-line', { defaultValue: 'Hypothesis, protocol, simulation, analysis, report: the loop they run in, with a worked example.' })}{' '}
        <DlLink to="/deeplink/co-scientist" className="ix-more">
          {t('home.next-co', { defaultValue: 'The co-scientist' })}
        </DlLink>
      </p>
    </section>
  );
}

const RULER: readonly Exclude<DeeplinkPage, 'overview'>[] = ['co-scientist', 'capabilities', 'atlas', 'instrument', 'methods', 'open-problems', 'bibliography', 'glossary', 'ethics', 'charter'];

function Ruler() {
  const { t } = useTranslation('c-deeplink');
  const names: Record<Exclude<DeeplinkPage, 'overview'>, string> = {
    'co-scientist': t('nav.co-scientist', { defaultValue: 'The co-scientist' }),
    capabilities: t('nav.capabilities', { defaultValue: 'Capabilities' }),
    atlas: t('nav.atlas', { defaultValue: 'Atlas' }),
    instrument: t('nav.instrument', { defaultValue: 'Instrument' }),
    methods: t('nav.methods', { defaultValue: 'Methods' }),
    'open-problems': t('nav.open-problems', { defaultValue: 'Open problems' }),
    bibliography: t('nav.bibliography', { defaultValue: 'Bibliography' }),
    glossary: t('nav.glossary', { defaultValue: 'Glossary' }),
    ethics: t('nav.ethics', { defaultValue: 'Ethics and neuro-rights' }),
    charter: t('nav.charter', { defaultValue: 'Charter' }),
  };
  return (
    <section className="ix-ruler" aria-labelledby="ix-ruler-title">
      <h2 id="ix-ruler-title" className="ix-h2">
        {t('home.ruler-title', { defaultValue: 'Every page, in reading order' })}
      </h2>
      <ol className="ix-ticks">
        {RULER.map((p, i) => (
          <li key={p}>
            <DlLink to={`/deeplink/${p}` as DlTo} className="ix-tickslab">
              <span className="ix-tick-n">{String(i + 1).padStart(2, '0')}</span>
              <span className="ix-tick-name">{names[p]}</span>
            </DlLink>
          </li>
        ))}
      </ol>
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
    <section className="ix-not" aria-labelledby="ix-not-title">
      <div className="ix-not-inner">
        <h2 id="ix-not-title" className="ix-not-title">
          {t('home.not-title', { defaultValue: 'What it will not do' })}
        </h2>
        <ul className="ix-not-list">
          {items.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
        <DlLink to="/deeplink/ethics" className="ix-not-link">
          {t('home.not-cta', { defaultValue: 'Ethics, neuro-rights and data governance' })}
        </DlLink>
      </div>
    </section>
  );
}

export default function HomePage() {
  return (
    <div className="ix">
      <Hero />
      <Claim />
      <DecoderPanel />
      <Capabilities />
      <Ruler />
      <WillNot />
    </div>
  );
}
