import { OptimizationHero } from './OptimizationHero';
import { OptimizationRuntimeSections } from './OptimizationRuntimeSections';
import { OptimizationResultSections } from './OptimizationResultSections';
import { OptimizationClosingSections } from './OptimizationClosingSections';

/**
 * /rmh-research/reports/optimization — a report describing how RMH Studios makes the app fast, from runtime to
 * build/deploy. Every number below is real and measured: the runtime wins come from the shipped router config + perf
 * commits, and the build/deploy figures come from the profiled audits in docs/opti/*.
 *
 * It sits inside the RMH Research layout (bar, footer, vellum, Playfair, Spectral and Courier Prime) and is styled by
 * `components/rmh-research/pages/optimization.css` (prefix `op-`), linked by its route. Content renders in full on the
 * server; the one motion is the chronograph's sweep, once, and none under reduced motion.
 */
export function OptimizationPage() {
  return (
    <div className="op">
      <OptimizationHero />
      <OptimizationRuntimeSections />
      <OptimizationResultSections />
      <OptimizationClosingSections />
    </div>
  );
}

export default OptimizationPage;
