/**
 * The journey's businesses chapter (Journey.tsx), at /rmh-capital/businesses: the company arc, the six businesses in
 * the order a company usually meets them, from the first check to the final sale.
 *
 * Six panels side by side, each a third of a screen wide (a desktop screen shows three, so the chapter is two
 * screens; a phone shows one). One curve rises through all six, drawn one stretch per panel (ui/ArcSegment: emerald to
 * cobalt, a station in the middle of each panel, a hairline from the station to the panel's picture). Every panel is
 * built the same: the picture (the business's own plate, one size), its name, one line (b.short, which carries the
 * brand) and the link to its page. Each keeps the id the old links use (#markets and the rest) and reads
 * out its business by x; the name carries the business's view-transition name (once in the journey). The chapter's
 * title, "Our businesses", sits in the first panel's band, above the low end of the curve.
 *
 * One ball rides the line (journey/businesses/ArcBall): its place follows the tape's position, so it sits on the
 * first station at the chapter's first rest and on the last at its second. On a desktop only those two are stops
 * (panels 1, 2, 4 and 5 are read at them); on a phone every panel is one.
 */
import { useSyncExternalStore } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { getBusiness } from '../content/businesses';
import type { BusinessId } from '../content/businesses';
import type { CapT } from '../content/t';
import { Ink } from '../ink/Ink';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { ArcSegment } from '../ui/ArcSegment';
import { Cta } from '../ui/Cta';
import { Plate } from '../ui/Plate';
import type { PlateName } from '../ui/plates';
import { ArcBall } from './businesses/ArcBall';

/** The order a company usually meets the businesses: first check to last sale. */
const STAGES: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/** What each business's picture shows (public/rmh-capital/plates/CREDITS.md). */
function plateAlt(t: CapT, id: BusinessId): string {
  switch (id) {
    case 'venture-capital':
      return t('ax-businesses-plate-venture-capital', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Investors and founders around a table in a glass meeting room while one founder presents a chart on a screen.',
      });
    case 'corporate-banking':
      return t('ax-businesses-plate-corporate-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers in suits meeting clients at desks and talking in small groups in an open office with glass partitions.',
      });
    case 'investment-banking':
      return t('ax-businesses-plate-investment-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers and lawyers around a boardroom table covered in papers, two of them shaking hands across it, with a city skyline behind the glass.',
      });
    case 'markets':
      return t('ax-businesses-plate-markets', {
        ns: 'c-rmh-capital',
        defaultValue:
          'A crowded trading floor: traders at rows of screens, several on the phone, two standing with their arms raised.',
      });
    case 'management-consulting':
      return t('ax-businesses-plate-management-consulting', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Four consultants standing at a whiteboard of charts, one pointing, with colleagues at laptops behind them.',
      });
    case 'private-equity':
      return t('ax-businesses-plate-private-equity', {
        ns: 'c-rmh-capital',
        defaultValue: 'Four investors in suits and hard hats walking through a factory with the plant manager.',
      });
  }
}


/** A desktop screen (1000px and up) shows three businesses; a phone shows one. The server renders the desktop's. */
const DESKTOP = '(min-width: 1000px)';
const subscribe = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(DESKTOP);
  q.addEventListener('change', cb);
  return () => q.removeEventListener('change', cb);
};
const isDesktop = () =>
  typeof window === 'undefined' || typeof window.matchMedia !== 'function' || window.matchMedia(DESKTOP).matches;
const always = () => true;

export function BusinessesChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const desktop = useSyncExternalStore(subscribe, isDesktop, always);
  const businesses = STAGES.map((id) => getBusiness(t, id));
  const segments = businesses.length - 1;
  const stageName = (x: number) => businesses[Math.min(segments, Math.max(0, Math.floor(x + 1e-6)))]!.name;

  return (
    <Chapter
      id="businesses"
      path="/rmh-capital/businesses"
      label={t('nav-businesses', { defaultValue: 'Businesses' })}
      axis={{ label: axes.businesses, readout: stageName }}
      className="rc-bizs"
    >
      {businesses.map((b, i) => (
        <Panel
          key={b.id}
          id={b.id}
          tick={b.name}
          x={i}
          // A desktop screen holds three businesses: the screens rest on the first and the fourth. A phone rests on each.
          stop={desktop ? i % 3 === 0 : true}
          rest="edge"
          labelledBy={`rc-bizs-name-${b.id}`}
          className="rc-bizs-item"
        >
          <ArcSegment index={i} count={segments}>
            {i === 0 ? <ArcBall count={segments} /> : null}
          </ArcSegment>
          {i === 0 ? (
            <div className="rc-bizs-title">
              <Ink as="h2" id="rc-bizs-title" className="rc-t-section">
                {t('ax-businesses-title-r4', { defaultValue: 'Our businesses' })}
              </Ink>
            </div>
          ) : null}
          <div className="rc-bizs-body">
            <Plate
              name={`gen-${b.id}` as PlateName}
              alt={plateAlt(t, b.id)}
              sizes="(min-width: 1000px) 30vw, 92vw"
              loading="eager"
              className="rc-bizs-plate"
            />
            <h3
              id={`rc-bizs-name-${b.id}`}
              className="rc-t-title rc-bizs-name"
              style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
            >
              {b.name}
            </h3>
            <p className="rc-t-body rc-bizs-short">{b.short}</p>
            <Cta to={`/rmh-capital/businesses/${b.id}`} variant="line" className="rc-bizs-open">
              {t('ax-businesses-open', { defaultValue: 'Open {{name}}', name: b.name })}
            </Cta>
          </div>
        </Panel>
      ))}
    </Chapter>
  );
}
