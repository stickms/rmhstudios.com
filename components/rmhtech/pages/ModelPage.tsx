/**
 * One neuron model as a datasheet, composed from the page kit (kit.tsx) as a product page. The launch line names the
 * model by its part number and name with the tagline in the second tone; a floating local bar, numbered 01 to 05, tracks
 * the chapter in view (the way a product page keeps Overview and Tech Specs at hand). Then five numbered chapters, each
 * on its own band: the equations in MathML, numbered as a datasheet numbers them, beside the schematic; the live
 * Characteristics on the stage, whose curves are recomputed from the model's own integrator as the input slider moves;
 * the assumptions and where the model breaks as two tiles; what it costs as tiles; the sources. It closes on the
 * neighbouring models as ruled rows and the calculator.
 *
 * Still path: nothing moves. The local bar still tracks the page (that is state, not motion), and the panel is the same
 * panel.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Cta, Hero, RowInner, Rows, Tile } from '../kit';
import { Equations } from '../Equations';
import { Characteristics } from '../Characteristics';
import { CableTree, Schematic } from '../Schematic';
import { RefList } from '../Refs';
import { useModels } from '../models';
import { MODEL_IDS } from '@/lib/adaptive-intelligence/models';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import './datasheet.css';

const SECTIONS = ['eq', 'char', 'assume', 'cost', 'refs'] as const;
type Section = (typeof SECTIONS)[number];

/** A chapter head in the kit's chapter type: the number, then the title and its second tone on hairline rules. */
function DsHead({ n, id, title, turn }: { n: string; id: string; title: ReactNode; turn?: ReactNode }) {
  return (
    <div className="ai-ds-chapter" data-rise="">
      <p className="ai-chapter-n" aria-hidden="true">
        {n}
      </p>
      <h2 id={id} className="ai-chapter-title">
        <span className="ai-chapter-line">{title}</span>
        {turn ? (
          <>
            {' '}
            <span className="ai-chapter-line" data-turn="">
              {turn}
            </span>
          </>
        ) : null}
      </h2>
    </div>
  );
}

export default function ModelPage({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  const models = useModels();
  const m = models.find((x) => x.id === id)!;
  const idx = MODEL_IDS.indexOf(id);
  const prev = idx > 0 ? models[idx - 1]! : null;
  const next = idx < models.length - 1 ? models[idx + 1]! : null;
  const root = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState<Section>('eq');
  const [comp, setComp] = useState(0);

  const names: Record<Section, string> = {
    eq: t('model.eq.title', { defaultValue: 'The equations' }),
    char: t('model.char.title', { defaultValue: 'Characteristics' }),
    assume: t('model.assume.title', { defaultValue: 'Assumptions' }),
    cost: t('model.cost.title', { defaultValue: 'What it costs' }),
    refs: t('model.refs.title', { defaultValue: 'Sources' }),
  };

  // Scrollspy: the chapter whose top has passed the upper third of the viewport; for the cable page the paragraph in
  // view picks the compartment the tree beside it lights.
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          const sec = (e.target as HTMLElement).dataset.sec as Section | undefined;
          if (sec) setActive(sec);
          const c = (e.target as HTMLElement).dataset.comp;
          if (c !== undefined) setComp(Number(c));
        }
      },
      { rootMargin: '-25% 0px -65% 0px' },
    );
    el.querySelectorAll('[data-sec], [data-comp]').forEach((n) => io.observe(n));
    return () => io.disconnect();
  }, [id]);

  const costSpan = m.cost.length % 3 === 0 ? 4 : m.cost.length % 2 === 0 ? 6 : 4;

  return (
    <AiPage id="model" ground="paper">
      <div ref={root} className="ai-ds">
        <Band ground="paper" width="wide" className="ai-ds-open" labelledBy="ai-h1">
          <Hero
            align="start"
            eyebrow={<span className="ai-ds-part">{m.part}</span>}
            title={m.name}
            turn={m.tagline}
            lede={m.summary}
            actions={
              <>
                <Link to="/adaptive-intelligence/compute" className="ai-btn">
                  {t('model.close.compute', { defaultValue: 'Open the calculator' })}
                </Link>
                <Link to="/adaptive-intelligence/models" className="ai-btn ai-btn--ghost ai-ds-back">
                  {t('model.back', { defaultValue: 'All models' })}
                </Link>
              </>
            }
          />
        </Band>

        <div className="ai-ds-body">
          <nav className="ai-ds-index" aria-label={t('model.index', { defaultValue: 'On this datasheet' })}>
            <ol>
              {SECTIONS.map((s, i) => (
                <li key={s}>
                  <a href={`#ds-${s}`} aria-current={active === s ? 'location' : undefined}>
                    <span className="ai-ds-index-n" aria-hidden="true">
                      {String(i + 1).padStart(2, '0')}
                    </span>{' '}
                    {names[s]}
                  </a>
                </li>
              ))}
            </ol>
          </nav>

          {/* 01 the equations */}
          <Band ground="sheet" width="wide" id="ds-eq" labelledBy="ds-eq-h" className="ai-ds-sec">
            <div data-sec="eq">
              <div className="ai-ds-split">
                <DsHead
                  n="01"
                  id="ds-eq-h"
                  title={names.eq}
                  turn={t('model.eq.turn', { defaultValue: 'What the model says.' })}
                />
                <figure className="ai-ds-sch" data-rise="">
                  <Schematic id={id} />
                </figure>
              </div>
              <div className="ai-eqs" data-rise="">
                <Equations id={id} />
              </div>
              <div className="ai-ds-reading" data-tree={id === 'multicompartment' ? '' : undefined}>
                <ol className="ai-reading">
                  {m.reading.map((r, i) => (
                    <li key={r} data-comp={id === 'multicompartment' ? i * 2 : undefined} data-rise="">
                      <span className="ai-reading-n" aria-hidden="true">
                        ({i + 1})
                      </span>
                      <span>{r}</span>
                    </li>
                  ))}
                </ol>
                {id === 'multicompartment' ? (
                  <div className="ai-ds-tree">
                    <CableTree active={comp} />
                  </div>
                ) : null}
              </div>
            </div>
          </Band>

          {/* 02 the characteristics, live, on the stage */}
          <Band ground="screen" width="wide" id="ds-char" labelledBy="ds-char-h" className="ai-ds-sec">
            <div data-sec="char">
              <div className="ai-ds-split">
                <DsHead
                  n="02"
                  id="ds-char-h"
                  title={names.char}
                  turn={t('model.char.turn', { defaultValue: 'Computed from the equations.' })}
                />
                <p className="ai-ds-note" data-rise="">
                  {t('model.char.how', {
                    defaultValue:
                      'Move the input. Every curve below is recomputed from the equations above at each position.',
                  })}
                </p>
              </div>
              <Characteristics id={id} />
            </div>
          </Band>

          {/* 03 the assumptions, and where it breaks */}
          <Band ground="paper" width="wide" id="ds-assume" labelledBy="ds-assume-h" className="ai-ds-sec">
            <div data-sec="assume">
              <DsHead
                n="03"
                id="ds-assume-h"
                title={names.assume}
                turn={t('model.assume.turn', { defaultValue: 'What it leaves out.' })}
              />
              <div className="ai-tiles ai-ds-tiles">
                <Tile
                  span={7}
                  body={
                    <ul className="ai-list">
                      {m.assumptions.map((a) => (
                        <li key={a}>{a}</li>
                      ))}
                    </ul>
                  }
                />
                <Tile
                  span={5}
                  tone="stage"
                  title={t('model.limits.title', { defaultValue: 'Where it breaks' })}
                  body={
                    <ul className="ai-list ai-list--warn">
                      {m.limits.map((a) => (
                        <li key={a}>{a}</li>
                      ))}
                    </ul>
                  }
                />
              </div>
            </div>
          </Band>

          {/* 04 what it costs */}
          <Band ground="sheet" width="wide" id="ds-cost" labelledBy="ds-cost-h" className="ai-ds-sec">
            <div data-sec="cost">
              <DsHead
                n="04"
                id="ds-cost-h"
                title={names.cost}
                turn={t('model.cost.turn', { defaultValue: 'Per neuron, per step.' })}
              />
              <ul className="ai-tiles ai-ds-tiles" aria-label={t('model.ratings', { defaultValue: 'Ratings' })}>
                {m.cost.map((c) => (
                  <Tile key={c.label} as="li" span={costSpan} eyebrow={c.label} body={<p>{c.value}</p>} />
                ))}
                <Tile
                  as="li"
                  span={12}
                  tone="accent"
                  eyebrow={t('model.use', { defaultValue: 'Where the Emulator uses it' })}
                  body={<p className="ai-ds-use">{m.use}</p>}
                />
              </ul>
            </div>
          </Band>

          {/* 05 the sources */}
          <Band ground="paper" width="wide" id="ds-refs" labelledBy="ds-refs-h" className="ai-ds-sec">
            <div data-sec="refs">
              <DsHead
                n="05"
                id="ds-refs-h"
                title={names.refs}
                turn={t('model.refs.turn', { defaultValue: 'Where the numbers come from.' })}
              />
              <RefList ids={m.refs} className="ai-ds-refs" />
            </div>
          </Band>
        </div>

        <Band ground="screen" width="wide" className="ai-ds-close" labelledBy="ds-close-h">
          <Cta
            id="ds-close-h"
            title={t('model.close.line', { defaultValue: 'Price this model for your network.' })}
            actions={
              <>
                <Link to="/adaptive-intelligence/compute" className="ai-btn">
                  {t('model.close.compute', { defaultValue: 'Open the calculator' })}
                </Link>
                <Link to="/adaptive-intelligence/models" className="ai-btn ai-btn--ghost">
                  {t('model.back', { defaultValue: 'All models' })}
                </Link>
              </>
            }
          />
          <nav className="ai-ds-pager" aria-label={t('model.pager', { defaultValue: 'More models' })}>
            <Rows>
              {prev ? (
                <li data-rise="">
                  <Link to="/adaptive-intelligence/models/$model" params={{ model: prev.id }} rel="prev" className="ai-row">
                    <RowInner title={prev.name} meta={t('pager.prev', { defaultValue: 'Previous' })} />
                  </Link>
                </li>
              ) : null}
              {next ? (
                <li data-rise="">
                  <Link to="/adaptive-intelligence/models/$model" params={{ model: next.id }} rel="next" className="ai-row">
                    <RowInner title={next.name} meta={t('pager.next', { defaultValue: 'Next' })} />
                  </Link>
                </li>
              ) : null}
            </Rows>
          </nav>
        </Band>
      </div>
    </AiPage>
  );
}
