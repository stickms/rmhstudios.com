import { createFileRoute, notFound } from '@tanstack/react-router';
import { ModelPage } from '@/components/rmh-cars/ModelPage';
import modelCss from '@/components/rmh-cars/pages/model.css?url';
import { MODEL_HEAD, isModelSlug } from '@/lib/rmh-cars/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

export const Route = createFileRoute('/rmh-cars/models/$model')({
  beforeLoad: ({ params }) => {
    if (!isModelSlug(params.model)) throw notFound();
  },
  head: ({ params }) => {
    if (!isModelSlug(params.model)) return {};
    const path = `/rmh-cars/models/${params.model}`;
    const [title, description] = MODEL_HEAD[params.model];
    return {
      meta: buildMeta({ title: `${title} | RMH Cars`, description, path, image: ogCardPath('section', 'cars') }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: modelCss }],
    };
  },
  component: Model,
});

function Model() {
  const { model } = Route.useParams();
  // Keyed, so model -> model navigation rebuilds the poster (palette, ghost, scroll progress) from scratch.
  return isModelSlug(model) ? <ModelPage key={model} slug={model} /> : null;
}
