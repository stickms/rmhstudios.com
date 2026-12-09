/**
 * /rmh-research/cabinet/$fieldId — one field's engraved plate.
 *
 * A leaf of vellum with a plate of bone paper, its plate-mark pressed in: the engraving is
 * cut line by line when the page opens (a still plate under reduced motion),
 * with its figures numbered in a caption column beside it, the field's most
 * resonant papers below, and the neighbouring plates in the drawer.
 */
import { getRouteApi, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { topPapers } from '@/lib/rmh-research/catalog';
import { FIELDS, getField, isFieldId } from '@/lib/rmh-research/fields';
import { FIELD_DEEP } from '@/lib/rmh-research/palette';
import type { FieldId } from '@/lib/rmh-research/types';
import { Corner, roman } from './ornament';
import { FieldPlate, usePlateFigures } from './plates';
import { Arrow, Crumbs, cssVars, PaperRow, SectionLink, useFieldLabels } from './shared';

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
  const plateNo = t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: roman(index + 1) });

  return (
    <div className="pl" style={cssVars({ '--pl-tint': FIELD_DEEP[id] })}>
      <div className="pl-top">
        <Crumbs items={[{ label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }), to: '/rmh-research/cabinet' }, { label: name }]} />
        <div className="pl-grid">
          <figure className="pl-plate">
            <div className="pl-mark">
              <span className="pl-corners" aria-hidden="true">
                <Corner className="orn-corner--ts" />
                <Corner className="orn-corner--te" />
                <Corner className="orn-corner--bs" />
                <Corner className="orn-corner--be" />
              </span>
              <div className="pl-art">
                <FieldPlate field={id} callouts />
              </div>
            </div>
            <figcaption className="pl-engr">
              <span>{plateNo}</span>
              <span>{t('plp-caption', { defaultValue: 'Engraved for the cabinet of RMH Research' })}</span>
            </figcaption>
          </figure>
          <div className="pl-text">
            <p className="pl-kicker">
              {plateNo} <span className="chip">{getField(id).code}</span>
            </p>
            <h1 className="pl-h1 settle-title" id="plp-title">
              {name}
            </h1>
            <span className="folio-rule" aria-hidden="true" />
            <p className="pl-lede">{labels.blurb(id)}</p>
            <ol className="pl-figs">
              {figures.map((f, i) => (
                <li key={f.title} className="pl-fig">
                  <span className="pl-fig-no">{t('plp-fig-no', { defaultValue: 'Fig. {{no}}', no: i + 1 })}</span>
                  <h2 className="pl-fig-h">{f.title}</h2>
                  <p className="pl-fig-p">{f.note}</p>
                </li>
              ))}
            </ol>
          </div>
        </div>
      </div>

      <section className="pl-spec" aria-labelledby="plp-specimens">
        <div className="pl-spec-in">
          <div className="pl-spec-head">
            <p className="pl-kicker">{t('plp-specimens-label', { defaultValue: 'Specimens' })}</p>
            <h2 className="pl-h2" id="plp-specimens">
              {t('plp-specimens-title', { defaultValue: 'The papers behind the plate' })}
            </h2>
            <p className="pl-lede">{t('plp-specimens-lede', { defaultValue: 'The three most resonant papers in {{field}}.', field: name })}</p>
            <Link className="btn-text" to="/rmh-research/fields/$fieldId" params={{ fieldId: id }}>
              {t('plp-to-field', { defaultValue: 'The whole field' })} <Arrow />
            </Link>
          </div>
          <ul className="rows">
            {specimens.map((p) => (
              <PaperRow key={p.id} paper={p} abstract field={false} />
            ))}
          </ul>
        </div>
      </section>

      <nav className="pl-drawer" aria-label={t('plp-drawer-label', { defaultValue: 'Other plates' })}>
        <Link className="pl-nb" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: prev.id }} rel="prev">
          <span className="pl-nb-k">{t('plp-prev', { defaultValue: 'Previous plate' })}</span>
          <span className="pl-nb-n">{labels.name(prev.id)}</span>
        </Link>
        <SectionLink section="cabinet" className="btn-quiet">
          {t('plp-all', { defaultValue: 'The whole cabinet' })}
        </SectionLink>
        <Link className="pl-nb pl-nb--next" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: next.id }} rel="next">
          <span className="pl-nb-k">{t('plp-next', { defaultValue: 'Next plate' })}</span>
          <span className="pl-nb-n">{labels.name(next.id)}</span>
        </Link>
      </nav>
    </div>
  );
}
