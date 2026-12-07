import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Office, Race } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import { buildStateViews, emptyView, tileGauge, type StateView } from '@/lib/elections/map-model';
import { STATE_CODES, stateName } from '@/lib/elections/states';
import { Select } from '@/components/ui/select';
import { TileGrid, type TileCell } from './TileGrid';
import { RaceCard } from './RaceCard';

/**
 * The plate: the tile map (every tile carries a margin gauge) with the office tabs above it, and the folio beside it
 * (the selected state's races, or the key to reading a tile).
 */
export function StateMap({
  races,
  offices,
  selected,
  onSelect,
}: {
  races: Race[];
  offices: Office[];
  selected: string | null;
  onSelect: (postal: string | null) => void;
}) {
  const { t } = useTranslation('c-elections');
  const [office, setOffice] = useState<Office>(offices.includes('senate') ? 'senate' : offices[0]);

  const views = useMemo(() => {
    const m = new Map<Office, Map<string, StateView>>();
    for (const o of offices) m.set(o, buildStateViews(races, o));
    return m;
  }, [races, offices]);

  const cells = useMemo(() => {
    const current = views.get(office) ?? new Map<string, StateView>();
    const out = new Map<string, TileCell>();
    for (const code of STATE_CODES) {
      const v = current.get(code) ?? emptyView(code);
      out.set(code, {
        tone: v.tone,
        caption: v.caption,
        flipped: v.flipped,
        gauge: tileGauge(v.races, office),
        label: v.races.length
          ? `${v.name}: ${OFFICE_NAME[office]}, ${v.caption || v.phase}`
          : `${v.name}: no ${OFFICE_NAME[office]} race`,
      });
    }
    return out;
  }, [views, office]);

  const stateRaces = useMemo(() => (selected ? races.filter((r) => r.state === selected) : []), [races, selected]);

  const key: { tone: string; label: string }[] = [
    { tone: 'DEM', label: t('map.lDem', { defaultValue: 'Dem won' }) },
    { tone: 'GOP', label: t('map.lGop', { defaultValue: 'GOP won' }) },
    { tone: 'dem-lead', label: t('map.lLeadD', { defaultValue: 'Dem leads / leans' }) },
    { tone: 'gop-lead', label: t('map.lLeadR', { defaultValue: 'GOP leads / leans' }) },
    { tone: 'tossup', label: t('map.lToss', { defaultValue: 'Toss-up' }) },
    { tone: 'none', label: t('map.lNone', { defaultValue: 'No race' }) },
  ];

  return (
    <div className="mp">
      <div className="mp__board">
        <div
          className="mp__tabs"
          role="group"
          aria-label={t('map.office', {
            defaultValue: 'Office',
          })}
        >
          {offices.map((o) => (
            <button key={o} type="button" aria-pressed={office === o} onClick={() => setOffice(o)}>
              {OFFICE_NAME[o]}
            </button>
          ))}
        </div>
        {/* WCAG 2.5.8 equivalent control: on a phone the 11 columns fit the column at about 30px a tile, under the 44px
            target, so this Select does exactly what a tile tap does and is itself full size. */}
        <div className="mp__jump">
          <label htmlFor="mp-jump">{t('map.jump', { defaultValue: 'Jump to a state' })}</label>
          <Select
            id="mp-jump"
            value={selected ?? ''}
            onChange={(e) => onSelect(e.target.value || null)}
          >
            <option value="">{t('map.jumpNone', { defaultValue: 'Choose a state' })}</option>
            {STATE_CODES.map((c) => (
              <option key={c} value={c}>
                {stateName(c)}
              </option>
            ))}
          </Select>
        </div>
        <div className="mp__scroll" tabIndex={-1}>
          <TileGrid
            cells={cells}
            selected={selected}
            onSelect={(p) => onSelect(selected === p ? null : p)}
            ariaLabel={t('map.aria', {
              defaultValue: 'Map of states. Select a state for its races.',
            })}
          />
        </div>
      </div>

      <aside className="mp__folio" aria-live="polite">
        {selected ? (
          <div className="mp__races">
            <p className="mp__folio-no">{t('map.folioSel', { defaultValue: 'Folio · open state' })}</p>
            <h3 className="mp__state">{stateName(selected)}</h3>
            {cells.get(selected)?.gauge?.pending ? (
              <p className="mp__out">
                <span className="mp__dsw" aria-hidden>
                  {Array.from({ length: cells.get(selected)?.gauge?.pending ?? 0 }, (_, k) => (
                    <b key={k} />
                  ))}
                </span>
                {t('map.stillOut', {
                  defaultValue: 'Vote still out: {{n}} in 5, shown as dots on the tile',
                  n: cells.get(selected)?.gauge?.pending,
                })}
              </p>
            ) : null}
            {stateRaces.length === 0 ? (
              <p className="mp__note">
                {t('map.noRaces', {
                  defaultValue: 'No federal or governor races here this cycle.',
                })}
              </p>
            ) : (
              stateRaces
                .sort((a, b) => a.office.localeCompare(b.office) || a.label.localeCompare(b.label))
                .slice(0, 12)
                .map((r) => <RaceCard key={r.id} race={r} />)
            )}
            {stateRaces.length > 12 ? (
              <p className="mp__note">
                {t('map.more', {
                  defaultValue: '+{{n}} more — see Races below',
                  n: stateRaces.length - 12,
                })}
              </p>
            ) : null}
          </div>
        ) : (
          <div className="mp__key">
            <p className="mp__folio-no">{t('map.folioKey', { defaultValue: 'Folio · how to read a tile' })}</p>
            <h3 className="mp__state">
              {t('map.pick', {
                defaultValue: 'Pick a state',
              })}
            </h3>
            <p className="mp__note">
              {t('map.pickHint', {
                defaultValue: 'Every tile is one state, same size — the way Senate and governor nights are won.',
              })}
            </p>
            <ul className="mp__legend">
              {key.map((k) => (
                <li key={k.tone}>
                  <i className={`el-tile--${k.tone}`} data-sw="" aria-hidden />
                  {k.label}
                </li>
              ))}
            </ul>
            <dl className="mp__read">
              <div>
                <dt>
                  <span className="mp__gsw" aria-hidden />
                </dt>
                <dd>
                  {t('map.keyGauge', {
                    defaultValue: 'Column: the lead, from 0 to 20 points, in the leader’s pattern.',
                  })}
                </dd>
              </div>
              <div>
                <dt>
                  <span className="mp__dsw" aria-hidden>
                    <b />
                    <b />
                    <b />
                  </span>
                </dt>
                <dd>{t('map.keyDots2', {
                    defaultValue: 'Dots: the vote still out, one for each fifth. On a phone they sit in the open state’s folio.',
                  })}</dd>
              </div>
            </dl>
          </div>
        )}
      </aside>
    </div>
  );
}
