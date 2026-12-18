import { useTranslation } from 'react-i18next';
import { Bars, Table } from '@/components/rmh-research/paper/lists';
import { Part, SheetRecord } from '@/components/rmh-research/paper/Sheet';
import { ContentsAct, ContentsPart } from '@/components/rmh-research/ReportContents';
import { OPT_PARTS } from './optimization-parts';
import { STATS } from './optimization-runtime-data';

/** "292 KB" becomes the numeral "292" and the unit "KB"; "40–110 s" keeps its range as the numeral. */
export function splitStat(num: string): { value: string; unit: string } {
  const m = /^([~\d.,–-]+)\s*(.*)$/.exec(num);
  return m ? { value: m[1]!, unit: m[2]! } : { value: num, unit: '' };
}

export function OptimizationHero() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <>
      <SheetRecord
        kind={t('pp-report-kind', { defaultValue: 'Report' })}
        title={
          <>
            Speed you can <em>feel.</em>
          </>
        }
        lines={[
          'Fast isn’t a setting we flipped on — it’s hundreds of small decisions, from the first byte the server sends to the last second of a deploy. Here’s how we keep RMH Studios quick.',
        ]}
        typed="Speed & optimization"
        actions={<ContentsAct />}
      />

      <ContentsPart items={OPT_PARTS} />

      {/* The four headline figures as one table, and the one pair that is a before and after as bars. */}
      <Part label="Performance at a glance" id="opt-glance" wide>
        <Table
          caption="The four headline figures, each as measured."
          columns={[
            { key: 'value', label: 'Figure', numeric: true },
            { key: 'label', label: 'What it measures' },
          ]}
          className="pp-opt-glance"
          rows={STATS.map((s) => {
            const { value, unit } = splitStat(s.num);
            return { value: unit ? `${value} ${unit}` : value, label: s.label };
          })}
        />
        <div className="pp-opt-bars">
        <Bars
          layout="across"
          unit="KB"
          labelHeading="Measure"
          series={[
            { name: 'Before: all languages', values: [{ label: 'Client language payload', value: 866 }] },
            { name: 'After: your language only', values: [{ label: 'Client language payload', value: 292 }] },
          ]}
          caption="The eager client payload in kilobytes, both bars on one scale."
        />
        </div>
      </Part>

      <Part label="The philosophy" id="opt-philosophy">
        <p className="pp-opt-statement">
          Every millisecond <em>is a decision.</em>
        </p>
      </Part>
    </>
  );
}
