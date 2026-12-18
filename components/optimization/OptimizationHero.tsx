import { useTranslation } from 'react-i18next';
import { Bars, Table } from '@/components/rmh-research/paper/lists';
import { Part, SheetRecord } from '@/components/rmh-research/paper/Sheet';
import { ContentsAct, ContentsPart } from '@/components/rmh-research/ReportContents';
import { getOptParts } from './optimization-parts';
import { getStats } from './optimization-runtime-data';

/** "292 KB" becomes the numeral "292" and the unit "KB"; "40–110 s" keeps its range as the numeral. */
export function splitStat(num: string): { value: string; unit: string } {
  const m = /^([~\d.,–-]+)\s*(.*)$/.exec(num);
  return m ? { value: m[1]!, unit: m[2]! } : { value: num, unit: '' };
}

export function OptimizationHero() {
  const { t } = useTranslation('c-rmh-research');
  const parts = getOptParts(t);
  const payloadLabel = t('pp-opt-bars-payload', { defaultValue: 'Client language payload' });
  const stats = getStats(t);
  return (
    <>
      <SheetRecord
        kind={t('pp-report-kind', { defaultValue: 'Report' })}
        title={
          <>
            {t('pp-opt-title-a', { defaultValue: 'Speed you can' })} <em>{t('pp-opt-title-b', { defaultValue: 'feel.' })}</em>
          </>
        }
        lines={[
          t('pp-opt-lede', {
            defaultValue:
              'Speed comes from hundreds of small decisions, from the first byte the server sends to the last second of a deploy. This is how we keep RMH Studios quick.',
          }),
        ]}
        typed={t('pp-opt-typed', { defaultValue: 'Speed & optimization' })}
        actions={<ContentsAct />}
      />

      <ContentsPart items={parts} />

      {/* The four headline figures as one table, and the one pair that is a before and after as bars. */}
      <Part label={parts[0]!.label} id="opt-glance" wide>
        <Table
          caption={t('pp-opt-glance-caption', { defaultValue: 'The four headline figures, each as measured.' })}
          columns={[
            { key: 'value', label: t('pp-opt-glance-th-figure', { defaultValue: 'Figure' }), numeric: true },
            { key: 'label', label: t('pp-opt-glance-th-measure', { defaultValue: 'What it measures' }) },
          ]}
          className="pp-opt-glance"
          rows={stats.map((s) => {
            const { value, unit } = splitStat(s.num);
            return { value: unit ? `${value} ${unit}` : value, label: s.label };
          })}
        />
        <div className="pp-opt-bars">
        <Bars
          layout="across"
          unit="KB"
          labelHeading={t('pp-opt-bars-heading', { defaultValue: 'Measure' })}
          series={[
            { name: t('pp-opt-bars-before', { defaultValue: 'Before: all languages' }), values: [{ label: payloadLabel, value: 866 }] },
            { name: t('pp-opt-bars-after', { defaultValue: 'After: your language only' }), values: [{ label: payloadLabel, value: 292 }] },
          ]}
          caption={t('pp-opt-bars-caption', { defaultValue: 'The eager client payload in kilobytes, both bars on one scale.' })}
        />
        </div>
      </Part>

      <Part label={parts[1]!.label} id="opt-philosophy">
        <p className="pp-opt-statement">
          {t('pp-opt-statement-a', { defaultValue: 'Every millisecond' })} <em>{t('pp-opt-statement-b', { defaultValue: 'is a decision.' })}</em>
        </p>
      </Part>
    </>
  );
}
