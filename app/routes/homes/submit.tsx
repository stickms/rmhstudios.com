/**
 * RMHHomes: post / edit a listing (/homes/submit, /homes/submit?edit=<id>). The yard sign: the sign on the start side is
 * painted from what you type; the form is its back room, in four steps. `ListingForm` holds the fields and the sign.
 */
import { useEffect, useState, type ReactNode } from 'react';
import { createFileRoute, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { ListingForm } from '@/components/homes/ListingForm';
import { BLANK_DRAFT, YardSign } from '@/components/homes/submit/YardSign';
import type { Listing } from '@/lib/homes/types';
import { api } from '@/lib/contract/client';
import { getHomeListingApi } from '@/lib/homes/homes.contract';
import submitCss from '@/components/homes/pages/submit.css?url';
import fontsCss from '@/app/fonts/homes-submit.css?url';
import bowlbyLatin from '@/app/fonts/vendor/@fontsource/bowlby-one/files/bowlby-one-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

export const Route = createFileRoute('/homes/submit')({
  head: () => ({
    meta: [{ title: 'RMHHomes — Post a listing' }, { name: 'robots', content: 'noindex' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(bowlbyLatin), { rel: 'stylesheet', href: submitCss }],
  }),
  validateSearch: (search: Record<string, unknown>): { edit?: string } =>
    typeof search.edit === 'string' ? { edit: search.edit } : {},
  component: HomesSubmitPage,
});

/** The page around a message: a blank sign on the start side, the words on the other. */
function SignOnly({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="hm-page hm-p-submit sg">
      <aside className="sg-poster" aria-hidden="true">
        <div className="sg-poster-in">
          <YardSign draft={BLANK_DRAFT} />
        </div>
      </aside>
      <div className="sg-main">
        <h1 className="sg-h1">{title}</h1>
        {children}
      </div>
    </div>
  );
}

function HomesSubmitPage() {
  const { t } = useTranslation('c-homes');
  const { data: session, isPending } = useSession();
  const { edit: editId } = Route.useSearch();
  const [listing, setListing] = useState<Listing | null>(null);
  // Editing starts loading: false here showed "You can only edit your own listings." for a frame before the fetch.
  const [loading, setLoading] = useState(Boolean(editId));

  useEffect(() => {
    if (!editId || !session) return;
    setLoading(true);
    (async () => {
      try {
        const data = await api(getHomeListingApi, { params: { id: editId }, retries: 0 });
        if (data.listing?.isOwner) setListing(data.listing);
      } catch {
        /* a listing that cannot be read simply is not editable here */
      } finally {
        setLoading(false);
      }
    })();
  }, [editId, session]);

  const isEditing = Boolean(editId);
  const title = isEditing ? t('sg-h-edit', { defaultValue: 'Edit listing' }) : t('sg-h-new', { defaultValue: 'Post a listing' });
  // A new listing needs no data, so the form renders while the session resolves; an edit renders the same form,
  // disabled, until its listing arrives.
  const formPending = isPending || (isEditing && loading);

  if (!isPending && !session) {
    return (
      <SignOnly title={title}>
        <p className="sg-lede">{t('sg-signin', { defaultValue: 'Sign in to post a home on RMHHomes.' })}</p>
        <Link to="/login" search={{ callbackURL: '/homes/submit' }} className="sg-btn">
          {t('sg-signin-cta', { defaultValue: 'Sign in' })}
        </Link>
      </SignOnly>
    );
  }

  if (isEditing && !formPending && !listing) {
    return (
      <SignOnly title={title}>
        <p className="sg-lede">{t('sg-not-yours', { defaultValue: 'You can only edit your own listings.' })}</p>
        <Link to="/homes/manage" className="sg-btn">
          {t('sg-to-manage', { defaultValue: 'Your homes' })}
        </Link>
      </SignOnly>
    );
  }

  // Keyed so the form takes the listing's values when it lands (its fields read them once).
  return <ListingForm key={listing?.id ?? 'new'} listing={listing ?? undefined} pending={formPending} />;
}
