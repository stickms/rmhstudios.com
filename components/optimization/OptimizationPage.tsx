import { SheetBody } from '@/components/rmh-research/paper/Sheet';
import { OptimizationClosingSections } from './OptimizationClosingSections';
import { OptimizationHero } from './OptimizationHero';
import { OptimizationResultSections } from './OptimizationResultSections';
import { OptimizationRuntimeSections } from './OptimizationRuntimeSections';

/**
 * /rmh-research/reports/optimization — a report describing how RMH Studios makes the app fast, from runtime to
 * build/deploy. Every number below is real and measured: the runtime wins come from the shipped router config + perf
 * commits, and the build/deploy figures come from the profiled audits in docs/opti/*.
 *
 * It is a record sheet on the paper kit (plan 5.14): a placard, then the report's own parts named in the margin, styled
 * by `components/rmh-research/pages/optimization.css` (prefix `pp-opt-`), linked by its route. Content renders in full
 * on the server and nothing on it moves.
 */
export function OptimizationPage() {
  return (
    <SheetBody>
      <OptimizationHero />
      <OptimizationRuntimeSections />
      <OptimizationResultSections />
      <OptimizationClosingSections />
    </SheetBody>
  );
}

export default OptimizationPage;
