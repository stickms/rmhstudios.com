import { createFileRoute, redirect } from '@tanstack/react-router';

/**
 * `/services/rebar-rutabaga` was the restaurant's single page until the banquet
 * site (2026-12) gave it its own address and nine more pages. The old URL keeps
 * working, permanently, at the new front door.
 */
export const Route = createFileRoute('/services/rebar-rutabaga')({
  beforeLoad: () => {
    throw redirect({ to: '/rebar-rutabaga', statusCode: 301 });
  },
});
