import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RotateCcw, Wand2 } from 'lucide-react';
import { SITE_URL } from '@/lib/seo';
import type { ChamberControl, Office, Race } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import { STATE_CODES, stateName } from '@/lib/elections/states';
import { GRID_COLS, GRID_ROWS, TILE_POS } from '@/lib/elections/tilegrid';
import {
  PAINTABLE,
  compactKeys,
  decodeAnyPicks,
  decodePicks,
  encodeCompact,
  encodePicks,
  nextPick,
  project,
  raceKey,
  scorePicks,
  type Call,
  type Picks,
} from '@/lib/elections/predict';
import { Select } from '@/components/ui/select';
import { ShareBar } from './ShareBar';

const storageKey = (year: number) => `rmh-elections-picks:${year}`;

function readStored(year: number): Picks {
  try {
    return decodePicks(localStorage.getItem(storageKey(year)));
  } catch {
    return {};
  }
}

function fromRating(r: Race): Call | undefined {
  if (!r.rating) return undefined;
  if (r.rating === 'tossup') return 'TOSS';
  return r.rating.endsWith('dem') ? 'DEM' : 'GOP';
}

const GLYPH: Record<Call, string> = { DEM: 'D', GOP: 'R', TOSS: 'T' };

/**
 * "Paint your map": every state is a pin-back button you flip Dem, then toss-up, then GOP, then clear. Picks live in
 * localStorage and in a share link (`?p=`), never the database. Once races are called the buttons are graded.
 * The same call can be made from the "Call a state" control beside the board, whose buttons are full size: the
 * phone board's buttons are about 30px, under the 44px target, so that control is the equivalent (WCAG 2.5.8).
 */
export function PredictionPainter({
  year,
  cycle,
  races,
  chambers,
  offices,
}: {
  year: number;
  /** The `?cycle=` value (a year for generals) used in share links. */
  cycle: string;
  races: Race[];
  chambers: Partial<Record<Office, ChamberControl>>;
  offices: Office[];
}) {
  const { t } = useTranslation('c-elections');
  const paintable = offices.filter((o) => PAINTABLE.includes(o));
  const [office, setOffice] = useState<Office>(paintable[0] ?? 'senate');
  const [picks, setPicks] = useState<Picks>({});
  const [selected, setSelected] = useState<string>('');

  const keys = useMemo(() => compactKeys(races), [races]);
  const validKeys = useMemo(() => new Set(keys), [keys]);

  // Load once per cycle: a `?p=` share link wins over local storage.
  useEffect(() => {
    const fromUrl = decodeAnyPicks(new URLSearchParams(location.search).get('p'), keys);
    const stored = readStored(year);
    setPicks(Object.keys(fromUrl).length ? { ...stored, ...fromUrl } : stored);
  }, [year, keys]);

  const update = useCallback(
    (next: Picks) => {
      setPicks(next);
      try {
        localStorage.setItem(storageKey(year), encodePicks(next));
      } catch {
        /* private mode: picks last for this visit only */
      }
    },
    [year],
  );

  const officeRaces = useMemo(() => races.filter((r) => r.office === office), [races, office]);
  const byState = useMemo(() => {
    const m = new Map<string, Race[]>();
    for (const r of officeRaces) m.set(r.state, [...(m.get(r.state) ?? []), r]);
    return m;
  }, [officeRaces]);

  /** Set one state's call; all of a state's races for this office move together (a regular and a special seat share a tile). */
  const setCall = (postal: string, call: Call | undefined) => {
    const rs = byState.get(postal);
    if (!rs) return;
    const next = { ...picks };
    for (const r of rs) {
      if (call) next[raceKey(r)] = call;
      else delete next[raceKey(r)];
    }
    update(next);
  };
  const cycleState = (postal: string) => {
    const rs = byState.get(postal);
    setSelected(postal);
    if (rs) setCall(postal, nextPick(picks[raceKey(rs[0])]));
  };

  const proj = useMemo(() => project(picks, officeRaces, chambers[office]), [picks, officeRaces, chambers, office]);
  const score = useMemo(
    () =>
      scorePicks(
        picks,
        races.filter((r) => PAINTABLE.includes(r.office)),
      ),
    [picks, races],
  );
  const painted = Object.keys(picks).filter((k) => validKeys.has(k)).length;
  const fillRatings = () => {
    const next = { ...picks };
    for (const r of officeRaces) {
      const c = fromRating(r);
      if (c) next[raceKey(r)] = c;
    }
    update(next);
  };
  const shareUrl = `${SITE_URL}/elections/forecast?cycle=${cycle}&p=${encodeCompact(picks, keys)}`;
  const shareText = `My ${year} ${OFFICE_NAME[office].toLowerCase()} map: ${proj.DEM}–${proj.GOP}. Paint yours and get graded:`;
  if (!paintable.length) return null;

  const total = Math.max(1, proj.DEM + proj.GOP + proj.open);
  const dPct = (proj.DEM / total) * 100;
  const rPct = (proj.GOP / total) * 100;
  const markPct = proj.toWin ? (proj.toWin / total) * 100 : null;
  const selRaces = selected ? byState.get(selected) : undefined;
  const selCall = selRaces ? picks[raceKey(selRaces[0])] : undefined;
  const callWord: Record<Call, string> = {
    DEM: t('predict.callDem', { defaultValue: 'Dem' }),
    TOSS: t('predict.callToss', { defaultValue: 'Toss-up' }),
    GOP: t('predict.callGop', { defaultValue: 'GOP' }),
  };

  return (
    <div className="fc">
      <div className="fc-board">
        <div className="fc-tabs" role="group" aria-label={t('map.office', { defaultValue: 'Office' })}>
          {paintable.map((o) => (
            <button key={o} type="button" aria-pressed={office === o} onClick={() => setOffice(o)}>
              {OFFICE_NAME[o]}
            </button>
          ))}
        </div>
        <div
          className="fc-map"
          role="group"
          aria-label={t('predict.aria', {
            defaultValue: 'Prediction map. Tap a state to cycle Democrat, toss-up, Republican.',
          })}
          style={{ ['--cols' as string]: GRID_COLS, ['--rows' as string]: GRID_ROWS }}
        >
          {Object.entries(TILE_POS).map(([postal, [row, col]]) => {
            const rs = byState.get(postal);
            const pos = { gridRow: row + 1, gridColumn: col + 1 };
            if (!rs)
              return (
                <span key={postal} className="fc-btn" data-call="none" data-off style={pos} aria-hidden>
                  <b>{postal}</b>
                </span>
              );
            const p = picks[raceKey(rs[0])];
            const called = rs.every((r) => r.status === 'called');
            const graded = called && p && p !== 'TOSS' ? (rs[0].winnerParty === p ? 'right' : 'wrong') : undefined;
            return (
              <button
                key={postal}
                type="button"
                className="fc-btn"
                style={pos}
                data-call={p ? GLYPH[p] : 'none'}
                data-graded={graded}
                data-sel={selected === postal || undefined}
                aria-label={`${stateName(postal)}: ${p ? callWord[p] : t('predict.unpicked', { defaultValue: 'unpicked' })}${
                  graded === 'right'
                    ? `, ${t('predict.correct', { defaultValue: 'correct' })}`
                    : graded === 'wrong'
                      ? `, ${t('predict.wrong', { defaultValue: 'wrong' })}`
                      : ''
                }`}
                onClick={() => cycleState(postal)}
              >
                <b>{postal}</b>
                {p ? <i aria-hidden>{GLYPH[p]}</i> : null}
                {graded ? <u aria-hidden>{graded === 'right' ? '✓' : '✗'}</u> : null}
              </button>
            );
          })}
        </div>
        <p className="fc-how">
          {t('predict.how2', {
            defaultValue: 'Tap a state to flip its button: D for Democrat, T for toss-up, R for Republican, then blank again.',
          })}
        </p>
      </div>

      <div className="fc-side">
        <section className="fc-call" aria-labelledby="fc-call-h">
          <h3 id="fc-call-h">{t('predict.callState', { defaultValue: 'Call a state' })}</h3>
          <label htmlFor="fc-state" className="fc-lab">
            {t('predict.pickState', { defaultValue: 'State' })}
          </label>
          <Select id="fc-state" value={selected} onChange={(e) => setSelected(e.target.value)}>
            <option value="">{t('predict.chooseState', { defaultValue: 'Choose a state' })}</option>
            {STATE_CODES.filter((c) => byState.has(c)).map((c) => (
              <option key={c} value={c}>
                {stateName(c)}
              </option>
            ))}
          </Select>
          <div className="fc-seg" role="group" aria-label={t('predict.setCall', { defaultValue: 'Set the call' })}>
            {(['DEM', 'TOSS', 'GOP'] as const).map((c) => (
              <button
                key={c}
                type="button"
                disabled={!selRaces}
                aria-pressed={selCall === c}
                data-call={GLYPH[c]}
                onClick={() => setCall(selected, c)}
              >
                {callWord[c]}
              </button>
            ))}
            <button type="button" disabled={!selRaces} aria-pressed={!!selRaces && !selCall} onClick={() => setCall(selected, undefined)}>
              {t('predict.callClear', { defaultValue: 'Blank' })}
            </button>
          </div>
        </section>

        <section className="fc-score" aria-live="polite" aria-labelledby="fc-score-h">
          <h3 id="fc-score-h">{t('predict.scoreboard', { defaultValue: 'Scoreboard' })}</h3>
          {score.accuracy == null ? (
            <p className="fc-score__none">{t('predict.noScore', { defaultValue: 'Graded the moment your first race is called.' })}</p>
          ) : (
            <p className="fc-score__n">{score.accuracy}%</p>
          )}
          <p className="fc-score__tally">
            {t('predict.tally', {
              defaultValue: '{{c}} right · {{w}} wrong · {{p}} pending',
              c: score.correct,
              w: score.wrong,
              p: score.pending,
            })}
          </p>
        </section>
      </div>

      <div className="fc-strip">
        <div className="fc-tallybar">
          <p className="fc-tally">
            <span data-p="D">{proj.DEM}</span>
            <span aria-hidden>–</span>
            <span data-p="R">{proj.GOP}</span>
          </p>
          <svg
            className="fc-bar"
            viewBox="0 0 100 10"
            preserveAspectRatio="none"
            role="img"
            aria-label={t('predict.barAria', {
              defaultValue: 'Democrats {{d}}, Republicans {{r}}, {{o}} open, {{need}} needed',
              d: proj.DEM,
              r: proj.GOP,
              o: proj.open,
              need: proj.toWin,
            })}
          >
            <defs>
              <pattern id="fc-hatch" width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                <rect width="3" height="3" className="fc-bar__r" />
                <rect width="1.2" height="3" className="fc-bar__h" />
              </pattern>
            </defs>
            <rect className="fc-bar__d" x="0" y="0" width={dPct} height="10" />
            <rect fill="url(#fc-hatch)" x={100 - rPct} y="0" width={rPct} height="10" className="fc-bar__rr" />
            {markPct != null ? <line className="fc-bar__mark" x1={markPct} x2={markPct} y1="-2" y2="12" /> : null}
          </svg>
          <p className="fc-bar__label">
            {proj.controlledBy
              ? t('predict.controls', {
                  defaultValue: 'You give {{party}} control ({{need}} needed)',
                  party:
                    proj.controlledBy === 'DEM'
                      ? t('predict.partyDem', { defaultValue: 'Democrats' })
                      : t('predict.partyGop', { defaultValue: 'Republicans' }),
                  need: proj.toWin,
                })
              : t('predict.open', {
                  count: Number(proj.open),
                  defaultValue_one: '{{n}} seat still open — {{need}} needed for control',
                  defaultValue: '{{n}} seats still open — {{need}} needed for control',
                  n: proj.open,
                  need: proj.toWin,
                })}
          </p>
        </div>
        <div className="fc-actions">
          <button type="button" className="fc-act" onClick={fillRatings}>
            <Wand2 size={16} aria-hidden />
            {t('predict.fill', { defaultValue: 'Fill from ratings' })}
          </button>
          <button type="button" className="fc-act" onClick={() => update({})}>
            <RotateCcw size={16} aria-hidden />
            {t('predict.reset', { defaultValue: 'Reset' })}
          </button>
        </div>
        <div className="fc-share">
          <ShareBar url={shareUrl} text={shareText} disabled={!painted} />
        </div>
      </div>
    </div>
  );
}
