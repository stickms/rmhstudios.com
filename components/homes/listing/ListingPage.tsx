/**
 * RMHHomes: a listing (/homes/listing/$id). Plum ground, a film roll of photos, the price set large in a lining serif,
 * the lot's specifics as a ledger, the price as a stair and the place on a small paper plate. Everything the old page
 * did is here: message the poster, owner status and delete, save with a note, report, roommate match and the rent split.
 */
import { ArrivalSuspense } from '@/components/ui/arrive';
import { lazy, Suspense, useCallback, useEffect, useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { SheetRef } from '@/components/homes/chrome/SheetRef';
import { Flag, MessageCircle, Pencil, Trash2 } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { Select } from '@/components/ui/select';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { FavoriteButton } from '@/components/homes/FavoriteButton';
import { FavoriteNote } from '@/components/homes/FavoriteNote';
import { RentSplitPanel } from '@/components/homes/RentSplitPanel';
import { RoommateMatch } from '@/components/homes/RoommateMatch';
import { Mark } from '@/components/homes/chrome/Mark';
import { FilmRoll } from './FilmRoll';
import { StairProfile } from './StairProfile';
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
import { LOT_CODES } from '@/lib/homes/lot';
import { api } from '@/lib/contract/client';
import { HttpError, serverError } from '@/lib/http';
import { sendMessageApi } from '@/lib/messages/messages.contract';
import { deleteHomeListingApi, getHomeListingApi, setHomeListingStatusApi } from '@/lib/homes/homes.contract';

const PlatMap = lazy(() => import('@/components/homes/index/PlatMap'));
// s12-16 member-reports: the dialog carries a zod schema, so it loads only when a member opens it.
const ReportDialog = lazy(() => import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })));

/** What the route's meta loader already knows, so the page can draw before the full fetch. */
export type ListingSeed = {
  title: string;
  price: number;
  beds: number;
  baths: number;
  listingType: ListingType;
  image: string | null;
};

export function ListingPage({ id, seed = null }: { id: string; seed?: ListingSeed | null }) {
  const { data: session } = useSession();
  const confirm = useConfirm();
  const { t } = useTranslation('c-homes');
  const { t: tm } = useTranslation('member-reports');
  const navigate = useNavigate();
  const [listing, setListing] = useState<Listing | null>(null);
  const [loading, setLoading] = useState(true);
  const [missing, setMissing] = useState(false);
  const [messaging, setMessaging] = useState(false);
  const [savingStatus, setSavingStatus] = useState(false);
  const [reporting, setReporting] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setMissing(false);
    (async () => {
      try {
        const data = await api(getHomeListingApi, { params: { id }, retries: 0 });
        if (!cancelled) setListing(data.listing);
      } catch {
        if (!cancelled) setMissing(true);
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
      navigate({ to: '/messages/$conversationId', params: { conversationId: data.conversationId } });
    } catch (err) {
      toast.error(serverError(err) ?? (err instanceof HttpError ? t('err-conversation', { defaultValue: 'Could not open the conversation' }) : t('err-message', { defaultValue: 'Could not message the poster' })));
    } finally {
      setMessaging(false);
    }
  }, [listing, session, navigate, t]);

  const changeStatus = useCallback(
    async (status: ListingStatus) => {
      if (!listing) return;
      setSavingStatus(true);
      try {
        await api(setHomeListingStatusApi, { params: { id: listing.id }, body: { status } });
        setListing({ ...listing, status });
        toast.success(t('marked', { defaultValue: 'Marked {{status}}', status: statusLabel(status).toLowerCase() }));
      } catch (err) {
        toast.error(serverError(err) ?? t('err-status', { defaultValue: 'Could not update the status' }));
      } finally {
        setSavingStatus(false);
      }
    },
    [listing, t],
  );

  const remove = useCallback(async () => {
    if (!listing) return;
    if (!(await confirm({ title: t('delete-title', { defaultValue: 'Delete this listing? This cannot be undone.' }), danger: true }))) return;
    try {
      await api(deleteHomeListingApi, { params: { id: listing.id } });
      toast.success(t('deleted', { defaultValue: 'Listing deleted' }));
      navigate({ to: '/homes/manage' });
    } catch {
      toast.error(t('err-delete', { defaultValue: 'Could not delete the listing' }));
    }
  }, [listing, navigate, confirm, t]);

  if (missing) {
    return (
      <section className="hm-status" aria-labelledby="lp-gone-h">
        <Mark open className="hm-status-mark" />
        <h1 id="lp-gone-h" className="hm-status-h">
          {t('gone-title', { defaultValue: 'This listing is no longer available.' })}
        </h1>
        <p className="hm-status-p">{t('gone-body', { defaultValue: 'It was filled, taken down, or the link is wrong.' })}</p>
        <p className="hm-status-links">
          <Link to="/homes" className="hm-textlink">
            {t('nf-browse', { defaultValue: 'Browse homes' })}
          </Link>
        </p>
      </section>
    );
  }
  if (loading || !listing) return <Pending seed={seed} />;

  const location = formatLocation(listing);
  const sqft = formatSqft(listing.sqft);
  const posted = formatPostedAt(listing.createdAt, Date.now());
  const available = formatAvailable(listing.availableFrom);
  const authorName = listing.author?.name || listing.author?.handle || t('member', { defaultValue: 'RMH member' });
  const code = LOT_CODES[listing.propertyType];

  return (
    <div className="hm-page hm-p-listing lp">
      {listing.isOwner && (
        <div className="lp-owner">
          <span>{t('you-posted', { defaultValue: 'You posted this' })}</span>
          {listing.removedByModerator && (
            <span>{tm('removed-listing', { defaultValue: 'Removed by a moderator. It cannot be made active again.' })}</span>
          )}
          <Select
            value={listing.status}
            disabled={savingStatus || listing.removedByModerator === true}
            onChange={(e) => changeStatus(e.target.value as ListingStatus)}
            controlSize="sm"
            containerClassName="w-36"
            aria-label={t('status-label', { defaultValue: 'Listing status' })}
          >
            <option value="ACTIVE">{t('opt-active', { defaultValue: 'Active' })}</option>
            <option value="RENTED">{t('opt-rented', { defaultValue: 'Rented' })}</option>
            <option value="SOLD">{t('opt-sold', { defaultValue: 'Sold' })}</option>
            <option value="REMOVED">{t('opt-hidden', { defaultValue: 'Hidden' })}</option>
          </Select>
          <span className="lp-owner-end">
            <Button asChild variant="default">
              <Link to="/homes/submit" search={{ edit: listing.id }}>
                <Pencil className="size-4" aria-hidden /> {t('edit', { defaultValue: 'Edit' })}
              </Link>
            </Button>
            <Button variant="default" onClick={remove}>
              <Trash2 className="size-4" aria-hidden /> {t('delete', { defaultValue: 'Delete' })}
            </Button>
          </span>
        </div>
      )}

      <FilmRoll listing={listing} status={listing.status} />

      <div className="lp-body">
        <div className="lp-col lp-col-a">
        <header className="lp-head">
          <SheetRef page="listing" />
          <p className="lp-code">
            <span className={`hm-lot-${code.fill}`} aria-hidden="true">
              {code.letter}
            </span>
            {propertyTypeLabel(listing.propertyType)} · {listingTypeLabel(listing.listingType)}
          </p>
          <h1 className="lp-title" dir="auto">
            {listing.title}
          </h1>
          <p className="lp-price">
            <bdi dir="ltr">{formatPrice(listing.price, listing.listingType)}</bdi>
            {listing.status !== 'ACTIVE' && <small>{statusLabel(listing.status)}</small>}
          </p>
          <p className="lp-addr" dir="auto">
            {listing.address || location}
            {listing.address ? `, ${location}` : ''}
          </p>
          <div className="lp-actions">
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
            {session && !listing.isOwner && (
              <Button variant="ghost" size="sm" onClick={() => setReporting(true)}>
                <Flag className="size-4" aria-hidden />
                {tm('report-listing', { defaultValue: 'Report this listing' })}
              </Button>
            )}
          </div>
        </header>

        <dl className="lp-ledger">
          <div>
            <dt>{t('beds', { defaultValue: 'Bedrooms' })}</dt>
            <dd><bdi>{formatBeds(listing.beds)}</bdi></dd>
          </div>
          <div>
            <dt>{t('baths', { defaultValue: 'Bathrooms' })}</dt>
            <dd><bdi>{formatBaths(listing.baths)}</bdi></dd>
          </div>
          <div>
            <dt>{t('size', { defaultValue: 'Size' })}</dt>
            <dd><bdi>{sqft || '—'}</bdi></dd>
          </div>
          <div>
            <dt>{t('pets', { defaultValue: 'Pets' })}</dt>
            <dd>{listing.petsAllowed ? t('pets-ok', { defaultValue: 'Allowed' }) : t('pets-no', { defaultValue: 'Not listed' })}</dd>
          </div>
        </dl>
        <p className="lp-meta">
          {[posted && t('posted', { defaultValue: 'Posted {{when}}', when: posted }), available, t('views', { defaultValue: '{{count}} views', count: listing.viewsCount })]
            .filter(Boolean)
            .join(' · ')}
        </p>

        {!listing.isOwner && listing.favorited && (
          <FavoriteNote listingId={listing.id} note={listing.note ?? null} onChange={(note) => setListing({ ...listing, note })} className="lp-note" />
        )}

        </div>
        <div className="lp-col lp-col-b">
        <section className="lp-about" aria-labelledby="lp-about-h">
          <h2 id="lp-about-h" className="lp-h">
            {t('about', { defaultValue: 'About this place' })}
          </h2>
          <p className="lp-prose" dir="auto">
            {listing.description}
          </p>
          {listing.amenities.length > 0 && (
            <ul className="lp-amen" aria-label={t('amenities', { defaultValue: 'Amenities' })}>
              {listing.amenities.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ul>
          )}
        </section>

        <StairProfile listingId={listing.id} createdAt={listing.createdAt} />

        <section className="lp-poster" aria-labelledby="lp-poster-h">
          <h2 id="lp-poster-h" className="lp-h">
            {t('posted-by', { defaultValue: 'Posted by' })}
          </h2>
          <div className="lp-poster-row">
            <span className="lp-avatar" aria-hidden="true">
              {listing.author?.image ? <img src={listing.author.image} alt="" /> : authorName.slice(0, 1).toUpperCase()}
            </span>
            <span className="lp-poster-name" dir="auto">
              {authorName}
            </span>
            {!listing.isOwner && (
              <Button variant="primary" onClick={messagePoster} loading={messaging} className="lp-msg">
                {!messaging && <MessageCircle className="size-4" aria-hidden />}
                {t('message', { defaultValue: 'Message' })}
              </Button>
            )}
          </div>
        </section>

        {listing.listingType === 'RENT' && listing.propertyType === 'ROOM' && !listing.isOwner && (
          <RoommateMatch listingId={listing.id} isSignedIn={Boolean(session?.user)} />
        )}
        {listing.listingType === 'RENT' && listing.propertyType !== 'ROOM' && listing.beds >= 2 && (
          <RentSplitPanel rent={listing.price} beds={listing.beds} sqft={listing.sqft} />
        )}

        <section className="lp-where" aria-labelledby="lp-where-h">
          <h2 id="lp-where-h" className="lp-h">
            {t('location', { defaultValue: 'Location' })}
          </h2>
          <div className="lp-plate">
            <ArrivalSuspense fallback={<div className="ix-plat ix-plat-wait lp-plate-in" />}>
              <PlatMap
                listings={[listing]}
                center={{ lat: listing.lat, lng: listing.lng, label: location }}
                activeId={listing.id}
                onActive={() => {}}
                lotNumber={() => 1}
                compact
                className="lp-plate-in"
              />
            </ArrivalSuspense>
          </div>
        </section>
        </div>
      </div>

      {reporting && (
        <Suspense fallback={null}>
          <ReportDialog open onOpenChange={setReporting} entityType="home-listing" entityId={listing.id} />
        </Suspense>
      )}
    </div>
  );
}

/** The listing before the full fetch lands (and what SSR renders): the meta loader's real title, price and photo. */
function Pending({ seed }: { seed: ListingSeed | null }) {
  const { t } = useTranslation('c-homes');
  return (
    <div className="hm-page hm-p-listing lp" aria-busy="true">
      <p role="status" className="hm-vh">
        {t('loading', { defaultValue: 'Loading the listing…' })}
      </p>
      <section className="lp-roll">
        <div className="lp-strip">
          <figure className="lp-frame is-lit">
            <span className="lp-holes" aria-hidden="true" />
            <div className="lp-img">{seed?.image ? <img src={seed.image} alt="" suppressHydrationWarning /> : null}</div>
            <span className="lp-holes" aria-hidden="true" />
          </figure>
        </div>
      </section>
      <div className="lp-body">
        <header className="lp-head">
          <SheetRef page="listing" />
          {seed ? (
            <>
              <h1 className="lp-title" dir="auto">
                {seed.title}
              </h1>
              <p className="lp-price"><bdi dir="ltr">{formatPrice(seed.price, seed.listingType)}</bdi></p>
              <p className="lp-meta">
                {formatBeds(seed.beds)} · {formatBaths(seed.baths)}
              </p>
            </>
          ) : (
            <p className="lp-quiet">{t('loading', { defaultValue: 'Loading the listing…' })}</p>
          )}
        </header>
      </div>
    </div>
  );
}
