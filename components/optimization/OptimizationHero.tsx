import { Crumbs, Arrow } from '@/components/rmh-research/shared';
import { Chronograph } from './Chronograph';
import { STATS } from './optimization-runtime-data';

/** "292 KB" becomes the numeral "292" and the unit "KB"; "40–110 s" keeps its range as the numeral. */
export function splitStat(num: string): { value: string; unit: string } {
  const m = /^([~\d.,–-]+)\s*(.*)$/.exec(num);
  return m ? { value: m[1]!, unit: m[2]! } : { value: num, unit: '' };
}

export function OptimizationHero() {
  return (
    <>
      <header className="op-head" aria-labelledby="opt-title">
        <Crumbs items={[{ label: 'Archive', to: '/rmh-research/archive' }, { label: 'Speed' }]} />
        <p className="kicker op-kicker">Speed &amp; optimization</p>
        <h1 className="op-h1 settle-title" id="opt-title">
          Speed you can <em>feel.</em>
        </h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="op-lede">
          Fast isn’t a setting we flipped on — it’s hundreds of small decisions, from the first byte the server sends to the last
          second of a deploy. Here’s how we keep RMH Studios quick.
        </p>
        <div className="actions">
          <a className="btn" href="#opt-runtime">
            How it stays fast
            <Arrow />
          </a>
          <a className="btn-quiet" href="#opt-milestones">
            The measured wins
          </a>
        </div>
      </header>

      {/* ─── The chronograph: the four figures, read off their dials ─── */}
      <section className="op-chrono" aria-label="Performance at a glance">
        <Chronograph />
        <dl className="op-readouts">
          {STATS.map((s) => {
            const { value, unit } = splitStat(s.num);
            return (
              <div key={s.label}>
                <dt>{s.label}</dt>
                <dd>
                  <span className="op-num">{value}</span>
                  {unit ? <span className="op-unit">{unit}</span> : null}
                </dd>
              </div>
            );
          })}
        </dl>
      </section>

      <section className="op-statement" aria-labelledby="opt-statement-title">
        <div className="op-wrap">
          <p className="kicker op-label">The philosophy</p>
          <h2 id="opt-statement-title" className="op-h2 op-h2--statement">
            Every millisecond <em>is a decision.</em>
          </h2>
        </div>
      </section>
    </>
  );
}
