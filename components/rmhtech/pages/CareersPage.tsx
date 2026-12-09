/**
 * Careers: the department drawn as one neuron. The arbor is grown once from a seeded branching rule (arbor.ts) and its
 * six terminals carry the four founding roles and two notes on how we work. Choosing a terminal (focus, hover, click or
 * a link to its address) opens its text beside the neuron. Without script the first role is open and every terminal is
 * a link to its own text; applying is by email, as before.
 */
import { useMemo, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { SpikeRule } from '../SpikeRule';
import { CAREERS_EMAIL } from '../shared';
import { growArbor } from '@/lib/adaptive-intelligence/arbor';
import './careers.css';

const APPLY = (role: string) =>
  `mailto:${CAREERS_EMAIL}?subject=${encodeURIComponent(`Careers — Adaptive Intelligence — ${role}`)}`;
const HIRING = `mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`;

const VB = { w: 800, h: 660 };
const SOMA = { x: 104, y: 300, r: 36 };
const TIP_X = 500;
const TIPS = [0, 1, 2, 3, 4, 5].map((i) => [TIP_X, 70 + i * 104] as const);

type TermId = 'ledger' | 'numerics' | 'modeller' | 'neuromorphic' | 'hire' | 'work';

export default function CareersPage() {
  const { t } = useTranslation('c-rmhtech');
  const [active, setActive] = useState<TermId>('ledger');
  const arbor = useMemo(() => growArbor(88, SOMA, TIPS), []);

  const roles = [
    {
      id: 'ledger' as const,
      title: t('careers.role.ledger.title', { defaultValue: 'Founding engineer, Ledger and runtime' }),
      work: t('careers.role.ledger.work', {
        defaultValue:
          'Content-addressed storage, the hash-chained record of every run, and the engine that re-executes it and compares outputs.',
      }),
      bring: t('careers.role.ledger.bring', {
        defaultValue:
          'Systems programming, storage that has survived production, and strong opinions about reproducible builds.',
      }),
    },
    {
      id: 'numerics' as const,
      title: t('careers.role.numerics.title', { defaultValue: 'Numerics and HPC engineer' }),
      work: t('careers.role.numerics.work', {
        defaultValue:
          'Integrators, event-driven schemes, parallel spike exchange and the memory layout that decides how big a network fits on a node.',
      }),
      bring: t('careers.role.numerics.bring', {
        defaultValue:
          'You have profiled a simulator on a cluster and can explain why a run was slow in terms of bandwidth, not guesswork.',
      }),
    },
    {
      id: 'modeller' as const,
      title: t('careers.role.modeller.title', { defaultValue: 'Computational neuroscientist' }),
      work: t('careers.role.modeller.work', {
        defaultValue:
          'The reference models, the validation statistics and the benchmarks the Emulator is scored against.',
      }),
      bring: t('careers.role.modeller.bring', {
        defaultValue:
          'Published network or single-cell models you would defend in review, and the habit of asking what a result would look like if it were wrong.',
      }),
    },
    {
      id: 'neuromorphic' as const,
      title: t('careers.role.neuromorphic.title', { defaultValue: 'Neuromorphic software engineer' }),
      work: t('careers.role.neuromorphic.work', {
        defaultValue:
          'Quantisation, partitioning and the toolchain that takes a validated network onto a chip and measures what changed.',
      }),
      bring: t('careers.role.neuromorphic.bring', {
        defaultValue:
          'Experience with spiking hardware or its toolchains, and care about the difference between a measured number and a datasheet number.',
      }),
    },
  ];
  const hireTitle = t('careers.hire.title', { defaultValue: 'How we hire' });
  const workTitle = t('careers.work.title', { defaultValue: 'How we work' });
  const hire = [
    t('careers.hire.1', {
      defaultValue: 'Write to us with something you built and what you would do differently now.',
    }),
    t('careers.hire.2', { defaultValue: 'A conversation about it.' }),
    t('careers.hire.3', {
      defaultValue: 'A work sample on a real problem from our backlog, sized to take an afternoon.',
    }),
    t('careers.hire.4', { defaultValue: 'Meet the team, then a decision.' }),
  ];
  const work = [
    t('careers.work.1', {
      defaultValue: 'We run our own simulations through the Ledger before we ask anyone else to.',
    }),
    t('careers.work.2', { defaultValue: 'Decisions are written down with their reasons, like everything else here.' }),
    t('careers.work.3', {
      defaultValue: 'Scientists and engineers sit on the same team and review each other’s work.',
    }),
  ];
  const terms: { id: TermId; label: string; kind: string }[] = [
    ...roles.map((r) => ({ id: r.id, label: r.title, kind: t('careers.kind.role', { defaultValue: 'Role' }) })),
    { id: 'hire', label: hireTitle, kind: t('careers.kind.note', { defaultValue: 'Note' }) },
    { id: 'work', label: workTitle, kind: t('careers.kind.note', { defaultValue: 'Note' }) },
  ];

  const open = (id: TermId) => setActive(id);

  return (
    <AiPage id="careers" ground="paper" className="cr">
      <div className="cr-stage">
        <div className="cr-left">
          <header className="cr-head">
            <p className="cr-kicker">{t('careers.kicker', { defaultValue: 'Six places to join' })}</p>
            <h1 className="cr-title">{t('careers.hero.title', { defaultValue: 'Careers' })}</h1>
            <SpikeRule />
            <p className="cr-lede">
              {t('careers.hero.line', {
                defaultValue:
                  'We are hiring founding engineers and scientists to build the simulator, the record and the validation behind a brain on a computer.',
              })}
            </p>
            <p className="cr-cta-wrap">
              <a className="ai-btn" href={HIRING}>
                {t('were-hiring', { defaultValue: "We're hiring" })}
              </a>
            </p>
          </header>

          <div className="cr-details" aria-live="polite">
            {roles.map((r) => (
              <article
                key={r.id}
                id={`cr-${r.id}`}
                className="cr-detail"
                data-active={active === r.id ? '' : undefined}
              >
                <p className="cr-detail-kind">{t('careers.kind.role', { defaultValue: 'Role' })}</p>
                <h2>{r.title}</h2>
                <dl>
                  <div>
                    <dt>{t('careers.role.work', { defaultValue: 'The work' })}</dt>
                    <dd>{r.work}</dd>
                  </div>
                  <div>
                    <dt>{t('careers.role.bring', { defaultValue: 'You bring' })}</dt>
                    <dd>{r.bring}</dd>
                  </div>
                </dl>
                <a className="cr-apply" href={APPLY(r.title)}>
                  {t('careers.role.apply', { defaultValue: 'Write to us about this role' })}
                </a>
              </article>
            ))}
            <article
              id="cr-hire"
              className="cr-detail"
              data-active={active === 'hire' ? '' : undefined}
            >
              <p className="cr-detail-kind">{t('careers.kind.note', { defaultValue: 'Note' })}</p>
              <h2>{hireTitle}</h2>
              <ol className="cr-steps">
                {hire.map((h) => (
                  <li key={h}>{h}</li>
                ))}
              </ol>
            </article>
            <article id="cr-work" className="cr-detail" data-active={active === 'work' ? '' : undefined}>
              <p className="cr-detail-kind">{t('careers.kind.note', { defaultValue: 'Note' })}</p>
              <h2>{workTitle}</h2>
              <ul className="cr-steps cr-steps--dots">
                {work.map((w) => (
                  <li key={w}>{w}</li>
                ))}
              </ul>
            </article>
          </div>
        </div>

        <div className="cr-right">
          <div className="cr-arbor" data-active={active}>
            <svg viewBox={`0 0 ${VB.w} ${VB.h}`} aria-hidden="true" focusable="false">
              <g className="cr-axon">
                <path d={`M${SOMA.x} ${SOMA.y + SOMA.r - 4}V${VB.h - 26}`} className="cr-axon-line" />
                {[0, 1, 2, 3, 4].map((k) => (
                  <rect
                    key={k}
                    x={SOMA.x - 7}
                    y={SOMA.y + SOMA.r + 22 + k * 52}
                    width="14"
                    height="34"
                    className="cr-myelin"
                  />
                ))}
                <path d={`M${SOMA.x - 10} ${VB.h - 30}L${SOMA.x} ${VB.h - 12}L${SOMA.x + 10} ${VB.h - 30}`} className="cr-axon-end" />
              </g>
              <g className="cr-tree">
                {arbor.paths.map((p, i) => (
                  <path
                    key={i}
                    d={p.d}
                    pathLength={1}
                    className={p.twig ? 'cr-twig' : 'cr-edge'}
                    style={{ strokeWidth: p.w, ['--d' as string]: p.depth } as CSSProperties}
                  />
                ))}
              </g>
              <path d={arbor.soma} className="cr-soma" />
              {terms.map((term, i) => {
                const [x, y] = arbor.tips[i]!;
                const on = active === term.id;
                return (
                  <g key={term.id} className={`cr-bulb${on ? ' is-on' : ''}`}>
                    {on ? <circle cx={x} cy={y} r="27" className="cr-ring" /> : null}
                    <circle cx={x} cy={y} r="18" className="cr-dot" />
                    <text x={x} y={y + 5.5} textAnchor="middle" className="cr-n">
                      {i + 1}
                    </text>
                  </g>
                );
              })}
            </svg>
            <ol className="cr-terms">
              {terms.map((term, i) => {
                const y = arbor.tips[i]![1];
                return (
                  <li
                    key={term.id}
                    style={{ ['--ty' as string]: `${(y / VB.h) * 100}%` } as CSSProperties}
                    className={active === term.id ? 'is-on' : undefined}
                  >
                    <a
                      href={`#cr-${term.id}`}
                      aria-current={active === term.id ? 'true' : undefined}
                      onFocus={() => open(term.id)}
                      onMouseEnter={() => open(term.id)}
                      onClick={(e) => {
                        e.preventDefault();
                        open(term.id);
                      }}
                    >
                      <span className="cr-term-n" aria-hidden="true">
                        {i + 1}
                      </span>
                      <span className="cr-term-l">
                        <span className="cr-term-k">{term.kind}</span>
                        <span dir="auto">{term.label}</span>
                      </span>
                    </a>
                  </li>
                );
              })}
            </ol>
          </div>
          <footer className="cr-foot">
            <p className="cr-foot-line">{t('careers.close.line', { defaultValue: 'Help build a brain you can check.' })}</p>
            <p className="cr-foot-note">{t('hiring-note', { defaultValue: 'Hiring founding engineers.' })}</p>
            <p className="cr-foot-links">
              <a className="cr-mail" href={HIRING}>
                {CAREERS_EMAIL}
              </a>
              <Link to="/adaptive-intelligence/method" className="cr-link">
                {t('careers.close.method', { defaultValue: 'Read how we validate' })}
              </Link>
            </p>
          </footer>
        </div>
      </div>
    </AiPage>
  );
}
