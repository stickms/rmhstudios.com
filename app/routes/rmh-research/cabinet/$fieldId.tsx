import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import PlatePage from '@/components/rmh-research/PlatePage';
import { fieldMeta } from '@/lib/rmh-research/meta.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { buildMeta, buildCanonical } from '@/lib/seo';
import plateCss from '@/components/rmh-research/pages/plate.css?url';

// The field's name comes from the server, as on the field page: the field table
// would otherwise sit in the client entry for every page (lib/rmh-research/meta.server.ts).
const fetchPlateMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(({ data }) => {
    const meta = fieldMeta(data);
    if (!meta) throw notFound();
    return meta;
  });

/** One field's engraved plate in the cabinet, with its figures and the papers they stand for. */
export const Route = createFileRoute('/rmh-research/cabinet/$fieldId')({
  loader: ({ params }) => fetchPlateMeta({ data: params.fieldId }),
  head: ({ params, loaderData }) => {
    if (!loaderData) return { meta: [{ title: 'The Cabinet of Plates — RMH Research' }] };
    const path = `/rmh-research/cabinet/${params.fieldId}`;
    return {
      meta: buildMeta({
        title: `Plate: ${loaderData.title} — RMH Research`,
        description: `The engraved plate of ${loaderData.title} in the RMH Research cabinet: its figures, what each one draws, and the papers they stand for.`,
        path,
        image: researchCardPath('field', params.fieldId),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: plateCss }],
    };
  },
  component: PlatePage,
});
