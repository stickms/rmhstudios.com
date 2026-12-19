import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import FieldPlace from '@/components/rmh-research/places/FieldPlace';
import { ResearchNotFoundPage } from '@/components/rmh-research/StatusPage';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
import { fieldMeta } from '@/lib/rmh-research/meta.server';
import { researchCardPath } from '@/lib/rmh-research/og';
import { buildMeta, buildCanonical } from '@/lib/seo';

// The field table stays on the server: it would otherwise sit in the client entry for every page.
const fetchFieldMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(({ data }) => fieldMeta(data));

export const Route = createFileRoute('/rmh-research/fields/$fieldId')({
  loader: async ({ params }) => {
    const res = await fetchFieldMeta({ data: params.fieldId });
    // The twelve fields of the retired archive, and bare OpenAlex ids, redirect to their field.
    if (res.kind === 'redirect') throw redirect({ to: '/rmh-research/fields/$fieldId', params: { fieldId: res.slug } });
    if (res.kind === 'missing') throw notFound();
    return res.meta;
  },
  head: ({ params, loaderData }) => {
    const path = `/rmh-research/fields/${params.fieldId}`;
    return {
      meta: buildMeta({
        title: loaderData ? `${loaderData.title} | RMH Research` : 'Field | RMH Research',
        description: loaderData?.description ?? 'A field of science on RMH Research.',
        path,
        image: researchCardPath('field', params.fieldId),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: fieldsCss }],
    };
  },
  component: FieldPlace,
  // An address the indexes do not have: the not-found page is a sheet in the same room. Without
  // this the router hands the answer to the layout route, which replaces the layout and the room with it.
  notFoundComponent: ResearchNotFoundPage,
});
