/**
 * A shared RMexcHange trade (R10): the card a member posted, at its own URL, so a pasted link unfurls as the trade
 * (`/api/og/rmexchange-trade/$id`). The card shows only while the viewer may read its post; a deleted, expired,
 * followers-only (to a stranger), blocked, private-community or locked post answers not found here and at the image.
 */
import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { useTranslation } from 'react-i18next';
import { Link as LinkIcon } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { TradeShareCard, shareUrl } from '@/components/feed/TradeShareCard';
import { getRequestSession } from '@/lib/auth-session.server';
import { readTradeCard } from '@/lib/exchange/trade-share.server';
import { bpToPct } from '@/lib/exchange/trade-share';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const fetchTrade = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    const session = await getRequestSession();
    const card = await readTradeCard({ id }, session?.user?.id ?? null);
    if (!card) throw notFound();
    const { post, ...rest } = card;
    // The whole head is built here, on the server: a route module's top level (and so `head`) lands in the shared
    // client entry, which has a byte budget.
    const pct = `${bpToPct(rest.pnlBp)}%`;
    const who = rest.author.handle ? `@${rest.author.handle}` : rest.author.name || 'A member';
    const path = `/rmexchange/trade/${id}`;
    const meta = buildMeta({
      title: `${rest.symbol} ${pct} by ${who} | RMexcHange`,
      description: `${rest.name}: bought at ${rest.entryPx}, ${rest.status === 'open' ? 'now' : 'sold at'} ${rest.exitPx}. Simulated, play money.`,
      path,
      image: ogCardPath('rmexchange-trade', id),
      imageAlt: `${rest.symbol} trade card, ${pct}`,
    });
    // Only a post a stranger could read gets an indexable page.
    const isPublic = post.audience === 'PUBLIC' && !post.communityPrivate && !post.isSensitive;
    return {
      card: rest,
      head: {
        meta: isPublic ? meta : [...meta, { name: 'robots', content: 'noindex' }],
        links: [buildCanonical(path)],
      },
    };
  });

export const Route = createFileRoute('/_site/rmexchange/trade/$id')({
  loader: ({ params }) => fetchTrade({ data: params.id }),
  head: ({ loaderData }) => loaderData?.head ?? {},
  component: TradePage,
});

function TradePage() {
  const { t } = useTranslation('rmexchange');
  const { card } = Route.useLoaderData();
  return (
    <PageLayout title={t('share.page-title', { defaultValue: '{{symbol}} trade', symbol: card.symbol })}>
      <div className="mx-auto flex max-w-md flex-col gap-4 pt-4 pb-12">
        <TradeShareCard card={card} />
        <div className="flex flex-wrap items-center gap-2">
          <CopyButton value={shareUrl(card.id)} icon={LinkIcon} variant="default" toastOnCopy>
            {t('share.copy-link', { defaultValue: 'Copy link' })}
          </CopyButton>
          {card.author.handle && (
            <Button asChild>
              <a href={`/u/${card.author.handle}/post/${card.postId}`}>
                {t('share.view-post', { defaultValue: 'View the post' })}
              </a>
            </Button>
          )}
          <Button variant="primary" asChild>
            <a href={`/rmexchange?symbol=${encodeURIComponent(card.symbol)}`}>
              {t('share.trade-it', { defaultValue: 'Open {{symbol}} on RMexcHange', symbol: card.symbol })}
            </a>
          </Button>
        </div>
      </div>
    </PageLayout>
  );
}
