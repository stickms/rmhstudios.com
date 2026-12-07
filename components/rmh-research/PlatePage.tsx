/**
 * /rmh-research/cabinet/$fieldId — one field's engraved plate.
 *
 *   1. the plate     pinned: the engraving is cut line by line under the scroll
 *                    (`.sc-draw` reads `--p`) while its figures are read out one
 *                    per step beside it; in flow mode the plate is finished and
 *                    every figure is listed
 *   2. specimens     the field's most resonant papers, the work behind the plate
 *   3. the drawer    the previous and next plates in the cabinet
 */
import { getRouteApi, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { topPapers } from '@/lib/rmh-research/catalog';
import { FIELDS, getField, isFieldId } from '@/lib/rmh-research/fields';
import type { FieldId } from '@/lib/rmh-research/types';
import { roman } from './ornament';
import { FieldPlate, usePlateFigures } from './plates';
import { AcanthusRule, Arrow, Crumbs, cssVars, PaperRow, Scene, SceneDots, SecHead, SectionLink, Step, useFieldLabels } from './shared';

const route = getRouteApi('/rmh-research/cabinet/$fieldId');

export default function PlatePage() {
  const { fieldId } = route.useParams();
  if (!isFieldId(fieldId)) return null;
  return <PlateBody key={fieldId} id={fieldId} />;
}

function PlateBody({ id }: { id: FieldId }) {
  const { t } = useTranslation('c-rmh-research');
  const labels = useFieldLabels();
  const figures = usePlateFigures()(id);
  const index = FIELDS.findIndex((f) => f.id === id);
  const prev = FIELDS[(index - 1 + FIELDS.length) % FIELDS.length]!;
  const next = FIELDS[(index + 1) % FIELDS.length]!;
  const specimens = topPapers(3, id);
  const name = labels.name(id);
  const plateNo = roman(index + 1);

  return (
    <div className="plp">
      <Scene len={figures.length + 1.2} steps={figures.length} className="plp-scene" pinClassName="plp-pin" aria-labelledby="plp-title">
        <div className="wrap plp-in">
          <Crumbs items={[{ label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }), to: '/rmh-research/cabinet' }, { label: name }]} />
          <div className="plp-grid">
            <figure className="plate plp-plate">
              <div className="plate-no meta">
                <span>{t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: plateNo })}</span>
                <span className="chip">{getField(id).code}</span>
              </div>
              <div className="plate-art sc-draw" style={cssVars({ '--a': 0, '--b': 85 })}>
                <FieldPlate field={id} />
              </div>
              <figcaption className="meta">{t('plp-caption', { defaultValue: 'Engraved for the cabinet of RMH Research' })}</figcaption>
            </figure>
            <div className="plp-text">
              <p className="kicker">{t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: plateNo })}</p>
              <h1 className="h1 plp-title" id="plp-title">
                {name}
              </h1>
              <p className="lede">{labels.blurb(id)}</p>
              <div className="sc-stack plp-figs">
                {figures.map((f, i) => (
                  <Step key={f.title} index={i} count={figures.length} className="plp-fig">
                    <p className="plp-fig-no">{t('plp-fig-no', { defaultValue: 'Fig. {{no}}', no: i + 1 })}</p>
                    <h2 className="h3">{f.title}</h2>
                    <p className="body mute">{f.note}</p>
                  </Step>
                ))}
              </div>
              <SceneDots count={figures.length} />
            </div>
          </div>
        </div>
      </Scene>

      <section className="sec sec--rule" aria-labelledby="plp-specimens">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead
              label={t('plp-specimens-label', { defaultValue: 'Specimens' })}
              title={<span id="plp-specimens">{t('plp-specimens-title', { defaultValue: 'The papers behind the plate' })}</span>}
              lede={t('plp-specimens-lede', { defaultValue: 'The three most resonant papers in {{field}}.', field: name })}
            />
            <Link className="btn-text" to="/rmh-research/fields/$fieldId" params={{ fieldId: id }}>
              {t('plp-to-field', { defaultValue: 'The whole field' })} <Arrow />
            </Link>
          </div>
          <ul className="split-main rows">
            {specimens.map((p) => (
              <PaperRow key={p.id} paper={p} abstract field={false} />
            ))}
          </ul>
        </div>
      </section>

      <nav className="sec sec--tight plp-drawer" aria-label={t('plp-drawer-label', { defaultValue: 'Other plates' })}>
        <div className="wrap">
          <AcanthusRule />
          <div className="plp-drawer-row">
            <Link className="plp-nb" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: prev.id }} rel="prev">
              <span className="meta">{t('plp-prev', { defaultValue: 'Previous plate' })}</span>
              <span className="h3">{labels.name(prev.id)}</span>
            </Link>
            <SectionLink section="cabinet" className="btn-quiet">
              {t('plp-all', { defaultValue: 'The whole cabinet' })}
            </SectionLink>
            <Link className="plp-nb plp-nb--next" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: next.id }} rel="next">
              <span className="meta">{t('plp-next', { defaultValue: 'Next plate' })}</span>
              <span className="h3">{labels.name(next.id)}</span>
            </Link>
          </div>
        </div>
      </nav>
    </div>
  );
}
