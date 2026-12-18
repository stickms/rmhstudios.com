import { useTranslation } from 'react-i18next';
import { Row, Rows, Table } from '@/components/rmh-research/paper/lists';
import { useNumber } from '@/components/rmh-research/shared';
import { getDeploySteps, getMeasure, getMilestones } from './optimization-data';
import { OpPart } from './OptimizationRuntimeSections';

export function OptimizationResultSections() {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  return (
    <>
      <OpPart
        id="opt-deploy"
        label={t('pp-opt-note-deploy', { defaultValue: 'Getting it live' })}
        sub={t('pp-opt-sub-deploy', {
          defaultValue: 'Shipping a fix fast is part of performance too. The deploy is a cache-aware, mostly parallel pipeline.',
        })}
      >
        <Rows ordered numbered>
          {getDeploySteps(t).map((s, i) => (
            <Row key={s.title} n={num(i + 1)}>
              <h3 className="pp-opt-h3">{s.title}</h3>
              <p className="pp-opt-text">{s.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-milestones"
        label={t('pp-opt-note-milestones', { defaultValue: 'Measured over time' })}
        sub={t('pp-opt-sub-milestones', {
          defaultValue: 'We work from profiles. These are a few of the wins we’ve booked, with the before and after.',
        })}
      >
        <Table
          caption={t('pp-opt-ms-caption', { defaultValue: 'Performance improvements with their before and after measurements.' })}
          columns={[
            { key: 'metric', label: t('pp-opt-ms-th-metric', { defaultValue: 'Improvement' }) },
            { key: 'before', label: t('pp-opt-ms-th-before', { defaultValue: 'Before' }) },
            { key: 'after', label: t('pp-opt-ms-th-after', { defaultValue: 'After' }) },
            { key: 'result', label: t('pp-opt-ms-th-result', { defaultValue: 'Result' }) },
          ]}
          rows={getMilestones(t).map((m) => ({ metric: m.metric, before: m.before, after: <b>{m.after}</b>, result: m.result }))}
          rowHeader
        />
      </OpPart>

      <OpPart
        id="opt-measure"
        label={t('pp-opt-note-measure', { defaultValue: 'How we know' })}
        sub={t('pp-opt-sub-measure', {
          defaultValue: 'You can’t improve what you don’t watch, so we watch, in production and in the pipeline.',
        })}
      >
        <Rows>
          {getMeasure(t).map((m) => (
            <Row key={m.id}>
              <p className="pp-opt-text">{m.text}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>
    </>
  );
}
