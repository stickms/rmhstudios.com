/**
 * RMH Capital, the businesses. x is the company arc, as on the home page, but each business now has a whole stretch
 * of its own: its name, its house brand, what it does, what it offers, and the way in. One line rises through all six
 * stretches (the same arc as the home page, at a larger size), and the rail names the stage under the marker.
 *
 * 1. The lead: the headline and what the six add up to. 2. The arc's own words. 3. Six stations in stage order, each
 *    keeping the id the old in-page links used (`/rmh-capital/businesses#markets`). 4. The close.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { ArcSegment } from './ui/ArcSegment';
import { Cta } from './ui/Cta';

/** The order a company usually meets the businesses: first cheque to last sale. Identical to the home page. */
const STAGES: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

export default function BusinessesPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const businesses = STAGES.map((id) => getBusiness(t, id));
  const last = businesses.length - 1;
  const stageName = (x: number) => businesses[Math.min(last, Math.max(0, Math.floor(x + 1e-6)))]!.name;

  return (
    <Tape axis={{ label: axes.businesses, readout: stageName }}>
      {/* 1. The lead */}
      <Panel
        size="lead"
        className="rc-bizs-lead"
        labelledBy="rc-bizs-title"
        tick={t('nav-businesses', { defaultValue: 'Businesses' })}
      >
        <h1 id="rc-bizs-title" className="rc-t-display rc-shift rc-bizs-h1">
          {t('businesses-headline', { defaultValue: 'Six businesses. One continuous relationship.' })}
        </h1>
        <p className="rc-t-body rc-bizs-lede">
          {t('businesses-lede-businesses-page', {
            defaultValue:
              'Each business leads in its discipline. Together, they let a client raise, grow, advise, transact, and own — every step ordered along the arc a company travels, from first round to public markets and beyond.',
          })}
        </p>
      </Panel>

      {/* 2. The arc's own words */}
      <Panel
        size="read"
        className="rc-bizs-arc-intro"
        labelledBy="rc-bizs-arc-title"
        tick={t('hb-biz-arc-eyebrow', { defaultValue: 'The arc a company travels' })}
      >
        <h2 id="rc-bizs-arc-title" className="rc-t-title rc-bizs-arc-title">
          {t('hb-biz-arc-title', { defaultValue: 'From the first cheque to the last sale.' })}
        </h2>
        <p className="rc-t-body rc-bizs-arc-lede">
          {t('hb-biz-arc-lede', {
            defaultValue:
              'A company usually meets our businesses in this order. Nothing obliges it to; each step is a mandate we have to win. The advantage is only that we have been in the room for the others.',
          })}
        </p>
      </Panel>

      {/* 3. The six stations */}
      {businesses.map((b, i) => (
        <Panel
          key={b.id}
          id={b.id}
          size="auto"
          className="rc-bizs-station rc-arc-host"
          labelledBy={`rc-bizs-st-${b.id}`}
          tick={b.motto}
          x={i}
        >
          <ArcSegment index={i} count={businesses.length} />
          <div className="rc-bizs-body rc-drift" style={{ '--rc-drift': '3vw' } as CSSProperties}>
            <div className="rc-bizs-main">
              <h2
                id={`rc-bizs-st-${b.id}`}
                className="rc-t-title rc-bizs-name"
                style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
              >
                {b.name}
              </h2>
              {b.alias ? <p className="rc-bizs-alias">{b.alias}</p> : null}
              <p className="rc-t-small rc-bizs-short">{b.short}</p>
            </div>
            <div className="rc-bizs-side">
              <ul className="rc-bizs-caps rc-t-small">
                {b.capabilities.map((c) => (
                  <li key={c.name}>{c.name}</li>
                ))}
              </ul>
              <Cta to={`/rmh-capital/businesses/${b.id}`} variant="text" className="rc-bizs-enter">
                {t('hb-biz-enter', { defaultValue: 'Enter {{name}}', name: b.alias ?? b.name })}
              </Cta>
            </div>
          </div>
        </Panel>
      ))}

      {/* 4. The close */}
      <Panel
        size="read"
        className="rc-bizs-close"
        labelledBy="rc-bizs-close-title"
        tick={t('ax-businesses-tick-close', { defaultValue: 'Where you are on the arc' })}
      >
        <h2 id="rc-bizs-close-title" className="rc-t-display rc-bizs-close-title">
          {t('cta-headline', { defaultValue: 'The advantage is in the connections.' })}
        </h2>
        <p className="rc-t-body rc-bizs-close-desc">
          {t('cta-desc', {
            defaultValue:
              'A founder we back through venture can become a banking client, an advisory client, and a co-investment partner over a decade. Talk to us about where you are on the arc.',
          })}
        </p>
        <div className="rc-actions rc-bizs-close-actions">
          <Cta to="/rmh-capital/contact">
            {t('cta-link-businesses-page', { defaultValue: 'Start a conversation' })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
