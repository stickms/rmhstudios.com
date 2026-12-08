/**
 * The journey's businesses chapter (Journey.tsx), at /rmh-capital/businesses. x is the company arc: the six
 * businesses in the order a company usually meets them, from the first cheque to the last sale.
 *
 * 1. The lead: the chapter's one statement and the paragraph that explains the order. It is as wide as the screen
 *    less the stack's aside, so at rest the lead and the aside share the screen.
 * 2. "Our businesses": one `scenes` stack. Its pinned aside holds the 3D company arc, which rides the stack's run and
 *    raises the business on the reading line, and the stack's index. Its six items are the businesses, each one
 *    window tall: a picture of the business at work beside its name, house brand, one line, what it offers and the
 *    link to its page. Each item keeps the id the old links use (`/rmh-capital/businesses#markets`), and the name
 *    carries the business's view-transition name (once in the journey).
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { getBusiness } from '../content/businesses';
import type { BusinessId } from '../content/businesses';
import type { CapT } from '../content/t';
import { Ink } from '../ink/Ink';
import { ArcRibbon } from '../scene/arc/ArcRibbon';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { Stack, StackItem } from '../tape/Stack';
import { useTapeState } from '../tape/store';
import { Cta } from '../ui/Cta';
import { Plate } from '../ui/Plate';
import type { PlateName } from '../ui/plates';

/** The order a company usually meets the businesses: first cheque to last sale. */
const STAGES: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/** The stack's id: the arc rides its run. */
export const BUSINESSES_STACK_ID = 'our-businesses';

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

export function BusinessesChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const businesses = STAGES.map((id) => getBusiness(t, id));
  const last = businesses.length - 1;
  const stageName = (x: number) => businesses[Math.min(last, Math.max(0, Math.floor(x + 1e-6)))]!.name;
  const current = useTapeState((s) => s.stacks[BUSINESSES_STACK_ID]?.current ?? 0);
  const stackName = t('ax-businesses-stack', { defaultValue: 'Our businesses' });

  return (
    <Chapter
      id="businesses"
      path="/rmh-capital/businesses"
      label={t('nav-businesses', { defaultValue: 'Businesses' })}
      axis={{ label: axes.businesses, readout: stageName }}
    >
      {/* 1. The lead */}
      <Panel
        className="rc-bizs-lead"
        labelledBy="rc-bizs-title"
        tick={t('nav-businesses', { defaultValue: 'Businesses' })}
      >
        <Ink as="h2" id="rc-bizs-title" className="rc-t-display rc-bizs-h">
          {t('businesses-headline', { defaultValue: 'Six businesses. One continuous relationship.' })}
        </Ink>
        <p className="rc-t-body rc-bizs-lede">
          <strong>{t('hb-biz-arc-title', { defaultValue: 'From the first cheque to the last sale.' })}</strong>{' '}
          {t('ax-businesses-lede', {
            defaultValue:
              'A company usually meets our businesses in this order, and nothing obliges it to: each step is a mandate we have to win. A founder we back through venture can become a banking client, an advisory client and a co-investment partner over a decade.',
          })}
        </p>
      </Panel>

      {/* 2. Our businesses */}
      <Stack
        id={BUSINESSES_STACK_ID}
        variant="scenes"
        className="rc-bizs-stack"
        labelledBy="rc-bizs-stack-title"
        tick={stackName}
        x={0}
        aside={
          <>
            <Ink as="h2" id="rc-bizs-stack-title" className="rc-t-title rc-bizs-stack-h">
              {stackName}
            </Ink>
            <div className="rc-bizs-arc">
              <ArcRibbon stackId={BUSINESSES_STACK_ID} current={current} span={3.2} />
            </div>
          </>
        }
      >
        {businesses.map((b, i) => (
          <StackItem
            key={b.id}
            id={b.id}
            tick={b.name}
            x={i}
            labelledBy={`rc-bizs-name-${b.id}`}
            className="rc-bizs-item"
          >
            <Plate
              name={`gen-${b.id}` as PlateName}
              alt={plateAlt(t, b.id)}
              sizes="(min-width: 820px) 30vw, 92vw"
              className="rc-bizs-plate"
            />
            <div className="rc-bizs-text">
              <h3
                id={`rc-bizs-name-${b.id}`}
                className="rc-t-title rc-bizs-name"
                style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
              >
                {b.name}
              </h3>
              {b.alias ? <p className="rc-t-small rc-bizs-alias">{b.alias}</p> : null}
              <p className="rc-t-body rc-bizs-short">{b.short}</p>
              <ul
                className="rc-t-small rc-bizs-caps"
                aria-label={t('ax-businesses-caps', { defaultValue: 'What {{name}} offers', name: b.name })}
              >
                {b.capabilities.map((c) => (
                  <li key={c.name}>{c.name}</li>
                ))}
              </ul>
              <Cta to={`/rmh-capital/businesses/${b.id}`} variant="line" className="rc-bizs-open">
                {t('ax-businesses-open', { defaultValue: 'Open {{name}}', name: b.name })}
              </Cta>
            </div>
          </StackItem>
        ))}
      </Stack>
    </Chapter>
  );
}
