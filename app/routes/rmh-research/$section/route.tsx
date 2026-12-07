import { createFileRoute, notFound } from '@tanstack/react-router';
import SectionPage from '@/components/rmh-research/SectionPage';
import { isSectionId, type SectionId } from '@/lib/rmh-research/params';
import { staticCardImageFor } from '@/lib/og/static-card-index';
import { buildMeta, buildCanonical } from '@/lib/seo';
import cabinetCss from '@/components/rmh-research/pages/cabinet.css?url';
// Forum (Roman inscription capitals) sets the brass labels and is loaded by the cabinet only (see lib/fonts/self-hosted.ts).
import forumCss from '@/app/fonts/rmh-research-cabinet.css?url';
import forumLatin from '@/app/fonts/vendor/@fontsource/forum/files/forum-latin-400-normal.woff2?url';
import academyCss from '@/components/rmh-research/pages/academy.css?url';
// Charis SIL sets the academy's chronicle; loaded by the academy only.
import charisCss from '@/app/fonts/rmh-research-academy.css?url';
import charis400 from '@/app/fonts/vendor/@fontsource/charis-sil/files/charis-sil-latin-400-normal.woff2?url';
import charis700 from '@/app/fonts/vendor/@fontsource/charis-sil/files/charis-sil-latin-700-normal.woff2?url';
import methodsCss from '@/components/rmh-research/pages/methods.css?url';
// Saira Stencil One letters the stamps and the title; loaded by the methods page only.
import stencilCss from '@/app/fonts/rmh-research-methods.css?url';
import stencilLatin from '@/app/fonts/vendor/@fontsource/saira-stencil-one/files/saira-stencil-one-latin-400-normal.woff2?url';
import colophonCss from '@/components/rmh-research/pages/colophon.css?url';
// Roboto Flex (width and weight axes) sets the colophon. The css of the other pages' faces is linked by the page itself (a lazy chunk),
// so a specimen can ask for them; no file is fetched until a sample using it scrolls into view.
import flexCss from '@/app/fonts/rmh-research-colophon.css?url';
import flexLatin from '@/app/fonts/vendor/@fontsource-variable/roboto-flex/files/roboto-flex-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

/**
 * The academy's section pages (`SECTION_IDS`): its history, its methods and
 * peer review, the cabinet of plates and the colophon, in one route record.
 * The static routes beside it (archive, fields, authors, r-index, psychology)
 * win their own paths; anything else that is not a section is a not-found page
 * inside the site.
 */
const META: Record<SectionId, { title: string; description: string }> = {
  academy: {
    title: 'The Academy — RMH Research',
    description:
      'The history of RMH Research, year by year from the archive: when each field opened, how the papers grew, and the results that travelled furthest.',
  },
  methods: {
    title: 'Methods & Peer Review — RMH Research',
    description:
      'How a paper enters the RMH Research archive: submission, review by two referees from outside the field, the rules every reference must keep, and how the r-index is computed.',
  },
  cabinet: {
    title: 'The Cabinet of Plates — RMH Research',
    description: 'Twelve engraved plates, one for each field RMH Research publishes in, with the figures each one draws.',
  },
  colophon: {
    title: 'Colophon — RMH Research',
    description: 'How the RMH Research site is set and built: its faces, its palette, its ornament and its motion.',
  },
};

export const Route = createFileRoute('/rmh-research/$section')({
  beforeLoad: ({ params }) => {
    if (!isSectionId(params.section)) throw notFound();
  },
  head: ({ params }) => {
    if (!isSectionId(params.section)) return { meta: [{ title: 'RMH Research' }] };
    const path = `/rmh-research/${params.section}`;
    const m = META[params.section];
    return {
      meta: buildMeta({ title: m.title, description: m.description, path, image: staticCardImageFor('rmh-research') }),
      links:
        params.section === 'cabinet'
          ? [buildCanonical(path), { rel: 'stylesheet', href: forumCss }, preloadFont(forumLatin), { rel: 'stylesheet', href: cabinetCss }]
          : params.section === 'academy'
            ? [buildCanonical(path), { rel: 'stylesheet', href: charisCss }, preloadFont(charis700), preloadFont(charis400), { rel: 'stylesheet', href: academyCss }]
            : params.section === 'methods'
              ? [buildCanonical(path), { rel: 'stylesheet', href: stencilCss }, preloadFont(stencilLatin), { rel: 'stylesheet', href: methodsCss }]
              : params.section === 'colophon'
                ? [buildCanonical(path), { rel: 'stylesheet', href: flexCss }, preloadFont(flexLatin), { rel: 'stylesheet', href: colophonCss }]
                : [buildCanonical(path)],
    };
  },
  component: SectionPage,
});
