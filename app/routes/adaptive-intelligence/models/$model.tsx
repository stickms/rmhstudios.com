import { createFileRoute, notFound } from '@tanstack/react-router';
import ModelPage from '@/components/rmhtech/pages/ModelPage';
import { MODEL_HEAD, isModelId } from '@/lib/adaptive-intelligence/models';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-model.css?url';
import funnelLatin from '@/app/fonts/vendor/@fontsource-variable/funnel-display/files/funnel-display-latin-wght-normal.woff2?url';

// The head reads its English title and summary from lib/adaptive-intelligence/models.ts,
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
        image: '/brand/adaptive-intelligence-og.png',
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: fontsCss }, preloadFont(funnelLatin)],
    };
  },
  component: Model,
});

function Model() {
  const { model: id } = Route.useParams();
  return isModelId(id) ? <ModelPage key={id} id={id} /> : null;
}
