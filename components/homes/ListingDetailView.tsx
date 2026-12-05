/**
 * RMHHomes — listing detail view.
 *
 * The full detail UI lives here (a non-route component) so the route file can
 * stay a thin shell. This also keeps `@/components/ui/*` primitives (Badge,
 * Select) out of the route's code-split chunk, which the production bundler
 * only resolves for primitives already shared across many routes.
 */
import { lazy, Suspense, useCallback, useEffect, useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import {
  ArrowLeft,
  Bath,
  BedDouble,
  CalendarClock,
  Eye,
  Flag,
  Home,
  MapPin,
  MessageCircle,
  PawPrint,
  Pencil,
  Ruler,
  Trash2,
} from 'lucide-react';
import { toast } from '@/lib/toast';
import { PageLayout } from '@/components/feed/PageLayout';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Badge } from '@/components/ui/badge';
import { Select } from '@/components/ui/select';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { ListingsMap } from '@/components/homes/ListingsMap';
import { FavoriteButton } from '@/components/homes/FavoriteButton';
import { ListingGallery } from '@/components/homes/ListingGallery';
import { FavoriteNote } from '@/components/homes/FavoriteNote';
import { PriceHistory } from '@/components/homes/PriceHistory';
import { RentSplitPanel } from '@/components/homes/RentSplitPanel';
import { RoommateMatch } from '@/components/homes/RoommateMatch';
import type { Listing, ListingStatus, ListingType } from '@/lib/homes/types';
import {
  formatAvailable,
  formatBaths,
  formatBeds,
  formatLocation,
  formatPostedAt,
  formatPrice,
  formatSqft,
  listingTypeLabel,
  propertyTypeLabel,
  statusLabel,
} from '@/lib/homes/format';
import { useBackOrFallback } from '@/hooks/useBackOrFallback';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { HttpError, serverError } from '@/lib/http';
import { sendMessageApi } from '@/lib/messages/messages.contract';
import {
  deleteHomeListingApi,
  getHomeListingApi,
  setHomeListingStatusApi,
} from '@/lib/homes/homes.contract';

// s12-16 member-reports: the dialog carries a zod schema, so it loads only when a member opens it.
const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

/** What the route's meta loader already knows about the listing, so the page can draw it before the full fetch. */
export type ListingSeed = {
  title: string;
  price: number;
  beds: number;
  baths: number;
  listingType: ListingType;
  image: string | null;
};

export function ListingDetailView({ id, seed = null }: { id: string; seed?: ListingSeed | null }) {
  const goBack = useBackOrFallback();
  const { data: session } = useSession();
  const confirm = useConfirm();
  const { t } = useTranslation('homes-compare');
  const navigate = useNavigate();

  const [listing, setListing] = useState<Listing | null>(null);
  const [loading, setLoading] = useState(true);
  const [notFound, setNotFound] = useState(false);
  const [activeImage, setActiveImage] = useState(0);
  const [messaging, setMessaging] = useState(false);
  const [savingStatus, setSavingStatus] = useState(false);
  const [reporting, setReporting] = useState(false);
  const arrival = useArrival(!loading);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setNotFound(false);
    (async () => {
      try {
        const data = await api(getHomeListingApi, { params: { id }, retries: 0 });
        if (cancelled) return;
        setListing(data.listing);
        setActiveImage(0);
      } catch {
        if (!cancelled) setNotFound(true);
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [id]);

  const messagePoster = useCallback(async () => {
    if (!listing || !listing.author) return;
    if (!session) {
      navigate({ to: '/login', search: { callbackURL: `/homes/listing/${listing.id}` } });
      return;
    }
    setMessaging(true);
    try {
      const data = await api(sendMessageApi, { body: { recipientId: listing.author.id } });
      navigate({
        to: '/messages/$conversationId',
        params: { conversationId: data.conversationId },
      });
    } catch (err) {
      toast.error(
        serverError(err) ??
          (err instanceof HttpError
            ? 'Could not open conversation'
            : err instanceof Error
              ? err.message
              : 'Could not message the poster'),
      );
    } finally {
      setMessaging(false);
    }
  }, [listing, session, navigate]);

  const changeStatus = useCallback(
    async (status: ListingStatus) => {
      if (!listing) return;
      setSavingStatus(true);
      try {
        await api(setHomeListingStatusApi, { params: { id: listing.id }, body: { status } });
        setListing({ ...listing, status });
        toast.success(`Marked ${statusLabel(status).toLowerCase()}`);
      } catch (err) {
        toast.error(serverError(err) ?? 'Could not update status');
      } finally {
        setSavingStatus(false);
      }
    },
    [listing],
  );

  const remove = useCallback(async () => {
    if (!listing) return;
    if (!(await confirm({ title: 'Delete this listing? This cannot be undone.', danger: true })))
      return;
    try {
      await api(deleteHomeListingApi, { params: { id: listing.id } });
      toast.success('Listing deleted');
      navigate({ to: '/homes/manage' });
    } catch (err) {
      toast.error(
        err instanceof HttpError
          ? 'Could not delete'
          : err instanceof Error
            ? err.message
            : 'Could not delete listing',
      );
    }
  }, [listing, navigate, confirm]);

  if (loading) return <ListingPending seed={seed} />;

  if (notFound || !listing) {
    return (
      <PageLayout title="Listing" backTo="/homes" wide>
        <EmptyState
          className={arrival}
          icon={Home}
          title="This listing is no longer available."
          action={
            <Button asChild variant="default">
              <Link to="/homes" onClick={goBack}>
                <ArrowLeft className="h-4 w-4" aria-hidden /> Back to browse
              </Link>
            </Button>
          }
        />
      </PageLayout>
    );
  }

  const location = formatLocation(listing);
  const sqft = formatSqft(listing.sqft);
  const posted = formatPostedAt(listing.createdAt, Date.now());
  const available = formatAvailable(listing.availableFrom);
  const authorName = listing.author?.name || listing.author?.handle || 'RMH member';

  return (
    <PageLayout title={listing.title} backTo="/homes" backLabel="Back to browse" wide>
      <div data-slot="homes-detail" className={cn('w-full max-w-4xl', arrival)}>
        {/* Owner controls */}
        {listing.isOwner && (
          <div className="mb-4 flex flex-wrap items-center gap-2 border-b border-site-border pb-3">
            <span className="t-body text-site-text-muted">You posted this</span>
            {listing.removedByModerator && (
              <span className="t-body text-site-text-muted">
                {t('removed-listing', {
                  ns: 'member-reports',
                  defaultValue: 'Removed by a moderator. It cannot be made active again.',
                })}
              </span>
            )}
            <Select
              value={listing.status}
              disabled={savingStatus || listing.removedByModerator === true}
              onChange={(e) => changeStatus(e.target.value as ListingStatus)}
              controlSize="sm"
              containerClassName="w-36"
              aria-label="Listing status"
            >
              <option value="ACTIVE">Active</option>
              <option value="RENTED">Rented</option>
              <option value="SOLD">Sold</option>
              <option value="REMOVED">Hidden</option>
            </Select>
            <div className="ms-auto flex items-center gap-2">
              <Button asChild variant="default">
                <Link to="/homes/submit" search={{ edit: listing.id }}>
                  <Pencil className="h-4 w-4" /> Edit
                </Link>
              </Button>
              <Button variant="default" onClick={remove} className="text-site-danger">
                <Trash2 className="h-4 w-4" /> Delete
              </Button>
            </div>
          </div>
        )}

        {/* Gallery */}
        <ListingGallery listing={listing} activeImage={activeImage} onSelect={setActiveImage} />

        {/* Header */}
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0">
            <div className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
              <span className="t-heading whitespace-nowrap">
                {formatPrice(listing.price, listing.listingType)}
              </span>
              <span className="t-meta whitespace-nowrap">
                {listingTypeLabel(listing.listingType)}
              </span>
              {listing.status !== 'ACTIVE' && (
                <Badge variant="warning">{statusLabel(listing.status)}</Badge>
              )}
            </div>
            <div className="t-body mt-1 flex items-center gap-1.5 text-site-text-muted">
              <MapPin className="size-4 shrink-0" aria-hidden />
              <span className="min-w-0 break-words">{listing.address || location}</span>
            </div>
          </div>
          {session && !listing.isOwner && (
            <Button variant="ghost" size="sm" onClick={() => setReporting(true)}>
              <Flag className="h-4 w-4" aria-hidden />
              {t('report-listing', { ns: 'member-reports', defaultValue: 'Report this listing' })}
            </Button>
          )}
          {!listing.isOwner && (
            <FavoriteButton
              listingId={listing.id}
              favorited={listing.favorited}
              priceAlerts={listing.priceAlerts}
              confirmUnsave={async () =>
                !listing.note ||
                (await confirm({
                  title: t('unsave-title', { defaultValue: 'Remove this saved home?' }),
                  description: t('unsave-desc', { defaultValue: 'Your note on it is deleted with it.' }),
                  confirmLabel: t('unsave-confirm', { defaultValue: 'Remove and delete note' }),
                  danger: true,
                }))
              }
              onChange={(f) => setListing({ ...listing, favorited: f, note: null })}
            />
          )}
        </div>

        <PriceHistory listingId={listing.id} />

        {!listing.isOwner && listing.favorited && (
          <FavoriteNote
            listingId={listing.id}
            note={listing.note ?? null}
            onChange={(note) => setListing({ ...listing, note })}
            className="mt-4"
          />
        )}

        {/* Specs */}
        <div className="mt-4 grid grid-cols-2 gap-x-4 border-y border-site-border sm:grid-cols-4">
          <Spec icon={BedDouble} label={formatBeds(listing.beds)} sub="Bedrooms" />
          <Spec icon={Bath} label={formatBaths(listing.baths)} sub="Bathrooms" />
          <Spec icon={Ruler} label={sqft || '—'} sub="Size" />
          <Spec icon={Home} label={propertyTypeLabel(listing.propertyType)} sub="Type" />
        </div>

        {/* Meta row */}
        <div className="t-body mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-site-text-muted">
          {posted && (
            <span className="inline-flex items-center gap-1">
              <CalendarClock className="h-4 w-4" /> Posted {posted}
            </span>
          )}
          {available && <span>{available}</span>}
          <span className="inline-flex items-center gap-1">
            <Eye className="h-4 w-4" /> {listing.viewsCount} views
          </span>
          {listing.petsAllowed && (
            <span className="inline-flex items-center gap-1 text-site-success">
              <PawPrint className="h-4 w-4" /> Pet-friendly
            </span>
          )}
        </div>

        {/* Poster card */}
          <div className="mt-4 flex flex-wrap items-center gap-3 border-y border-site-border py-3.5">
            <span className="grid h-11 w-11 shrink-0 place-items-center overflow-hidden rounded-full border border-site-border bg-site-bg-subtle text-site-text">
              {listing.author?.image ? (
                <img src={listing.author.image} alt="" className="h-full w-full object-cover" />
              ) : (
                <span className="text-sm font-semibold">
                  {authorName.slice(0, 1).toUpperCase()}
                </span>
              )}
            </span>
            <div className="min-w-0">
              <div className="text-xs text-site-text-muted">Posted by</div>
              <div className="truncate font-medium text-site-text">{authorName}</div>
            </div>
            {!listing.isOwner && (
              <Button
                variant="primary"
                onClick={messagePoster}
                loading={messaging}
                className="ms-auto"
              >
                {!messaging && <MessageCircle className="h-4 w-4" />}
                Message
              </Button>
            )}
          </div>

        {/* Description */}
        <div className="mt-4">
          <h2 className="mb-2 site-section-label">About this place</h2>
          <p className="t-prose max-w-[640px] whitespace-pre-wrap break-words">
            {listing.description}
          </p>
        </div>

        {/* Amenities */}
        {listing.amenities.length > 0 && (
          <div className="mt-4">
            <h2 className="mb-2 site-section-label">Amenities</h2>
            <div className="flex flex-wrap gap-2">
              {listing.amenities.map((a) => (
                <Badge key={a} variant="default">
                  {a}
                </Badge>
              ))}
            </div>
          </div>
        )}

        {/* Roommate-wanted rooms: lifestyle match with the poster (F9). */}
        {listing.listingType === 'RENT' &&
          listing.propertyType === 'ROOM' &&
          !listing.isOwner && (
            <RoommateMatch listingId={listing.id} isSignedIn={Boolean(session?.user)} />
          )}

        {/* Multi-bedroom rentals: split the rent fairly between rooms (F10). */}
        {listing.listingType === 'RENT' && listing.propertyType !== 'ROOM' && listing.beds >= 2 && (
          <RentSplitPanel rent={listing.price} beds={listing.beds} sqft={listing.sqft} />
        )}

        {/* Map */}
        <div className="mt-4">
          <h2 className="mb-2 site-section-label">Location</h2>
          <ListingsMap
            listings={[listing]}
            center={{ lat: listing.lat, lng: listing.lng, label: location }}
            activeId={listing.id}
            onActive={() => {}}
            className="h-72"
          />
        </div>
      </div>
      {reporting && (
        <Suspense fallback={null}>
          <ReportDialog open onOpenChange={setReporting} entityType="home-listing" entityId={listing.id} />
        </Suspense>
      )}
    </PageLayout>
  );
}

/**
 * The listing before the full fetch lands (and what SSR renders): the route's meta loader already has the title, the
 * first photo, the price and the bed and bath counts, so those are real, in the loaded page's places. Only the address,
 * size, type, the meta line, the poster and the description wait, as lines of their size. It used to be the title
 * "Listing" and a spinner, so the title, the back label and the whole page swapped in after.
 */
function ListingPending({ seed }: { seed: ListingSeed | null }) {
  const { t } = useTranslation('homes-compare');
  const line = (width: string) => <SkeletonText variant="t-body" widths={[width]} />;
  return (
    <PageLayout title={seed?.title ?? 'Listing'} backTo="/homes" backLabel="Back to browse" wide>
      <div data-slot="homes-detail" className="w-full max-w-4xl" aria-busy="true">
        <p role="status" className="sr-only">
          {t('listing-loading', { defaultValue: 'Loading the listing…' })}
        </p>
        {seed?.image ? (
          <div className="mb-4">
            <div className="relative aspect-[16/9] w-full overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">
              <img src={seed.image} alt="" className="h-full w-full object-cover" />
            </div>
          </div>
        ) : null}
        <div className="min-w-0">
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
            {seed ? (
              <>
                <span className="t-heading whitespace-nowrap">{formatPrice(seed.price, seed.listingType)}</span>
                <span className="t-meta whitespace-nowrap">{listingTypeLabel(seed.listingType)}</span>
              </>
            ) : (
              <SkeletonText variant="t-heading" widths={['8rem']} />
            )}
          </div>
          <div aria-hidden className="mt-1 flex items-center gap-1.5">
            <MapPin className="size-4 shrink-0 text-site-text-muted" aria-hidden />
            {line('14rem')}
          </div>
        </div>
        <div className="mt-4 grid grid-cols-2 gap-x-4 border-y border-site-border sm:grid-cols-4">
          {seed ? (
            <>
              <Spec icon={BedDouble} label={formatBeds(seed.beds)} sub="Bedrooms" />
              <Spec icon={Bath} label={formatBaths(seed.baths)} sub="Bathrooms" />
            </>
          ) : (
            <>
              <SpecPending icon={BedDouble} sub="Bedrooms" />
              <SpecPending icon={Bath} sub="Bathrooms" />
            </>
          )}
          <SpecPending icon={Ruler} sub="Size" />
          <SpecPending icon={Home} sub="Type" />
        </div>
        <div aria-hidden className="mt-3">
          {line('16rem')}
        </div>
        <div aria-hidden className="mt-4 flex items-center gap-3 border-y border-site-border py-3.5">
          <Skeleton className="size-11 shrink-0 rounded-full" />
          <div className="min-w-0">
            <div className="text-xs text-site-text-muted">Posted by</div>
            {line('8rem')}
          </div>
        </div>
        <div className="mt-4">
          <h2 className="mb-2 site-section-label">About this place</h2>
          <SkeletonText
            variant="t-prose"
            lines={4}
            widths={['100%', '100%', '94%', '60%']}
            className="max-w-[640px]"
          />
        </div>
      </div>
    </PageLayout>
  );
}

function SpecPending({ icon: Icon, sub }: { icon: typeof Home; sub: string }) {
  return (
    <div className="flex items-center gap-2.5 py-3">
      <Icon className="size-5 shrink-0 text-site-text-muted" aria-hidden />
      <div className="min-w-0">
        <SkeletonText variant="t-body" widths={['4rem']} />
        <div className="t-meta">{sub}</div>
      </div>
    </div>
  );
}

function Spec({ icon: Icon, label, sub }: { icon: typeof Home; label: string; sub: string }) {
  return (
    <div className="flex items-center gap-2.5 py-3">
      <Icon className="size-5 shrink-0 text-site-text-muted" aria-hidden />
      <div className="min-w-0">
        <div className="t-body font-medium whitespace-nowrap text-site-text">{label}</div>
        <div className="t-meta">{sub}</div>
      </div>
    </div>
  );
}
