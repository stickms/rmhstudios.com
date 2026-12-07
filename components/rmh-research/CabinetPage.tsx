/**
 * /rmh-research/cabinet — the cabinet of plates.
 *
 * One piece of furniture: a dark walnut case in four columns, one per division,
 * three drawers to a column, a brass label on every front. A drawer opens (on
 * hover or focus) to show a corner of its engraving above the label; each one
 * links to the field's plate. The cabinet's own ring and swinging doors are gone.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { fieldStats } from '@/lib/rmh-research/catalog';
import { DIVISIONS, FIELDS, fieldsInDivision } from '@/lib/rmh-research/fields';
import { roman } from './ornament';
import { FieldPlate } from './plates';
import { Crumbs, useFieldLabels, useNumber } from './shared';

export default function CabinetPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const order = FIELDS.map((f) => f.id);

  return (
    <div className="cb">
      <header className="cb-head">
        <Crumbs items={[{ label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }) }]} />
        <p className="cb-kicker">{t('cab-kicker', { defaultValue: 'Twelve plates, twelve fields' })}</p>
        <h1 className="cb-h1 settle-title" id="cab-title">
          {t('cab-title', { defaultValue: 'The Cabinet of Plates' })}
        </h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="cb-lede">
          {t('cab-lede', {
            defaultValue: 'One engraving for each field the academy publishes in, kept in the drawer of its division. Each plate draws real constructions of its science, and lists the papers that stand behind them.',
          })}
        </p>
      </header>

      <div className="cb-band walnut">
      <div className="cb-case" role="group" aria-labelledby="cab-title">
        {DIVISIONS.map((d) => (
          <section key={d} className="cb-col" aria-labelledby={`cab-${d}`}>
            <h2 className="cb-div" id={`cab-${d}`}>
              {labels.division(d)}
            </h2>
            <ul className="cb-drawers">
              {fieldsInDivision(d).map((f) => {
                const plateNo = order.indexOf(f.id) + 1;
                const papers = fieldStats(f.id)?.papers ?? 0;
                return (
                  <li key={f.id}>
                    <Link className="cb-drawer" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: f.id }}>
                      <span className="cb-peek" aria-hidden="true">
                        <FieldPlate field={f.id} />
                      </span>
                      <span className="cb-front">
                        <span className="cb-label">
                          <span className="cb-no">{t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: roman(plateNo) })}</span>
                          <span className="cb-name">{labels.name(f.id)}</span>
                          <span className="cb-meta">
                            {t('cab-drawer-papers', { count: papers, formatted: n(papers), defaultValue_one: '{{formatted}} paper behind it', defaultValue: '{{formatted}} papers behind it' })}
                          </span>
                        </span>
                      </span>
                    </Link>
                  </li>
                );
              })}
            </ul>
          </section>
        ))}
      </div>
      </div>
      <div className="cb-foot" aria-hidden="true" />
    </div>
  );
}
