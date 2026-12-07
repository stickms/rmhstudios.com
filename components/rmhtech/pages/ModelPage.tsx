/**
 * One neuron model as a datasheet: part number, a sticky section index on the left, a 66ch reading column with the
 * equations in MathML and numbered the way a datasheet numbers them, marginalia on the right (the schematic sits beside
 * the first sentence), then a live Characteristics panel whose curves are recomputed from the model's own integrator as
 * the input slider moves. At phone width the marginalia fold under their paragraph. Under reduced motion nothing moves:
 * the section index still tracks the page, and the panel is the same panel.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Equations } from '../Equations';
import { Characteristics } from '../Characteristics';
import { CableTree, Schematic } from '../Schematic';
import { RefList } from '../Refs';
import { useModels } from '../models';
import { MODEL_ACCENT } from '../registry';
import { MODEL_IDS } from '@/lib/adaptive-intelligence/models';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import './datasheet.css';

/** Part numbers: the catalogue's own, one per model. */
const PART: Record<ModelId, string> = {
  lif: 'LIF-01',
  izhikevich: 'IZH-02',
  'hodgkin-huxley': 'HH-03',
  multicompartment: 'MC-04',
  rate: 'RM-05',
};

const SECTIONS = ['eq', 'char', 'assume', 'cost', 'refs'] as const;
type Section = (typeof SECTIONS)[number];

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

  // Scrollspy: the section whose top has passed the upper third of the viewport; for the cable page the paragraph in
  // view picks the compartment shown in the index column.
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

  return (
    <AiPage id="model" style={{ '--p-accent': MODEL_ACCENT[id] } as CSSProperties}>
      <div ref={root} className="ai-ds">
        <header className="ai-ds-head">
          <p className="ai-ds-part">
            <span>{PART[id]}</span>
            <span className="ai-ds-plate">{t('model.plate', { defaultValue: 'Plate {{p}}', p: m.plate })}</span>
          </p>
          <h1 className="ai-ds-title">{m.name}</h1>
          <p className="ai-ds-tag">{m.tagline}</p>
          <dl className="ai-ds-spec">
            {m.cost.slice(0, 2).map((c) => (
              <div key={c.label}>
                <dt>{c.label}</dt>
                <dd>{c.value}</dd>
              </div>
            ))}
          </dl>
          <Link to="/adaptive-intelligence/models" className="ai-ds-back">
            {t('model.back', { defaultValue: 'All models' })}
          </Link>
        </header>

        <div className="ai-ds-grid">
          <nav className="ai-ds-index" aria-label={t('model.index', { defaultValue: 'On this datasheet' })}>
            <ol>
              {SECTIONS.map((s, i) => (
                <li key={s}>
                  <a href={`#ds-${s}`} aria-current={active === s ? 'location' : undefined}>
                    <span aria-hidden="true">{String(i + 1).padStart(2, '0')}</span> {names[s]}
                  </a>
                </li>
              ))}
            </ol>
            {id === 'multicompartment' ? <CableTree active={comp} /> : null}
          </nav>

          <div className="ai-ds-main">
            <section id="ds-eq" data-sec="eq" aria-labelledby="ds-eq-h" className="ai-ds-sec">
              <h2 id="ds-eq-h">
                <span aria-hidden="true">01</span> {names.eq}
              </h2>
              <div className="ai-row">
                <p className="ai-lede">{m.summary}</p>
                <aside className="ai-margin">
                  <Schematic id={id} />
                </aside>
              </div>
              <div className="ai-eqs">
                <Equations id={id} />
              </div>
              <ol className="ai-reading">
                {m.reading.map((r, i) => (
                  <li key={r} data-comp={id === 'multicompartment' ? i * 2 : undefined}>
                    <span className="ai-reading-n" aria-hidden="true">
                      ({i + 1})
                    </span>
                    {r}
                  </li>
                ))}
              </ol>
            </section>

            <section id="ds-char" data-sec="char" aria-labelledby="ds-char-h" className="ai-ds-sec ai-ds-sec--wide">
              <h2 id="ds-char-h">
                <span aria-hidden="true">02</span> {names.char}
              </h2>
              <p className="ai-note">
                {t('model.char.how', {
                  defaultValue:
                    'Move the input. Every curve below is recomputed from the equations above at each position.',
                })}
              </p>
              <Characteristics id={id} />
            </section>

            <section id="ds-assume" data-sec="assume" aria-labelledby="ds-assume-h" className="ai-ds-sec">
              <h2 id="ds-assume-h">
                <span aria-hidden="true">03</span> {names.assume}
              </h2>
              <ul className="ai-list">
                {m.assumptions.map((a) => (
                  <li key={a}>{a}</li>
                ))}
              </ul>
              <h3>{t('model.limits.title', { defaultValue: 'Where it breaks' })}</h3>
              <ul className="ai-list ai-list--warn">
                {m.limits.map((a) => (
                  <li key={a}>{a}</li>
                ))}
              </ul>
            </section>

            <section id="ds-cost" data-sec="cost" aria-labelledby="ds-cost-h" className="ai-ds-sec">
              <h2 id="ds-cost-h">
                <span aria-hidden="true">04</span> {names.cost}
              </h2>
              <table className="ai-ratings">
                <caption>{t('model.ratings', { defaultValue: 'Ratings' })}</caption>
                <tbody>
                  {m.cost.map((c) => (
                    <tr key={c.label}>
                      <th scope="row">{c.label}</th>
                      <td>{c.value}</td>
                    </tr>
                  ))}
                  <tr>
                    <th scope="row">{t('model.use', { defaultValue: 'Where the Emulator uses it' })}</th>
                    <td>{m.use}</td>
                  </tr>
                </tbody>
              </table>
            </section>

            <section id="ds-refs" data-sec="refs" aria-labelledby="ds-refs-h" className="ai-ds-sec">
              <h2 id="ds-refs-h">
                <span aria-hidden="true">05</span> {names.refs}
              </h2>
              <RefList ids={m.refs} />
            </section>

            <nav className="ai-pager" aria-label={t('model.pager', { defaultValue: 'More models' })}>
              {prev ? (
                <Link to="/adaptive-intelligence/models/$model" params={{ model: prev.id }} rel="prev">
                  <span>{t('pager.prev', { defaultValue: 'Previous' })}</span>
                  <b>{prev.name}</b>
                </Link>
              ) : (
                <span />
              )}
              {next ? (
                <Link to="/adaptive-intelligence/models/$model" params={{ model: next.id }} rel="next" className="is-next">
                  <span>{t('pager.next', { defaultValue: 'Next' })}</span>
                  <b>{next.name}</b>
                </Link>
              ) : (
                <span />
              )}
            </nav>
            <p className="ai-ds-close">
              {t('model.close.line', { defaultValue: 'Price this model for your network.' })}{' '}
              <Link to="/adaptive-intelligence/compute">
                {t('model.close.compute', { defaultValue: 'Open the calculator' })}
              </Link>
            </p>
          </div>
        </div>
      </div>
    </AiPage>
  );
}
