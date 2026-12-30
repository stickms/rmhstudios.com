import { createFileRoute, notFound } from '@tanstack/react-router';
import SimulationPage from '@/components/rmhtech/pages/SimulationPage';
import { isSimulationId } from '@/lib/adaptive-intelligence/simulations';
import { SIMULATION_HEAD } from '@/lib/adaptive-intelligence/simulations.head';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head reads its English title and summary from lib/adaptive-intelligence/simulations.head.ts,
// not from the page's translated data: what a route touches outside its component
// lands in the entry bundle every page loads. The page itself is translated.
export const Route = createFileRoute('/adaptive-intelligence/simulations/$simulation')({
  beforeLoad: ({ params }) => {
    if (!isSimulationId(params.simulation)) throw notFound();
  },
  head: ({ params }) => {
    if (!isSimulationId(params.simulation)) return {};
    const path = `/adaptive-intelligence/simulations/${params.simulation}`;
    const { title, description } = SIMULATION_HEAD[params.simulation];
    return {
      meta: buildMeta({
        title: `${title} — Adaptive Intelligence`,
        description,
        path,
        // Each study has its own card in the microsite's look (lib/og/static-cards.ts).
        image: ogCardPath('section', `ai-sim-${params.simulation}`),
      }),
      links: [buildCanonical(path)],
    };
  },
  component: Simulation,
});

function Simulation() {
  const { simulation: id } = Route.useParams();
  return isSimulationId(id) ? <SimulationPage key={id} id={id} /> : null;
}
