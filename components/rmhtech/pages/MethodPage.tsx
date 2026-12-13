/**
 * Validation (method), composed from the page kit (kit.tsx) as a product page in the keynote scheme. The launch line is
 * one word, "agree?". Then the bench on the stage: two runs of the same network set against each other and judged three
 * ways (bit-exact, spike-time, statistical), with a choice of run, a jitter slider, two rasters and three verdict tiles.
 * Then what those three words mean (tiles), the statistics (a bento of five), how numerical error is told from model
 * error (a paragraph that fills as it is read), the failure modes as a numbered ruled list, and the close. The bench
 * computes in the browser (the reference run takes about a tenth of a second); the text is complete in the server HTML.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Fill, Hero, SectionHead, Tile } from '../kit';
import { BRUNEL_MINI, brunelRaster } from '@/lib/adaptive-intelligence/neuro';
import type { Raster } from '@/lib/adaptive-intelligence/neuro';
import {
  COINCIDENCE_MS,
  CV_TOLERANCE,
  RATE_TOLERANCE,
  SPIKE_TIME_SHARE,
  jitterSpikes,
  judge,
} from '@/lib/adaptive-intelligence/agreement';
import type { Spike } from '@/lib/adaptive-intelligence/agreement';
import './method.css';

type Kind = 'copy' | 'half' | 'seed';
const KINDS: readonly Kind[] = ['copy', 'half', 'seed'];

const ROWS = 200; // every fifth neuron of the 1,000
const W = 300; // one unit is one millisecond
const H = 100;

/** The spikes of every fifth neuron as one path of ticks; `keep` picks which of the list to draw. */
function ticks(spikes: readonly Spike[], keep?: (k: number) => boolean): string {
  let d = '';
  for (let k = 0; k < spikes.length; k++) {
    const [t, i] = spikes[k]!;
    if (i % 5 !== 0 || (keep && !keep(k))) continue;
    d += `M${t.toFixed(2)} ${((i / 5) * (H / ROWS)).toFixed(2)}v${(H / ROWS) * 0.8}`;
  }
  return d;
}

function Strip({ label, ink, miss }: { label: string; ink: string; miss?: string }) {
  return (
    <figure className="mt-raster">
      <figcaption>{label}</figcaption>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true" focusable="false">
        <path d={ink} className="mt-ink" />
        {miss ? <path d={miss} className="mt-miss" /> : null}
      </svg>
    </figure>
  );
}

export default function MethodPage() {
  const { t } = useTranslation('c-rmhtech');
  const [kind, setKind] = useState<Kind>('half');
  const [jitter, setJitter] = useState(0);
  const [ref, setRef] = useState<Raster | null>(null);
  const [runs, setRuns] = useState<Partial<Record<Kind, readonly Spike[]>>>({});
  const cache = useRef<Partial<Record<Kind, readonly Spike[]>>>({});

  // The reference run once, then the chosen candidate on demand; each is cached.
  useEffect(() => {
    const id = window.setTimeout(() => {
      const r = brunelRaster(BRUNEL_MINI);
      cache.current.copy = r.spikes;
      setRef(r);
      setRuns({ ...cache.current });
    }, 0);
    return () => window.clearTimeout(id);
  }, []);
  useEffect(() => {
    if (!ref || cache.current[kind]) return;
    const id = window.setTimeout(() => {
      cache.current[kind] =
        kind === 'half'
          ? brunelRaster({ ...BRUNEL_MINI, dt: BRUNEL_MINI.dt / 2 }).spikes
          : brunelRaster({ ...BRUNEL_MINI, seed: 2001 }).spikes;
      setRuns({ ...cache.current });
    }, 0);
    return () => window.clearTimeout(id);
  }, [kind, ref]);

  const candidate = useMemo(() => {
    const base = runs[kind];
    if (!ref || !base) return null;
    const spikes = jitter > 0 ? jitterSpikes(base, jitter, ref.T) : base;
    const v = judge(ref, spikes);
    return { spikes, v };
  }, [ref, runs, kind, jitter]);

  const refPath = useMemo(() => (ref ? ticks(ref.spikes) : ''), [ref]);
  const candPath = useMemo(
    () => (candidate ? ticks(candidate.spikes, (k) => candidate.v.spike.matched[k]!) : ''),
    [candidate],
  );
  const missPath = useMemo(
    () => (candidate ? ticks(candidate.spikes, (k) => !candidate.v.spike.matched[k]!) : ''),
    [candidate],
  );

  const kindLabel: Record<Kind, string> = {
    copy: t('method.bench.copy', { defaultValue: 'The same run, copied' }),
    half: t('method.bench.half', { defaultValue: 'Re-run at half the step' }),
    seed: t('method.bench.seed', { defaultValue: 'Another seed, seed 2001' }),
  };
  const same = t('method.bench.same', { defaultValue: 'same' });
  const differs = t('method.bench.differs', { defaultValue: 'differs' });
  const pct = (x: number) => `${(x * 100).toFixed(x > 0.995 || x < 0.005 ? 0 : 1)}%`;
  const v = candidate?.v;

  const levels = [
    {
      id: 'bits',
      title: t('method.l.bits.title', { defaultValue: 'Bit-exact' }),
      body: t('method.l.bits.body', {
        defaultValue:
          'Every output hash matches. Possible only with the same code, the same arithmetic and the same order of operations. It is the right test for a software change that should not change results.',
      }),
    },
    {
      id: 'spikes',
      title: t('method.l.spikes.title', { defaultValue: 'Spike-time agreement' }),
      body: t('method.l.spikes.body', {
        defaultValue:
          'Individual spikes land within a tolerance of the reference. It holds for a short time and then fails in chaotic networks, however accurate the integrator, so it cannot be the test for a long run.',
      }),
    },
    {
      id: 'stats',
      title: t('method.l.stats.title', { defaultValue: 'Statistical agreement' }),
      body: t('method.l.stats.body', {
        defaultValue:
          'Distributions of rates, irregularity and correlations agree with the reference within a tolerance fixed in advance. This is what “the simulations match” means for network models, and what the Emulator reports.',
      }),
    },
  ];
  const stats = [
    {
      k: t('method.s.rate', { defaultValue: 'Rate' }),
      v: t('method.s.rate.v', {
        defaultValue: 'Mean and distribution of firing rate per population, after discarding the transient.',
      }),
    },
    {
      k: t('method.s.cv', { defaultValue: 'Irregularity' }),
      v: t('method.s.cv.v', {
        defaultValue:
          'Coefficient of variation of inter-spike intervals; near 1 for Poisson-like firing, near 0 for clock-like.',
      }),
    },
    {
      k: t('method.s.corr', { defaultValue: 'Correlation' }),
      v: t('method.s.corr.v', {
        defaultValue:
          'Pairwise spike-count correlation over a window, and the population-rate spectrum, which shows oscillations.',
      }),
    },
    {
      k: t('method.s.dist', { defaultValue: 'Distance' }),
      v: t('method.s.dist.v', {
        defaultValue:
          'A two-sample distance between distributions, such as Kolmogorov–Smirnov or Wasserstein, with its value reported and its threshold set before the run.',
      }),
    },
    {
      k: t('method.s.ens', { defaultValue: 'Ensemble' }),
      v: t('method.s.ens.v', {
        defaultValue:
          'The same statistics over several seeds, so a difference can be compared with the spread that seeds alone produce.',
      }),
    },
  ];
  const failures = [
    t('method.f.1', {
      defaultValue: 'Transient mistaken for steady state: statistics measured while the network is still settling.',
    }),
    t('method.f.2', {
      defaultValue:
        'Time step too coarse: spike times shift by up to a step and, near threshold, rates drift. Caught by repeating at half the step.',
    }),
    t('method.f.3', {
      defaultValue:
        'A single seed taken as the answer: the sample variance of a small network can exceed the effect being claimed.',
    }),
    t('method.f.4', {
      defaultValue:
        'Finite-size effects: a miniature of a large network can sit in a different regime from the full one.',
    }),
    t('method.f.5', {
      defaultValue:
        'Unit and constant slips: a threshold in volts against a potential in millivolts. Caught by dimension checks in the plan.',
    }),
    t('method.f.6', {
      defaultValue:
        'Tuning to the test: parameters adjusted until a reference statistic matches, then that statistic offered as evidence. The Emulator records which statistics were used to fit and which were held out.',
    }),
  ];


  const verdicts = [
    {
      id: 'bit',
      name: t('method.bench.v.bit', { defaultValue: 'Bit-exact' }),
      ok: v?.bit,
      note: v
        ? t('method.bench.v.bit.n', {
            defaultValue: 'Every spike identical to the last digit',
          })
        : '',
    },
    {
      id: 'spike',
      name: t('method.bench.v.spike', { defaultValue: 'Spike-time' }),
      ok: v?.spike.ok,
      note: v
        ? t('method.bench.v.spike.n', {
            defaultValue: '{{share}} of spikes have a partner within {{ms}} ms; {{need}} needed',
            share: pct(v.spike.share),
            ms: COINCIDENCE_MS,
            need: pct(SPIKE_TIME_SHARE),
          })
        : '',
    },
    {
      id: 'stat',
      name: t('method.bench.v.stat', { defaultValue: 'Statistical' }),
      ok: v?.stat.ok,
      note: v
        ? t('method.bench.v.stat.n', {
            defaultValue: 'Rate {{r1}} against {{r2}} Hz (within {{rt}}), CV {{c1}} against {{c2}} (within {{ct}})',
            r1: v.stat.refRate.toFixed(1),
            r2: v.stat.candRate.toFixed(1),
            rt: pct(RATE_TOLERANCE),
            c1: v.stat.refCv.toFixed(2),
            c2: v.stat.candCv.toFixed(2),
            ct: CV_TOLERANCE.toFixed(1),
          })
        : '',
    },
  ] as const;
  const two = (i: number) => String(i + 1).padStart(2, '0');

  return (
    <AiPage id="method" ground="paper" className="mt">
      <Band ground="paper" width="wide" className="mt-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('method.hero.title', { defaultValue: 'Method and validation' })}
          title={
            <>
              <span className="ai-sr">{t('method.hero.title', { defaultValue: 'Method and validation' })}: </span>
              <span className="mt-word">{t('method.word', { defaultValue: 'agree?' })}</span>
            </>
          }
          lede={t('method.hero.line', {
            defaultValue:
              'What it means for a simulation to “match”, which statistics we use, and the ways a simulation can look right and be wrong.',
          })}
          actions={
            <>
              <a href="#mt-bench" className="ai-btn">
                {t('method.hero.try', { defaultValue: 'Try the bench' })}
              </a>
              <a href="#fail-h" className="ai-more">
                {t('method.fail.title', { defaultValue: 'Failure modes we look for' })}
                <Chevron />
              </a>
            </>
          }
        />
      </Band>

      <Band ground="screen" width="wide" id="mt-bench" className="mt-bench" labelledBy="mt-bench-h">
        <SectionHead
          id="mt-bench-h"
          align="center"
          eyebrow={t('method.bench.eyebrow', { defaultValue: 'Two runs, three verdicts' })}
          title={t('method.bench.title', { defaultValue: 'The bench' })}
          lede={t('method.bench.lede', {
            defaultValue:
              'A reference run of 1,000 neurons and a second run set beside it, compared spike by spike and statistic by statistic.',
          })}
        />
        <div className="mt-rig" data-rise="">
          <div className="mt-controls">
            <fieldset className="mt-kinds">
              <legend className="ai-sr">
                {t('method.bench.pick', { defaultValue: 'Run to compare with the reference' })}
              </legend>
              {KINDS.map((k) => (
                <label key={k} className="mt-kind">
                  {/* ui-handrolled-ok: a radio in the bench's segmented pill, drawn by method.css on the stage */}
                  <input type="radio" name="mt-kind" value={k} checked={kind === k} onChange={() => setKind(k)} />
                  <span>{kindLabel[k]}</span>
                </label>
              ))}
            </fieldset>
            <label className="mt-jitter">
              <span className="mt-jitter-l">
                {t('method.bench.jitter', { defaultValue: 'Shift every spike by up to' })}
              </span>
              {/* ui-handrolled-ok: a range input on the stage; the kit's slider takes the site tokens, which the page does not use */}
              <input
                type="range"
                min={0}
                max={5}
                step={0.1}
                value={jitter}
                onChange={(e) => setJitter(Number(e.target.value))}
                aria-valuetext={`${jitter.toFixed(1)} ms`}
              />
              <output className="mt-jitter-v">{jitter.toFixed(1)} ms</output>
            </label>
          </div>

          <div className="mt-rasters">
            <Strip label={t('method.bench.ref', { defaultValue: 'Reference, seed 2000' })} ink={refPath} />
            <Strip label={kindLabel[kind]} ink={candPath} miss={missPath} />
            <p className="mt-axis" aria-hidden="true">
              <span>0</span>
              <span>{t('method.bench.axis', { defaultValue: 'time, ms' })}</span>
              <span>300</span>
            </p>
            <p className="mt-key">
              <span className="mt-key-sw" aria-hidden="true" />
              {t('method.bench.key-2', { defaultValue: 'Dashed ticks are spikes with no partner in the reference.' })}
            </p>
          </div>
        </div>

        <ul className="ai-tiles mt-verdicts" aria-live="polite">
          {verdicts.map((row) => (
            <Tile
              key={row.id}
              as="li"
              span={4}
              className={`mt-verdict${row.ok === undefined ? '' : row.ok ? ' is-ok' : ' is-no'}`}
            >
              <span className="mt-v-glyph" aria-hidden="true">
                {row.ok === undefined ? '·' : row.ok ? '=' : '≠'}
              </span>
              <span className="mt-v-name">{row.name}</span>
              <span className="mt-v-word">{row.ok === undefined ? '…' : row.ok ? same : differs}</span>
              <span className="mt-v-note">
                {row.note || t('method.bench.running', { defaultValue: 'Running the simulations in your browser' })}
              </span>
            </Tile>
          ))}
        </ul>
      </Band>

      <Band ground="paper" width="wide" className="mt-levels" labelledBy="levels-h">
        <SectionHead
          id="levels-h"
          eyebrow={t('method.levels.eyebrow', { defaultValue: 'Agreement' })}
          title={t('method.levels.title', { defaultValue: 'Three kinds of agreement' })}
          lede={t('method.levels.lede', {
            defaultValue: 'Only one of them is usually achievable for a spiking network, and it is the least intuitive.',
          })}
        />
        <ol className="ai-tiles">
          {levels.map((l, i) => (
            <Tile
              key={l.id}
              as="li"
              span={4}
              tone={l.id === 'stats' ? 'stage' : undefined}
              eyebrow={two(i)}
              title={l.title}
              body={<p>{l.body}</p>}
            />
          ))}
        </ol>
      </Band>

      <Band ground="sheet" width="wide" className="mt-stats" labelledBy="stats-h">
        <SectionHead
          id="stats-h"
          eyebrow={t('method.stats.eyebrow', { defaultValue: 'Measures' })}
          title={t('method.stats.title', { defaultValue: 'The statistics' })}
        />
        <ol className="ai-tiles">
          {stats.map((s, i) => (
            <Tile key={s.k} as="li" span={i < 3 ? 4 : 6} eyebrow={two(i)} title={s.k} body={<p>{s.v}</p>} />
          ))}
        </ol>
      </Band>

      <Band ground="paper" width="text" className="mt-sep" labelledBy="sep-h">
        <SectionHead
          id="sep-h"
          eyebrow={t('method.sep.eyebrow', { defaultValue: 'Order of checks' })}
          title={t('method.sep.title', { defaultValue: 'Numerical error, then model error' })}
        />
        <Fill>
          {t('method.sep.lede', {
            defaultValue:
              'A disagreement with a reference has two possible sources and they must be separated. First show that the numerics converge: halve the step and the answer should not move beyond tolerance. Only then is a remaining difference about the model.',
          })}
        </Fill>
        <p className="mt-more" data-rise="">
          <Link
            to="/adaptive-intelligence/simulations/$simulation"
            params={{ simulation: 'hh-dt-study' }}
            className="ai-more"
          >
            {t('method.sep.link', { defaultValue: 'See a step-size study computed from the equations' })}
            <Chevron />
          </Link>
        </p>
      </Band>

      <Band ground="screen" width="wide" className="mt-fail" labelledBy="fail-h">
        <SectionHead
          id="fail-h"
          eyebrow={t('method.fail.eyebrow', { defaultValue: 'What goes wrong' })}
          title={t('method.fail.title', { defaultValue: 'Failure modes we look for' })}
        />
        <ol className="mt-fails">
          {failures.map((f, i) => (
            <li key={f} className="mt-fails-item" data-rise="">
              <span className="mt-n" aria-hidden="true">
                {two(i)}
              </span>
              <p>{f}</p>
            </li>
          ))}
        </ol>
      </Band>

      <Band ground="sheet" width="base" className="mt-close" labelledBy="mt-close-h">
        <Cta
          id="mt-close-h"
          title={t('method.close.line', { defaultValue: 'Agreement is a claim with a tolerance and a record.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/ledger" className="ai-btn">
                {t('method.close.ledger', { defaultValue: 'See the record' })}
              </Link>
              <Link to="/adaptive-intelligence/open-problems" className="ai-more">
                {t('method.close.open', { defaultValue: 'What nobody knows yet' })}
                <Chevron />
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
