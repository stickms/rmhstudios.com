import { Row, Rows, Table } from '@/components/rmh-research/paper/lists';
import { useNumber } from '@/components/rmh-research/shared';
import { DEPLOY_STEPS, MEASURE, MILESTONES } from './optimization-data';
import { OpPart } from './OptimizationRuntimeSections';

export function OptimizationResultSections() {
  const num = useNumber();
  return (
    <>
      <OpPart
        id="opt-deploy"
        label="Getting it live"
        title="From commit to production, quickly."
        sub="Shipping a fix fast is part of performance too. The deploy is a cache-aware, mostly-parallel pipeline."
      >
        <Rows ordered numbered>
          {DEPLOY_STEPS.map((s, i) => (
            <Row key={s.title} n={num(i + 1)}>
              <h3 className="pp-opt-h3">{s.title}</h3>
              <p className="pp-opt-text">{s.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-milestones"
        label="Measured over time"
        title="We optimize against numbers."
        sub="Not vibes — profiles. A few of the wins we’ve booked, with the before and after."
      >
        <Table
          caption="Performance improvements with their before and after measurements."
          columns={[
            { key: 'metric', label: 'Improvement' },
            { key: 'before', label: 'Before' },
            { key: 'after', label: 'After' },
            { key: 'result', label: 'Result' },
          ]}
          rows={MILESTONES.map((m) => ({ metric: m.metric, before: m.before, after: <b>{m.after}</b>, result: m.result }))}
          rowHeader
        />
      </OpPart>

      <OpPart
        id="opt-measure"
        label="How we know"
        title="Measured, not guessed."
        sub="You can’t improve what you don’t watch — so we watch, in production and in the pipeline."
      >
        <Rows>
          {MEASURE.map((m) => (
            <Row key={m.text}>
              <p className="pp-opt-text">{m.text}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>
    </>
  );
}
