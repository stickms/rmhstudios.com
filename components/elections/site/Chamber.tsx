/**
 * The chambers as parliament hemicycles.
 *
 * `Hemicycle` draws one body's seats (lib/elections/hemicycle.ts) from the live
 * snapshot: once votes are in, the seats held or won; before that, today's
 * control if the feed has it, else the seats not up plus the race ratings.
 *
 * `Chambers` lays them out beside each other, complete without script.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChamberControl, Office, Party, Race } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import { ratingLean } from '@/lib/elections/summary';
import { HEMI_VIEWBOX, dealSeats, hemicycleSeats } from '@/lib/elections/hemicycle';

const r2 = (n: number) => Math.round(n * 100) / 100;
const ORDER: Office[] = ['president', 'senate', 'house', 'governor'];

type Basis = 'results' | 'current' | 'rated';

export function chamberShown(
  c: ChamberControl,
  live: boolean,
  races: Race[],
): { basis: Basis; seats: Record<Party, number> } {
  const beforeSum = c.before.DEM + c.before.GOP + c.before.OTH;
  if (live) return { basis: 'results', seats: c.seats };
  if (beforeSum > 0) return { basis: 'current', seats: c.before };
  const lean = ratingLean(races);
  return {
    basis: 'rated',
    seats: { DEM: c.notUp.DEM + lean.dem, GOP: c.notUp.GOP + lean.gop, OTH: c.notUp.OTH },
  };
}

export function Hemicycle({ c, live, races }: { c: ChamberControl; live: boolean; races: Race[] }) {
  const { t } = useTranslation('c-elections');
  const layout = useMemo(() => hemicycleSeats(c.total), [c.total]);
  const { basis, seats } = chamberShown(c, live, races);
  const dealt = dealSeats(c.total, seats);
  const isEv = c.office === 'president';
  const basisLabel =
    basis === 'results'
      ? c.derived
        ? t('bop.derived', { defaultValue: 'called so far' })
        : t('site.chamber.results', { defaultValue: 'Seats held or won' })
      : basis === 'current'
        ? t('bop.current', { defaultValue: 'Current control' })
        : t('site.chamber.rated', { defaultValue: 'Projected from race ratings' });
  return (
    <figure className="el-hemi" aria-labelledby={`el-hemi-${c.office}`}>
      <svg
        className="el-hemi__svg"
        viewBox={HEMI_VIEWBOX}
        role="img"
        aria-label={t('bop.meter', {
          defaultValue: 'Democrats {{d}}, Republicans {{r}}, {{need}} needed',
          d: seats.DEM,
          r: seats.GOP,
          need: c.toWin,
        })}
      >
        <path className="el-hemi__aisle" d="M100 100 V6" />
        {layout.map((s, i) => (
          <circle key={i} className={`el-seat el-seat--${dealt[i] ?? 'open'}`} cx={r2(s.x)} cy={r2(s.y)} r={r2(s.r)} />
        ))}
      </svg>
      <figcaption className="el-hemi__cap">
        <span id={`el-hemi-${c.office}`} className="el-hemi__name">
          {OFFICE_NAME[c.office]}
        </span>
        <span className="el-hemi__score">
          <span className="el-hemi__n el-hemi__n--dem">
            {seats.DEM}
            <small>{t('bop.dem', { defaultValue: 'Democrats' })}</small>
          </span>
          <span className="el-hemi__wreath">
            <span className="el-hemi__need">
              {c.toWin}
              <small>
                {isEv
                  ? t('site.chamber.toWinEv', { defaultValue: 'to win' })
                  : t('site.chamber.toWin', { defaultValue: 'for control' })}
              </small>
            </span>
          </span>
          <span className="el-hemi__n el-hemi__n--gop">
            {seats.GOP}
            <small>{t('bop.gop', { defaultValue: 'Republicans' })}</small>
          </span>
        </span>
        <span className="el-hemi__basis">
          {basisLabel}
          {seats.OTH ? ` · ${t('site.chamber.oth', { defaultValue: '{{n}} independent', n: seats.OTH })}` : ''}
          {c.controlledBy
            ? ` · ${t('bop.control', {
                defaultValue: '{{party}} control',
                party:
                  c.controlledBy === 'DEM' ? 'Democratic' : c.controlledBy === 'GOP' ? 'Republican' : 'Independent',
              })}`
            : ''}
        </span>
      </figcaption>
    </figure>
  );
}

/** The chambers, one hemicycle each; before the feed publishes any tally, the empty room. */
export function Chambers({
  chambers,
  live,
  races,
}: {
  chambers: Partial<Record<Office, ChamberControl>>;
  live: boolean;
  races: Race[];
}) {
  const list = ORDER.flatMap((o) => (chambers[o] ? [chambers[o] as ChamberControl] : []));
  if (!list.length) return <EmptyChamber />;
  return (
    <div className="ov-chambers">
      {list.map((c) => (
        <Hemicycle key={c.office} c={c} live={live} races={races.filter((r) => r.office === c.office)} />
      ))}
    </div>
  );
}

/**
 * Before the feed publishes any chamber tally (between cycles, or a primary
 * with no chamber at stake) the panel still shows the room: a Senate-sized
 * chamber with every seat open, and a line saying why.
 */
const EMPTY_SEATS = hemicycleSeats(100);
function EmptyChamber() {
  const { t } = useTranslation('c-elections');
  return (
    <figure className="el-hemi el-hemi--empty">
      <svg className="el-hemi__svg" viewBox={HEMI_VIEWBOX} aria-hidden focusable="false">
        <path className="el-hemi__aisle" d="M100 100 V6" />
        {EMPTY_SEATS.map((s, i) => (
          <circle key={i} className="el-seat el-seat--open" cx={r2(s.x)} cy={r2(s.y)} r={r2(s.r)} />
        ))}
      </svg>
      <figcaption className="el-hemi__cap">
        {t('site.chamber.empty', {
          defaultValue: 'No chamber tallies yet. The seats fill in here as soon as the count publishes them.',
        })}
      </figcaption>
    </figure>
  );
}
