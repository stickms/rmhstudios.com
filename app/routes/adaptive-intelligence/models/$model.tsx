import { createFileRoute, notFound } from '@tanstack/react-router';
import ModelPage from '@/components/rmhtech/pages/ModelPage';
import { isModelId } from '@/lib/adaptive-intelligence/models';
import { MODEL_HEAD } from '@/lib/adaptive-intelligence/models.head';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head reads its English title and summary from lib/adaptive-intelligence/models.head.ts,
// not from the page's translated data: what a route touches outside its component
// lands in the entry bundle every page loads. The page itself is translated.
export const Route = createFileRoute('/adaptive-intelligence/models/$model')({
  beforeLoad: ({ params }) => {
    if (!isModelId(params.model)) throw notFound();
  },
  head: ({ params }) => {
    if (!isModelId(params.model)) return {};
    const path = `/adaptive-intelligence/models/${params.model}`;
    const { title, description } = MODEL_HEAD[params.model];
    return {
      meta: buildMeta({
        title: `${title} — Adaptive Intelligence`,
        description,
        path,
        // Each model has its own card in the microsite's look (lib/og/static-cards.ts).
        image: ogCardPath('section', `ai-model-${params.model}`),
      }),
      links: [buildCanonical(path)],
    };
  },
  component: Model,
});

function Model() {
  const { model: id } = Route.useParams();
  return isModelId(id) ? <ModelPage key={id} id={id} /> : null;
}
