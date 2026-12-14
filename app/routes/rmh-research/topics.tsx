import { createFileRoute } from '@tanstack/react-router';
import TopicsPage from '@/components/rmh-research/TopicsPage';
import topicsCss from '@/components/rmh-research/pages/topics.css?url';
import { parseTopicSearch, type TopicSearch } from '@/lib/rmh-research/params';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/topics';

// A member's topic lists: nothing is prefetched on the server, and the page is kept out of search.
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
  component: TopicsPage,
});
