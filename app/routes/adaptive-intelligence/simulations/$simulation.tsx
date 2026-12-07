import { createFileRoute, notFound } from '@tanstack/react-router';
import SimulationPage from '@/components/rmhtech/pages/SimulationPage';
import { SIMULATION_HEAD, isSimulationId } from '@/lib/adaptive-intelligence/simulations';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-simulation.css?url';
import ptMonoLatin from '@/app/fonts/vendor/@fontsource/pt-mono/files/pt-mono-latin-400-normal.woff2?url';

// The head reads its English title and summary from lib/adaptive-intelligence/simulations.ts,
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
        image: '/brand/adaptive-intelligence-og.png',
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: fontsCss }, preloadFont(ptMonoLatin)],
    };
  },
  component: Simulation,
});

function Simulation() {
  const { simulation: id } = Route.useParams();
  return isSimulationId(id) ? <SimulationPage key={id} id={id} /> : null;
}
