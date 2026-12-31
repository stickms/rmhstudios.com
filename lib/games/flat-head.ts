import type { FlatHead } from '@/lib/games/title-page.contract';

type Tag = Record<string, unknown>;

/** The route's head as the few things the Rust page says. */
export function flattenHead(head: { meta: unknown[]; scripts?: unknown[] }): FlatHead {
  const tags = head.meta as Tag[];
  const named = (name: string) =>
    (tags.find((tag) => tag.name === name || tag.property === name)?.content as string | undefined) ?? null;
  return {
    title: (tags.find((tag) => typeof tag.title === 'string')?.title as string | undefined) ?? '',
    description: named('description') ?? '',
    image: named('og:image'),
    imageAlt: named('og:image:alt'),
    noindex: (named('robots') ?? '').includes('noindex'),
    jsonLd: ((head.scripts ?? []) as { children?: string }[]).flatMap((script) =>
      script.children ? [JSON.parse(script.children) as unknown] : [],
    ),
  };
}
