/**
 * The models index, composed from the page kit (kit.tsx) as a product page: a launch line on the stage, then the rack,
 * five rounded channels on the same stage, each drawing the model's own output computed from its equations (a leaky
 * integrate-and-fire neuron, an Izhikevich neuron, the Hodgkin-Huxley axon, a soma with a dendrite, a population rate)
 * on a graticule with its own scale, beside what a step costs. The sort control re-orders the rack with a 300ms FLIP.
 * Each channel is one link to the model's datasheet. Then the one sentence on how a model is chosen, as a Fill, and the
 * close.
 *
 * Still path: nothing is armed, so every trace is drawn in full; the sort re-orders without animation; the Fill is ink.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Fill, Hero, SectionHead } from '../kit';
import { DIV, SCOPE_H, SCOPE_W, buildChannels, scopePath } from '../rack';
import type { Channel } from '../rack';
import { prefersReducedMotion } from '../motion/prefers';
import { motionStill } from '@/lib/appearance/prefs';
import { useModels } from '../models';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import './models.css';

type Order = 'catalogue' | 'cheap' | 'detail';

function Graticule() {
  const lines: React.ReactNode[] = [];
  for (let i = 0; i <= 10; i++) lines.push(<line key={`v${i}`} x1={i * DIV} x2={i * DIV} y1={0} y2={SCOPE_H} />);
  for (let j = 0; j <= 4; j++) lines.push(<line key={`h${j}`} x1={0} x2={SCOPE_W} y1={j * DIV} y2={j * DIV} />);
  // Subdivisions: five ticks per division along the centre axes, as on a bench scope.
  const ticks: React.ReactNode[] = [];
  for (let i = 0; i < 50; i++) {
    if (i % 5 === 0) continue;
    ticks.push(<line key={`tx${i}`} x1={i * (DIV / 5)} x2={i * (DIV / 5)} y1={SCOPE_H / 2 - 3} y2={SCOPE_H / 2 + 3} />);
  }
  for (let j = 0; j < 20; j++) {
    if (j % 5 === 0) continue;
    ticks.push(<line key={`ty${j}`} x1={SCOPE_W / 2 - 3} x2={SCOPE_W / 2 + 3} y1={j * (DIV / 5)} y2={j * (DIV / 5)} />);
  }
  return (
    <g aria-hidden="true">
      <g className="ai-grat">{lines}</g>
      <g className="ai-grat ai-grat--fine">{ticks}</g>
    </g>
  );
}

function Scope({ ch, index, label }: { ch: Channel; index: number; label: string }) {
  const perDiv = (ch.hi - ch.lo) / 4;
  const msDiv = ch.window / 10;
  return (
    <svg
      className="ai-scope"
      viewBox={`0 0 ${SCOPE_W} ${SCOPE_H + 22}`}
      role="img"
      aria-label={label}
      style={{ '--i': index } as React.CSSProperties}
    >
      <rect className="ai-scope-screen" x={0} y={0} width={SCOPE_W} height={SCOPE_H} rx={10} />
      <Graticule />
      {ch.spikes
        .filter((s) => s <= ch.window)
        .map((s) => (
          <line
            key={s}
            className="ai-scope-spike"
            x1={(s / ch.window) * SCOPE_W}
            x2={(s / ch.window) * SCOPE_W}
            y1={0}
            y2={14}
          />
        ))}
      {ch.lines.map((l, i) => (
        <path
          key={i}
          className={l.role === 'main' ? 'ai-trace' : 'ai-trace ai-trace--aux'}
          pathLength={1}
          d={scopePath(l.x, l.y, ch.lo, ch.hi, ch.window)}
        />
      ))}
      <text className="ai-scope-read" x={0} y={SCOPE_H + 17}>
        {`${Number(perDiv.toFixed(1))} ${ch.unit}/div · ${Number(msDiv.toFixed(1))} ms/div`}
      </text>
    </svg>
  );
}

export default function ModelsPage() {
  const { t } = useTranslation('c-rmhtech');
  const models = useModels();
  const channels = useMemo(() => buildChannels(), []);
  const [order, setOrder] = useState<Order>('catalogue');
  const [note, setNote] = useState('');
  const items = useRef(new Map<ModelId, HTMLLIElement>());
  const before = useRef<Map<ModelId, number> | null>(null);

  const detailLabel = t('models.detail', { defaultValue: 'Detail per cell' });

  const rows = useMemo(() => {
    const list = models.map((m) => ({ m, ch: channels.find((c) => c.id === m.id)! }));
    if (order === 'cheap') list.sort((a, b) => a.ch.flop - b.ch.flop);
    if (order === 'detail') list.sort((a, b) => b.ch.detail - a.ch.detail);
    return list;
  }, [models, channels, order]);

  const choose = (next: Order, text: string) => {
    before.current = new Map(Array.from(items.current, ([id, el]) => [id, el.getBoundingClientRect().top]));
    setOrder(next);
    setNote(text);
  };

  // FLIP: each channel slides from where it was to where it is now, 300ms. Nothing moves under reduced motion.
  useLayoutEffect(() => {
    const was = before.current;
    before.current = null;
    if (!was || prefersReducedMotion() || motionStill()) return;
    items.current.forEach((el, id) => {
      const dy = (was.get(id) ?? 0) - el.getBoundingClientRect().top;
      if (dy) el.animate([{ transform: `translateY(${dy}px)` }, { transform: 'none' }], { duration: 300, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' });
    });
  }, [order]);

  useEffect(() => {
    if (!note) return;
    const id = window.setTimeout(() => setNote(''), 4000);
    return () => window.clearTimeout(id);
  }, [note]);

  const opts: { id: Order; label: string; say: string }[] = [
    {
      id: 'catalogue',
      label: t('models.sort.catalogue', { defaultValue: 'Catalogue' }),
      say: t('models.sort.say.catalogue', { defaultValue: 'Rack in catalogue order.' }),
    },
    {
      id: 'cheap',
      label: t('models.sort.cheap', { defaultValue: 'Cheapest per cell' }),
      say: t('models.sort.say.cheap', { defaultValue: 'Rack ordered by cost per step, cheapest first.' }),
    },
    {
      id: 'detail',
      label: t('models.sort.detail', { defaultValue: 'Most detailed' }),
      say: t('models.sort.say.detail', { defaultValue: 'Rack ordered by detail per cell, most detailed first.' }),
    },
  ];

  return (
    <AiPage id="models" ground="screen">
      <Band ground="screen" width="wide" className="ai-models-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('models.eyebrow', { defaultValue: 'Neuron models' })}
          title={t('models.hero.title-2', { defaultValue: 'Five models.' })}
          turn={t('models.hero.turn', { defaultValue: 'Each one runs on this page.' })}
          lede={t('models.hero.line', {
            defaultValue:
              'Five ways to turn a neuron, or a population, into equations. Each page gives the equations, the assumptions underneath them and what a step costs.',
          })}
        />
      </Band>

      <Band ground="screen" width="wide" className="ai-models-rack" labelledBy="rack-h" tight>
        <SectionHead
          id="rack-h"
          eyebrow={t('models.rack.eyebrow', { defaultValue: 'The rack' })}
          title={t('models.rack.title', { defaultValue: 'Every trace is a real run' })}
          lede={t('models.rack.how', {
            defaultValue:
              'Each trace below is one run of the model itself, drawn as it is computed. Every channel states its own scale.',
          })}
        />

        <fieldset className="ai-sort" data-rise="">
          <legend>{t('models.sort.label', { defaultValue: 'Order the rack' })}</legend>
          <div className="ai-sort-opts">
            {opts.map((o) => (
              <label key={o.id} className="ai-sort-opt" data-on={order === o.id ? '' : undefined}>
                {/* ui-handrolled-ok: a radio in the page's own palette; the kit's Radio takes the site tokens, which the page does not use */}
                <input type="radio" name="ai-order" value={o.id} checked={order === o.id} onChange={() => choose(o.id, o.say)} />
                <span className="ai-sort-mark" aria-hidden="true" />
                {o.label}
              </label>
            ))}
          </div>
        </fieldset>
        <p className="ai-sr" role="status" aria-live="polite">
          {note}
        </p>

        <ol className="ai-rack">
          {rows.map(({ m, ch }, i) => (
            <li
              key={m.id}
              ref={(el) => {
                if (el) items.current.set(m.id, el);
                else items.current.delete(m.id);
              }}
              className="ai-rack-item"
              data-rise=""
            >
              <Link
                to="/adaptive-intelligence/models/$model"
                params={{ model: m.id }}
                className="ai-ch"
                aria-label={t('models.ch.open', { defaultValue: '{{name}}: open the datasheet', name: m.name })}
              >
                <div className="ai-ch-id">
                  <p className="ai-ch-no">
                    {t('models.ch.channel-2', { defaultValue: 'Channel {{n}}', n: i + 1 })}
                    <span className="ai-ch-plate">{m.part}</span>
                  </p>
                  <h2 className="ai-ch-name">{m.name}</h2>
                  <p className="ai-ch-tag">{m.tagline}</p>
                  <p className="ai-ch-more">{m.summary}</p>
                </div>
                <div className="ai-ch-scope">
                  <Scope
                    ch={ch}
                    index={i}
                    label={t('models.scope.alt', {
                      defaultValue: 'A run of the {{name}} model on an oscilloscope graticule.',
                      name: m.name,
                    })}
                  />
                </div>
                <dl className="ai-ch-read">
                  <div>
                    <dt>{m.cost[0]?.label}</dt>
                    <dd>{m.cost[0]?.value}</dd>
                  </div>
                  <div>
                    <dt>{m.cost[1]?.label}</dt>
                    <dd>{m.cost[1]?.value}</dd>
                  </div>
                  <div>
                    <dt>{detailLabel}</dt>
                    <dd>
                      <span className="ai-detail" aria-hidden="true">
                        {[0, 1, 2, 3, 4].map((n) => (
                          <i key={n} data-on={n < Math.max(ch.detail, ch.detail === 0 ? 0 : 1) ? '' : undefined} />
                        ))}
                      </span>
                      <span className="ai-detail-n">
                        {t('models.detail.n', { defaultValue: '{{n}} of 5', n: ch.detail })}
                      </span>
                    </dd>
                  </div>
                </dl>
                <span className="ai-more ai-ch-go" aria-hidden="true">
                  {t('models.ch.more', { defaultValue: 'Read the datasheet' })}
                  <Chevron />
                </span>
              </Link>
            </li>
          ))}
        </ol>
      </Band>

      <Band ground="paper" width="text" className="ai-models-choose" labelledBy="choose-h">
        <SectionHead
          id="choose-h"
          eyebrow={t('models.choose.eyebrow', { defaultValue: 'Choosing one' })}
          title={t('models.choose.title', { defaultValue: 'How the Emulator chooses' })}
        />
        <Fill>
          {t('models.list.lede', {
            defaultValue:
              'No model is best. The Emulator picks the cheapest one that can answer the question, and says what it gave up to get there.',
          })}
        </Fill>
      </Band>

      <Band ground="sheet" width="base" className="ai-models-close" labelledBy="models-close-h">
        <Cta
          id="models-close-h"
          title={t('models.close.line', { defaultValue: 'A model is a claim about what can be ignored.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/simulations" className="ai-btn">
                {t('models.close.sims', { defaultValue: 'See them run' })}
              </Link>
              <Link to="/adaptive-intelligence/compute" className="ai-btn ai-btn--ghost">
                {t('models.close.compute', { defaultValue: 'Price one' })}
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
