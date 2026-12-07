import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Race } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import type { Picks } from '@/lib/elections/predict';
import { stateName } from '@/lib/elections/states';
import { calledCount, marqueeBoxes } from '@/lib/elections/marquee';
import { readMyMap } from './LeaguePanel';
import { ElLink } from './site/Layout';

/**
 * The pools coupon's front step: numbered boxes for the marquee races, each one crossed when it carries a call in the
 * map painted on this device. The way in to the painter is the last line, a real link at 44px.
 */
export function MarqueeCoupon({
  year,
  races,
  offices,
  cycleTitle,
}: {
  year: number;
  races: Race[] | undefined;
  offices: Race['office'][];
  cycleTitle: string;
}) {
  const { t } = useTranslation('c-elections');
  const [picks, setPicks] = useState<Picks>({});
  useEffect(() => setPicks(readMyMap(year)), [year]);
  const boxes = useMemo(() => marqueeBoxes(races, offices), [races, offices]);
  const done = calledCount(boxes, picks);
  return (
    <section className="lg-mq" aria-labelledby="lg-mq-h">
      <p className="lg-mq__run">{cycleTitle}</p>
      <h2 id="lg-mq-h">{t('league.mq.title', { defaultValue: 'Paint your map first' })}</h2>
      <p className="lg-mq__lede">
        {t('league.mq.lede', {
          defaultValue: 'A league scores the map you paint. Cross a box for each marquee race by calling it.',
        })}
      </p>
      <ol className="lg-mq__boxes">
        {boxes.map((b, i) => {
          const pick = b.pickKey ? picks[b.pickKey] : undefined;
          const label = b.state ? stateName(b.state) : OFFICE_NAME[b.office];
          return (
            <li key={b.id} data-x={pick ? '' : undefined}>
              <span className="lg-mq__box" aria-hidden>
                <b>{i + 1}</b>
                {pick ? <em>×</em> : null}
              </span>
              <span className="lg-mq__lab">
                {label}
                {b.state ? <small>{OFFICE_NAME[b.office]}</small> : null}
                <span className="el-sr">
                  {': '}
                  {pick ? t('league.mq.called', { defaultValue: 'called' }) : t('league.mq.open', { defaultValue: 'not called yet' })}
                </span>
              </span>
            </li>
          );
        })}
      </ol>
      <p className="lg-mq__tally" aria-live="polite">
        {t('league.mq.tally', { defaultValue: '{{done}} of {{total}} called', done, total: boxes.length })}
      </p>
      <ElLink section="forecast" className="lg-mq__go">
        {t('league.mq.go', { defaultValue: 'Paint or change your map' })}
        <span aria-hidden> →</span>
      </ElLink>
    </section>
  );
}
