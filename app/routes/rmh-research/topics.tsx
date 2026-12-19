import { createFileRoute } from '@tanstack/react-router';
import { lazyPlace } from '@/components/rmh-research/places/lazy-place';
import topicsCss from '@/components/rmh-research/pages/topics.css?url';
import { parseTopicSearch, type TopicSearch } from '@/lib/rmh-research/params';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/topics';

// A member's topic lists: nothing is prefetched on the server, and the page is kept out of search. With a pick in the
// address the page is a place on the silo wall (places/TopicPlace.tsx); without one it is the form. Loaded on demand,
// so neither adds to the router's client entry.
export const Route = createFileRoute('/rmh-research/topics')({
  validateSearch: (search: Record<string, unknown>): TopicSearch => parseTopicSearch(search),
  head: () => ({
    meta: [
      ...buildMeta({
        title: 'Papers on a topic | RMH Research',
        description: 'Find the papers OpenAlex files under a keyword or topic, in any field.',
        path: PATH,
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: topicsCss }],
  }),
  component: lazyPlace(() => import('@/components/rmh-research/TopicsPage')),
});
