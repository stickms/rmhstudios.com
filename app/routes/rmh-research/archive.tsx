import { createFileRoute, redirect } from '@tanstack/react-router';

// The fictional house archive this address held is retired; a search across the live index replaced it. An old
// link keeps its query.
export const Route = createFileRoute('/rmh-research/archive')({
  beforeLoad: ({ search }) => {
    const q = typeof (search as Record<string, unknown>).q === 'string' ? String((search as { q: string }).q) : '';
    throw redirect({ to: '/rmh-research/search', search: q ? { q: q.slice(0, 300) } : {}, statusCode: 301 });
  },
});
