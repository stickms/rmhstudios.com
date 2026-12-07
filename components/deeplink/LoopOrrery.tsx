/**
 * The research loop as an orrery: five stages on a gilt orbit around a rosette sun, and a brass arm that sweeps from
 * one to the next. With `pinned`, the section holds while the scroll turns the arm and the stage plates change (GSAP
 * pin + scrub); without it, or under reduced motion or before hydration, the stages are an ordinary list beside a
 * still orrery.
 */
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import type { LoopStage } from './data/loop';
import { Rosette, roman } from './ornament';
import { useGsapScope } from './motion/useGsapScope';

const f = (n: number) => Number(n.toFixed(2));

function Orrery({ stages }: { stages: LoopStage[] }) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');
  const n = stages.length;
  const c = 300;
  const r = 220;
  const pos = stages.map((_, i) => {
    const a = (i / n) * Math.PI * 2 - Math.PI / 2;
    return { x: f(c + r * Math.cos(a)), y: f(c + r * Math.sin(a)), a };
  });
  return (
    <svg className="dl-orrery" viewBox="0 0 600 600" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id={`${uid}-g`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f6e3a1" />
          <stop offset="0.5" stopColor="#a8842f" />
          <stop offset="1" stopColor="#e9cf7d" />
        </linearGradient>
      </defs>
      <g fill="none" stroke={`url(#${uid}-g)`}>
        <circle data-draw cx={c} cy={c} r={r + 40} strokeWidth="1" strokeDasharray="1 7" />
        <circle data-draw cx={c} cy={c} r={r} strokeWidth="2.5" />
        <circle data-draw cx={c} cy={c} r={r - 14} strokeWidth="0.8" />
        <circle data-draw cx={c} cy={c} r="110" strokeWidth="1.2" />
        <ellipse data-draw cx={c} cy={c} rx="168" ry="70" strokeWidth="0.8" transform={`rotate(-24 ${c} ${c})`} />
      </g>
      <g className="dl-orrery-arm" style={{ transformOrigin: `${c}px ${c}px` }}>
        <path d={`M${c} ${c}L${c - 5} ${c - 40}L${c} ${c - r + 22}L${c + 5} ${c - 40}Z`} fill={`url(#${uid}-g)`} />
      </g>
      <svg x={c - 60} y={c - 60} width="120" height="120" overflow="visible">
        <Rosette className="dl-orrery-sun" />
      </svg>
      {pos.map((p, i) => (
        <g key={stages[i]!.id} className="dl-orrery-body" data-stage={i}>
          <circle cx={p.x} cy={p.y} r="26" fill="var(--dl-lapis-1)" stroke={`url(#${uid}-g)`} strokeWidth="2" />
          <circle className="dl-orrery-core" cx={p.x} cy={p.y} r="12" />
          <text x={p.x} y={f(p.y + (Math.sin(p.a) >= -0.2 ? 52 : -40))} textAnchor="middle" className="dl-orrery-label">
            {roman(i + 1)} · {stages[i]!.name}
          </text>
        </g>
      ))}
    </svg>
  );
}

export function LoopOrrery({ stages, pinned = false }: { stages: LoopStage[]; pinned?: boolean }) {
  const { t } = useTranslation('c-deeplink');
  const n = stages.length;
  const scope = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const section = scope.current;
    if (!pinned || reduced || !section) return;
    const stage = section.querySelector<HTMLElement>('.dl-loop-stage');
    const arm = section.querySelector<SVGGElement>('.dl-orrery-arm');
    const items = gsap.utils.toArray<HTMLElement>('.dl-loop-item', section);
    const bodies = gsap.utils.toArray<SVGGElement>('.dl-orrery-body', section);
    if (!stage) return;
    section.classList.add('is-armed');
    let active = -1;
    const proxy = { p: 0 };
    const apply = () => {
      const x = proxy.p * (n - 1);
      if (arm) gsap.set(arm, { rotation: (x / n) * 360, svgOrigin: '300 300' });
      items.forEach((el, i) => {
        const o = Math.max(0, 1 - Math.abs(x - i) * 2.2);
        el.style.opacity = String(o);
        el.style.transform = `translateY(${(i - x) * 30}px)`;
        el.style.visibility = o > 0.02 ? 'visible' : 'hidden';
      });
      const now = Math.round(x);
      if (now !== active) {
        active = now;
        bodies.forEach((b, i) => b.toggleAttribute('data-active', i === active));
      }
    };
    gsap.to(proxy, {
      p: 1,
      ease: 'none',
      onUpdate: apply,
      scrollTrigger: {
        trigger: section,
        pin: stage,
        start: 'top top',
        end: () => `+=${window.innerHeight * (n - 1) * 0.8}`,
        scrub: 0.6,
        anticipatePin: 1,
        invalidateOnRefresh: true,
      },
    });
    apply();
    return () => {
      section.classList.remove('is-armed');
      items.forEach((el) => {
        el.style.opacity = '';
        el.style.transform = '';
        el.style.visibility = '';
      });
    };
  });

  return (
    <section ref={scope} className={`dl-loop${pinned ? ' dl-loop-pinned' : ''}`} aria-labelledby="dl-loop-title">
      <div className="dl-loop-stage">
        <div className="dl-loop-instrument">
          <Orrery stages={stages} />
        </div>
        <div className="dl-loop-copy">
          <h2 id="dl-loop-title" className="dl-loop-title">
            {t('loop.title', { defaultValue: 'The loop, in five movements' })}
          </h2>
          <ol className="dl-loop-list">
            {stages.map((s, i) => (
              <li key={s.id} className="dl-loop-item">
                <p className="dl-sc dl-loop-num">
                  {t('loop.movement', { defaultValue: 'Movement {{n}}', n: roman(i + 1) })}
                </p>
                <h3 className="dl-loop-name">{s.name}</h3>
                <p className="dl-loop-line">{s.line}</p>
                <p>{s.detail}</p>
                <p className="dl-loop-human">
                  <span className="dl-sc">{t('loop.human-label', { defaultValue: 'Human in the loop' })}</span> {s.human}
                </p>
              </li>
            ))}
          </ol>
        </div>
      </div>
    </section>
  );
}
