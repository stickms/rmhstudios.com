/**
 * RMHHomes — post / edit a listing (/homes/submit, /homes/submit?edit=<id>)
 */
import { useEffect, useState } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { HomesLegacyFrame } from '@/components/homes/chrome/LegacyFrame';
import { useSession } from '@/components/Providers';
import { ListingForm } from '@/components/homes/ListingForm';
import type { Listing } from '@/lib/homes/types';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { EmptyState } from '@/components/ui/empty-state';
import { api } from '@/lib/contract/client';
import { getHomeListingApi } from '@/lib/homes/homes.contract';
import { useArrival } from '@/components/ui/arrive';

export const Route = createFileRoute('/homes/submit')({
  head: () => ({ meta: [{ title: 'RMHHomes — Post a listing' }] }),
  validateSearch: (search: Record<string, unknown>): { edit?: string } =>
    typeof search.edit === 'string' ? { edit: search.edit } : {},
  component: HomesSubmitPage,
});

function HomesSubmitPage() {
  const { data: session, isPending } = useSession();
  const { edit: editId } = Route.useSearch();
  const [listing, setListing] = useState<Listing | null>(null);
  // Editing starts loading: false here showed "You can only edit your own listings." for a frame before the fetch.
  const [loading, setLoading] = useState(Boolean(editId));
  const arrival = useArrival(!isPending);
  const listingArrival = useArrival(!(Boolean(editId) && loading));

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
  const title = isEditing ? 'Edit listing' : 'Post a listing';

  // A new listing needs no data, so the form renders while the session resolves; an edit renders the same form,
  // disabled, until its listing arrives (it used to be a spinner in place of the whole form, twice).
  const formPending = isPending || (isEditing && loading);

  if (!isPending && !session) {
    return (
      <HomesLegacyFrame page="submit" title={title} backTo="/homes">
        {/* The sentence is still untranslated English, exactly as it was — this
            whole route has no `useTranslation`, and minting a key here means
            landing it in all 16 catalogs to keep the parity gate green. Left as
            pre-existing debt rather than half-translated: what changes here is
            the SHAPE (it was a `max-w-md py-20` block with a default-variant
            Button where every sibling prompt uses accent), not the copy. */}
        <SignedOutPrompt
          className={arrival}
          callbackURL="/homes/submit"
          title="Sign in to post a home on RMHHomes."
        />
      </HomesLegacyFrame>
    );
  }

  return (
    <HomesLegacyFrame page="submit" title={title} backTo="/homes" backLabel="Back to browse">
      <div className="w-full max-w-2xl">
        {isEditing && !formPending && !listing ? (
          <EmptyState className={listingArrival} title="You can only edit your own listings." />
        ) : (
          <fieldset
            disabled={formPending}
            aria-busy={formPending || undefined}
            className="m-0 min-w-0 border-0 p-0"
          >
            {/* Keyed so the form takes the listing's values when it lands (its fields read them once). */}
            <ListingForm key={listing?.id ?? 'new'} listing={listing ?? undefined} />
          </fieldset>
        )}
      </div>
    </HomesLegacyFrame>
  );
}
