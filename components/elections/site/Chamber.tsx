/**
 * The chambers as parliament hemicycles, and the overview's pinned scene that
 * walks through them.
 *
 * `Hemicycle` draws one body's seats (lib/elections/hemicycle.ts) from the live
 * snapshot: once votes are in, the seats held or won; before that, today's
 * control if the feed has it, else the seats not up plus the race ratings.
 *
 * `ChamberScene`: server HTML, phones, short windows and reduced motion get the
 * hemicycles stacked, complete. On a screen with room (`PIN_QUERY`) the scene
 * pins and scrolling deals the seats, Democrats in from the left, Republicans
 * from the right, one chamber after the next. The figures stay live: a poll
 * re-renders the seat colours under the same circles.
 */
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChamberControl, Office, Party, Race } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import { ratingLean } from '@/lib/elections/summary';
import { HEMI_VIEWBOX, dealSeats, hemicycleSeats } from '@/lib/elections/hemicycle';
import { useGsapScope } from '../motion/useGsapScope';
import { PIN_QUERY, barOffset } from '../motion/prefers';
import { Laurel } from './ornament';

const r2 = (n: number) => Math.round(n * 100) / 100;
const ORDER: Office[] = ['president', 'senate', 'house', 'governor'];

type Basis = 'results' | 'current' | 'rated';

export function chamberShown(c: ChamberControl, live: boolean, races: Race[]): { basis: Basis; seats: Record<Party, number> } {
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
          <circle
            key={i}
            className={`el-seat el-seat--${dealt[i] ?? 'open'}`}
            cx={r2(s.x)}
            cy={r2(s.y)}
            r={r2(s.r)}
          />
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
            <Laurel className="el-hemi__laurel" />
            <span className="el-hemi__need">
              {c.toWin}
              <small>
                {isEv ? t('site.chamber.toWinEv', { defaultValue: 'to win' }) : t('site.chamber.toWin', { defaultValue: 'for control' })}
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
                party: c.controlledBy === 'DEM' ? 'Democratic' : c.controlledBy === 'GOP' ? 'Republican' : 'Independent',
              })}`
            : ''}
        </span>
      </figcaption>
    </figure>
  );
}

export function ChamberScene({
  chambers,
  live,
  races,
}: {
  chambers: Partial<Record<Office, ChamberControl>>;
  live: boolean;
  races: Race[];
}) {
  const list = ORDER.flatMap((o) => (chambers[o] ? [chambers[o] as ChamberControl] : []));
  const key = list.map((c) => `${c.office}:${c.total}`).join('|');
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLDivElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      if (!root || reduced || !list.length) return;
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        const steps = Array.from(root.querySelectorAll<HTMLElement>('.el-scene__step'));
        root.classList.add('is-pinned');
        setPinned(true);
        gsap.set(steps.slice(1), { autoAlpha: 0 });
        let last = 0;
        const tl = gsap.timeline({
          defaults: { ease: 'none' },
          scrollTrigger: {
            trigger: root,
            start: () => `top top+=${barOffset()}`,
            end: () => `+=${steps.length * 90}%`,
            scrub: 0.6,
            pin: true,
            anticipatePin: 1,
            invalidateOnRefresh: true,
            onUpdate: (self) => {
              const idx = Math.min(steps.length - 1, Math.floor(self.progress * steps.length * 0.999));
              if (idx !== last) {
                last = idx;
                setCurrent(idx);
              }
            },
          },
        });
        steps.forEach((step, i) => {
          const seats = step.querySelectorAll('.el-seat');
          if (i > 0) {
            tl.to(steps[i - 1]!, { autoAlpha: 0, y: -24, duration: 0.15 }, i - 0.15);
            tl.fromTo(step, { autoAlpha: 0, y: 24 }, { autoAlpha: 1, y: 0, duration: 0.15 }, i - 0.15);
          }
          tl.from(seats, { scale: 0, transformOrigin: '50% 50%', duration: 0.5, stagger: { amount: 0.3, from: 'edges' } }, i);
          tl.from(step.querySelectorAll('.el-hemi__cap > *'), { y: 16, autoAlpha: 0, duration: 0.2, stagger: 0.05 }, i + 0.1);
        });
        tl.to({}, { duration: 0.3 });
        return () => {
          root.classList.remove('is-pinned');
          setPinned(false);
          setCurrent(0);
        };
      });
      return () => mm.revert();
    },
    [key],
  );
  if (!list.length) return <EmptyChamber />;
  return (
    <div ref={ref} className="el-scene">
      <div className="el-scene__stage">
        {list.map((c, i) => (
          <div
            key={c.office}
            className="el-scene__step"
            {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
          >
            <Hemicycle c={c} live={live} races={races.filter((r) => r.office === c.office)} />
          </div>
        ))}
      </div>
      {pinned ? (
        <ol className="el-scene__dots" aria-hidden>
          {list.map((c, i) => (
            <li key={c.office} data-on={i === current ? '' : undefined}>
              {OFFICE_NAME[c.office]}
            </li>
          ))}
        </ol>
      ) : null}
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
