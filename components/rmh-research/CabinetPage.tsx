/**
 * /rmh-research/cabinet — the cabinet of plates.
 *
 *   1. the doors     pinned on walnut: the cabinet's two doors swing open under
 *                    the scroll (from `--p`) on the inscription inside
 *   2. the drawers   twelve drawer fronts in four divisions, each with its plate
 *                    number, the field, a window onto its engraving and a pull;
 *                    each opens the field's plate
 *
 * In flow mode the doors are not drawn at all: the inscription and the
 * drawers are simply there.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { fieldStats } from '@/lib/rmh-research/catalog';
import { DIVISIONS, FIELDS, fieldsInDivision } from '@/lib/rmh-research/fields';
import { Corner, Rosette, roman } from './ornament';
import { PlateCylinder } from './fx';
import { FieldPlate } from './plates';
import { Crumbs, cssVars, Scene, SecHead, useFieldLabels, useNumber } from './shared';

export default function CabinetPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const order = FIELDS.map((f) => f.id);

  return (
    <div className="cab">
      <Scene len={2.4} className="sec--walnut cab-doors" pinClassName="cab-doors-pin" pinSmall aria-labelledby="cab-title">
        <div className="wrap cab-doors-in">
          <Crumbs items={[{ label: t('nav-cabinet', { defaultValue: 'Cabinet of plates' }) }]} />
          <div className="cab-case">
            <div className="cab-inside">
              <div className="cab-rosette sc-draw" style={cssVars({ '--a': 20, '--b': 90 })}>
                <Rosette petals={24} />
              </div>
              <p className="kicker">{t('cab-kicker', { defaultValue: 'Twelve plates, twelve fields' })}</p>
              <h1 className="h1" id="cab-title">
                {t('cab-title', { defaultValue: 'The Cabinet of Plates' })}
              </h1>
              <p className="lede">
                {t('cab-lede', {
                  defaultValue: 'One engraving for each field the academy publishes in, kept in the drawer of its division. Each plate draws real constructions of its science, and lists the papers that stand behind them.',
                })}
              </p>
            </div>
            <div className="cab-door cab-door--s sc-t" style={cssVars({ '--a': 4, '--b': 64 })} aria-hidden="true">
              <Corner className="orn-corner--ts" />
              <Corner className="orn-corner--bs" />
              <span className="cab-door-panel" />
              <span className="cab-door-key" />
            </div>
            <div className="cab-door cab-door--e sc-t" style={cssVars({ '--a': 4, '--b': 64 })} aria-hidden="true">
              <Corner className="orn-corner--te" />
              <Corner className="orn-corner--be" />
              <span className="cab-door-panel" />
            </div>
          </div>
        </div>
      </Scene>

      <section className="sec sec--tight cab-ring" aria-labelledby="cab-ring-h">
        <div className="wrap">
          <SecHead
            label={t('cab-ring-label', { defaultValue: 'All twelve at once' })}
            title={<span id="cab-ring-h">{t('cab-ring-title', { defaultValue: 'The plates, on a ring' })}</span>}
          />
        </div>
        <PlateCylinder
          fields={order.map((id, i) => ({
            id,
            name: labels.name(id),
            no: t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: roman(i + 1) }),
            href: (
              <Link className="fx-ring-link" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: id }}>
                {labels.name(id)}
              </Link>
            ),
          }))}
        />
      </section>

      {DIVISIONS.map((d) => (
        <section key={d} className="sec sec--tight cab-division" aria-labelledby={`cab-${d}`}>
          <div className="wrap">
            <SecHead label={t('cab-division-label', { defaultValue: 'Drawer of the division' })} title={<span id={`cab-${d}`}>{labels.division(d)}</span>} />
            <ul className="cab-drawers" data-rv="stagger">
              {fieldsInDivision(d).map((f) => {
                const plateNo = order.indexOf(f.id) + 1;
                const papers = fieldStats(f.id)?.papers ?? 0;
                return (
                  <li key={f.id}>
                    <Link className="cab-drawer" to="/rmh-research/cabinet/$fieldId" params={{ fieldId: f.id }}>
                      <span className="cab-drawer-top">
                        <span className="cab-drawer-no">
                          {t('cab-plate-no', { defaultValue: 'Plate {{no}}', no: roman(plateNo) })}
                        </span>
                        <span className="chip">{f.code}</span>
                      </span>
                      <span className="cab-window" aria-hidden="true">
                        <FieldPlate field={f.id} />
                      </span>
                      <span className="cab-drawer-name">{labels.name(f.id)}</span>
                      <span className="cab-drawer-meta meta">
                        {t('cab-drawer-papers', { count: papers, formatted: n(papers), defaultValue_one: '{{formatted}} paper behind it', defaultValue: '{{formatted}} papers behind it' })}
                      </span>
                      <i className="drawer-pull cab-pull" aria-hidden="true" />
                    </Link>
                  </li>
                );
              })}
            </ul>
          </div>
        </section>
      ))}
    </div>
  );
}
