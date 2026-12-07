import { DEPLOY_STEPS, MEASURE, MILESTONES } from './optimization-data';
import { OpHead } from './OptimizationRuntimeSections';

export function OptimizationResultSections() {
  return (
    <>
      <section className="op-sec op-sec--inset" aria-labelledby="opt-deploy-title">
        <div className="op-wrap">
          <OpHead
            id="opt-deploy-title"
            label="Getting it live"
            title="From commit to production, quickly."
            sub="Shipping a fix fast is part of performance too. The deploy is a cache-aware, mostly-parallel pipeline."
          />
          <ol className="op-steps">
            {DEPLOY_STEPS.map((s, i) => (
              <li className="op-step" key={s.title}>
                <span className="op-step-no num">{i + 1}</span>
                <div>
                  <h3 className="op-h3">{s.title}</h3>
                  <p>{s.body}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      </section>

      {/* ─── The lap table ────────────────────────────────────────────── */}
      <section id="opt-milestones" className="op-sec" aria-labelledby="opt-milestones-title">
        <div className="op-wrap">
          <OpHead id="opt-milestones-title" label="Measured over time" title="We optimize against numbers." sub="Not vibes — profiles. A few of the wins we’ve booked, with the before and after." />
          <div className="op-table-wrap" role="region" aria-labelledby="opt-milestones-title" tabIndex={0}>
            <table className="op-table">
              <caption className="op-sr">Performance improvements with their before and after measurements.</caption>
              <thead>
                <tr>
                  <th scope="col">Improvement</th>
                  <th scope="col">Before</th>
                  <th scope="col">After</th>
                  <th scope="col">Result</th>
                </tr>
              </thead>
              <tbody>
                {MILESTONES.map((m) => (
                  <tr key={m.metric}>
                    <th scope="row">{m.metric}</th>
                    <td>{m.before}</td>
                    <td className="op-after">{m.after}</td>
                    <td>
                      <span className="op-delta" aria-hidden="true">▼ </span>
                      {m.result}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="op-sec op-sec--inset" aria-labelledby="opt-measure-title">
        <div className="op-wrap">
          <OpHead id="opt-measure-title" label="How we know" title="Measured, not guessed." sub="You can’t improve what you don’t watch — so we watch, in production and in the pipeline." />
          <ul className="op-list">
            {MEASURE.map((m) => (
              <li key={m.text}>{m.text}</li>
            ))}
          </ul>
        </div>
      </section>
    </>
  );
}
