/**
 * Admin — RMH Rideshare driver applications (/admin/rideshare)
 *
 * Review pending driver applications (vehicle details + self-reported licence
 * number) and approve or reject.
 */
import { useRefusalText } from '@/components/errors/useRefusalText';
import { AdminBody } from '@/components/admin/AdminBody';
import { createFileRoute } from '@tanstack/react-router';
import { useCallback, useEffect, useState } from 'react';
import { Car, Check, X, MapPin, Route as RouteIcon } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { Button } from '@/components/ui/button';
import { SearchField } from '@/components/ui/search-field';
import { Badge } from '@/components/ui/badge';
import { Tabs } from '@/components/ui/tabs';
import { PageTabs } from '@/components/feed/PageTabs';
import { Textarea } from '@/components/ui/textarea';
import { EmptyState } from '@/components/ui/empty-state';
import { PageLayout } from '@/components/feed/PageLayout';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { rideClassName } from '@/lib/rideshare/classes';
import { formatDistance, formatUsd } from '@/lib/rideshare/geo';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import {
  adminDecideDriverApplicationApi,
  adminListDriverApplicationsApi,
  adminListRidesApi,
} from '@/lib/rideshare/rideshare.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Handle } from '@/components/ui/handle';

export const Route = createFileRoute('/_site/admin/rideshare')({
  head: () => ({ meta: [{ title: 'Rideshare Applications | RMH Studios' }] }),
  component: AdminRidesharePage,
});

type Status = 'PENDING' | 'APPROVED' | 'REJECTED';
const TABS: Status[] = ['PENDING', 'APPROVED', 'REJECTED'];

interface Application {
  id: string;
  status: Status;
  user: { id: string; name: string | null; handle: string | null; image: string | null; email: string | null };
  vehicleMake: string;
  vehicleModel: string;
  vehicleYear: number;
  vehicleColor: string;
  licensePlate: string;
  vehicleClass: string;
  seats: number;
  licenseNumber: string | null;
  rejectionReason: string | null;
  createdAt: string;
  reviewedAt: string | null;
}

type View = 'applications' | 'rides';

type RideStatus = 'SCHEDULED' | 'REQUESTED' | 'ACCEPTED' | 'IN_PROGRESS' | 'COMPLETED' | 'CANCELLED';
const RIDE_STATUS_FILTERS: ('ALL' | RideStatus)[] = [
  'ALL', 'REQUESTED', 'SCHEDULED', 'ACCEPTED', 'IN_PROGRESS', 'COMPLETED', 'CANCELLED',
];
const RIDE_STATUS_VARIANT: Record<RideStatus, 'warning' | 'success' | 'default'> = {
  SCHEDULED: 'default',
  REQUESTED: 'warning',
  ACCEPTED: 'default',
  IN_PROGRESS: 'default',
  COMPLETED: 'success',
  CANCELLED: 'default',
};

interface RidePerson {
  id: string;
  name: string | null;
  handle: string | null;
  image: string | null;
  email?: string | null;
}
interface AdminRide {
  id: string;
  rideClass: string;
  status: RideStatus;
  pickupLabel: string;
  dropoffLabel: string;
  distanceMeters: number | null;
  estimatedFareCents: number | null;
  scheduledFor: string | null;
  requestedAt: string;
  rider: RidePerson | null;
  driver: RidePerson | null;
}

type TFn = (key: string, options: { defaultValue: string }) => string;

function rideStatusLabel(status: RideStatus, t: TFn): string {
  switch (status) {
    case 'SCHEDULED':
      return t('ride-status-scheduled', { defaultValue: 'Scheduled' });
    case 'REQUESTED':
      return t('ride-status-requested', { defaultValue: 'Awaiting driver' });
    case 'ACCEPTED':
      return t('ride-status-accepted', { defaultValue: 'Accepted' });
    case 'IN_PROGRESS':
      return t('ride-status-in-progress', { defaultValue: 'In progress' });
    case 'COMPLETED':
      return t('ride-status-completed', { defaultValue: 'Completed' });
    case 'CANCELLED':
      return t('ride-status-cancelled', { defaultValue: 'Cancelled' });
  }
}

function appStatusLabel(status: Status, t: TFn): string {
  switch (status) {
    case 'PENDING':
      return t('app-status-pending', { defaultValue: 'Pending' });
    case 'APPROVED':
      return t('app-status-approved', { defaultValue: 'Approved' });
    case 'REJECTED':
      return t('app-status-rejected', { defaultValue: 'Rejected' });
  }
}

function AdminRidesharePage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const [view, setView] = useState<View>('applications');
  const [status, setStatus] = useState<Status>('PENDING');
  const [items, setItems] = useState<Application[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [rejecting, setRejecting] = useState<string | null>(null);
  const [reason, setReason] = useState('');
  const arrival = useArrival(!loading);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api(adminListDriverApplicationsApi, { query: { status }, retries: 0 });
      setItems(data.items ?? []);
    } catch {
      /* a failed load leaves the list as it was */
    } finally {
      setLoading(false);
    }
  }, [status]);

  useEffect(() => {
    if (view === 'applications') load();
  }, [load, view]);

  // Ride history
  const [rides, setRides] = useState<AdminRide[]>([]);
  const [ridesLoading, setRidesLoading] = useState(false);
  const [rideStatus, setRideStatus] = useState<'ALL' | RideStatus>('ALL');
  const [query, setQuery] = useState('');

  const loadRides = useCallback(async () => {
    setRidesLoading(true);
    try {
      const data = await api(adminListRidesApi, {
        query: {
          ...(rideStatus !== 'ALL' ? { status: rideStatus } : {}),
          ...(query.trim() ? { q: query.trim() } : {}),
        },
        retries: 0,
      });
      setRides(data.rides ?? []);
    } catch {
      /* a failed load leaves the list as it was */
    } finally {
      setRidesLoading(false);
    }
  }, [rideStatus, query]);

  useEffect(() => {
    if (view !== 'rides') return;
    const t = setTimeout(loadRides, query ? 300 : 0);
    return () => clearTimeout(t);
  }, [view, loadRides, query]);

  async function decide(id: string, action: 'approve' | 'reject', rejectionReason?: string) {
    setBusy(id);
    try {
      await api(adminDecideDriverApplicationApi, { body: { id, action, rejectionReason } });
      toast.success(action === 'approve' ? t('driver-approved', { defaultValue: 'Driver approved.' }) : t('application-rejected', { defaultValue: 'Application rejected.' }));
      setRejecting(null);
      setReason('');
      setItems((prev) => prev.filter((i) => i.id !== id));
    } catch (e) {
      toast.error(
        e instanceof HttpError
          ? refusalText.maybe(e) || t('action-failed', { defaultValue: 'Action failed.' })
          : t('something-went-wrong', { defaultValue: 'Something went wrong.' }),
      );
    } finally {
      setBusy(null);
    }
  }

  return (
    <PageLayout
      title={t('rideshare-title', { defaultValue: 'Rideshare Applications' })}
      backTo="/admin"
      description={t('rideshare-admin-description', {
        defaultValue: 'Review and verify community drivers, and browse every ride placed across the community.',
      })}
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
      wide
    >
      <PageTabs
        value={view}
        onChange={(id) => setView(id as View)}
        aria-label={t('rideshare-title', { defaultValue: 'Rideshare Applications' })}
        tabs={[
          { id: 'applications', label: t('view-driver-applications', { defaultValue: 'Driver applications' }) },
          { id: 'rides', label: t('view-ride-history', { defaultValue: 'Ride history' }) },
        ]}
      />
      <AdminBody>
        {view === 'rides' ? (
          <RideHistory
            rides={rides}
            loading={ridesLoading}
            status={rideStatus}
            onStatus={setRideStatus}
            query={query}
            onQuery={setQuery}
          />
        ) : (
        <>
        <Tabs
          value={status}
          onChange={(id) => setStatus(id as Status)}
          aria-label={t('application-status', { defaultValue: 'Application status' })}
          tabs={TABS.map((s) => ({ id: s, label: appStatusLabel(s, t) }))}
        />

        {loading ? (
          <AdminRowsSkeleton
            label={t('applications-loading', { defaultValue: 'Loading applications' })}
            rows={3}
            lines={['t-body', 't-body', 't-label', 't-body', 't-body']}
            widths={['10rem', '8rem', '5rem', '60%', '50%']}
            avatar={40}
            actions={2}
            listClassName="divide-y divide-site-border"
            rowClassName="py-4 first:pt-0 last:pb-0"
          />
        ) : items.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Car}
            title={t('no-applications', { status: appStatusLabel(status, t).toLowerCase(), defaultValue: 'No {{status}} applications.' })}
          />
        ) : (
          <ul className={cn('divide-y divide-site-border', arrival)}>
            {items.map((app) => (
              <li key={app.id} className="py-4 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="flex items-center gap-3">
                    <UserAvatar src={app.user.image} alt={app.user.name ?? t('user-alt', { defaultValue: 'User' })} size={40} />
                    <div>
                      <p className="t-body font-semibold text-site-text">{app.user.name ?? t('unknown', { defaultValue: 'Unknown' })}</p>
                      <p className="t-body text-site-text-muted">
                        {app.user.handle ? <Handle handle={app.user.handle} /> : app.user.email ?? app.user.id}
                      </p>
                    </div>
                  </div>
                  <span className="t-meta">
                    {fmt.relative(new Date(app.createdAt))}
                  </span>
                </div>

                <div className="mt-3 grid grid-cols-1 gap-x-8 gap-y-4 md:grid-cols-2">
                  {/* Vehicle */}
                  <div>
                    <div className="t-label">{t('vehicle-section', { defaultValue: 'Vehicle' })}</div>
                    <dl className="t-body mt-1 divide-y divide-site-border">
                      <Row label={t('vehicle-label', { defaultValue: 'Vehicle' })} value={`${app.vehicleColor} ${app.vehicleMake} ${app.vehicleModel}`} />
                      <Row label={t('year-label', { defaultValue: 'Year' })} value={String(app.vehicleYear)} />
                      <Row label={t('plate-label', { defaultValue: 'Plate' })} value={app.licensePlate} />
                      <Row label={t('class-label', { defaultValue: 'Class' })} value={rideClassName(app.vehicleClass)} />
                      <Row label={t('seats-label', { defaultValue: 'Seats' })} value={String(app.seats)} />
                    </dl>
                  </div>

                  {/* License */}
                  <div>
                    <div className="t-label">{t('drivers-license-section', { defaultValue: "Driver's license" })}</div>
                    <dl className="t-body mt-1 divide-y divide-site-border">
                      <Row label={t('license-number-label', { defaultValue: 'License #' })} value={app.licenseNumber || '—'} />
                    </dl>
                  </div>
                </div>

                {app.status === 'REJECTED' && app.rejectionReason && (
                  <p className="t-body mt-3 border-s-2 border-site-danger ps-3 text-site-danger">
                    {t('rejection-reason', { reason: app.rejectionReason, defaultValue: 'Reason: {{reason}}' })}
                  </p>
                )}

                {app.status === 'PENDING' && (
                  <div className="mt-3">
                    {rejecting === app.id ? (
                      <div className="space-y-2">
                        <Textarea aria-label={t('field-rejection-reason', { defaultValue: 'Reason for rejection' })}
                          value={reason}
                          onChange={(e) => setReason(e.target.value)}
                          rows={2}
                          maxLength={500}
                          placeholder={t('rejection-reason-placeholder', { defaultValue: 'Reason for rejection (shared with the applicant)' })}
                          className="resize-none"
                        />
                        <div className="flex gap-2">
                          <Button
                            variant="danger"
                            size="sm"
                            onClick={() => decide(app.id, 'reject', reason.trim() || undefined)}
                            loading={busy === app.id}
                          >
                            <X aria-hidden /> {t('confirm-reject', { defaultValue: 'Confirm reject' })}
                          </Button>
                          <Button
                            variant="default"
                            size="sm"
                            onClick={() => { setRejecting(null); setReason(''); }}
                          >
                            {t('cancel', { defaultValue: 'Cancel' })}
                          </Button>
                        </div>
                      </div>
                    ) : (
                      <div className="flex gap-2">
                        <Button size="sm" onClick={() => decide(app.id, 'approve')} loading={busy === app.id}>
                          <Check aria-hidden /> {t('approve', { defaultValue: 'Approve' })}
                        </Button>
                        <Button
                          size="sm"
                          variant="default"
                          onClick={() => setRejecting(app.id)}
                          disabled={busy === app.id}
                          className="text-site-danger"
                        >
                          <X aria-hidden /> {t('reject', { defaultValue: 'Reject' })}
                        </Button>
                      </div>
                    )}
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
        </>
        )}
      </AdminBody>
    </PageLayout>
  );
}

function RideHistory({
  rides,
  loading,
  status,
  onStatus,
  query,
  onQuery,
}: {
  rides: AdminRide[];
  loading: boolean;
  status: 'ALL' | RideStatus;
  onStatus: (s: 'ALL' | RideStatus) => void;
  query: string;
  onQuery: (q: string) => void;
}) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const arrival = useArrival(!loading);
  return (
    <div className="space-y-3">
      <SearchField
        value={query}
        onValueChange={onQuery}
        placeholder={t('ride-search-placeholder', { defaultValue: 'Search rider, driver, or address…' })}
        aria-label={t('ride-search-label', { defaultValue: 'Search rides' })}
      />

      <Tabs
        value={status}
        onChange={(id) => onStatus(id as 'ALL' | RideStatus)}
        aria-label={t('ride-status-filter', { defaultValue: 'Filter rides by status' })}
        tabs={RIDE_STATUS_FILTERS.map((s) => ({
          id: s,
          label: s === 'ALL' ? t('status-all', { defaultValue: 'All' }) : rideStatusLabel(s, t),
        }))}
      />

      {loading ? (
        <AdminRowsSkeleton
          label={t('rides-loading', { defaultValue: 'Loading rides' })}
          rows={4}
          lines={['t-body', 't-body', 't-body']}
          widths={['10rem', '8rem', '70%']}
          avatar={36}
          listClassName="divide-y divide-site-border"
          rowClassName="py-4 first:pt-0 last:pb-0"
        />
      ) : rides.length === 0 ? (
        <EmptyState className={arrival} icon={MapPin} title={t('no-rides-found', { defaultValue: 'No rides found.' })} />
      ) : (
        <ul className={cn('divide-y divide-site-border', arrival)}>
          {rides.map((ride) => {
                        return (
              <li key={ride.id} className="py-4 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="flex items-center gap-3">
                    <UserAvatar src={ride.rider?.image ?? null} alt={ride.rider?.name ?? t('rider-alt', { defaultValue: 'Rider' })} size={36} />
                    <div className="min-w-0">
                      <p className="t-body font-semibold text-site-text">{ride.rider?.name ?? t('unknown-rider', { defaultValue: 'Unknown rider' })}</p>
                      <p className="t-body text-site-text-muted">
                        {ride.rider?.handle ? <Handle handle={ride.rider.handle} /> : ride.rider?.email ?? '—'}
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="t-meta">{rideClassName(ride.rideClass)}</span>
                    <Badge variant={RIDE_STATUS_VARIANT[ride.status]} icon={false}>
                      {rideStatusLabel(ride.status, t)}
                    </Badge>
                  </div>
                </div>

                <div className="t-body mt-3 space-y-2 text-site-text-muted">
                  <div className="flex items-center gap-2">
                    <span className="size-2 shrink-0 rounded-full bg-site-success" aria-hidden />
                    <span className="truncate" title={ride.pickupLabel}>{ride.pickupLabel}</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <MapPin className="size-3 shrink-0 text-site-accent" aria-hidden />
                    <span className="truncate" title={ride.dropoffLabel}>{ride.dropoffLabel}</span>
                  </div>
                </div>

                <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-site-border pt-3 t-meta">
                  {ride.distanceMeters != null && (
                    <span className="flex items-center gap-1">
                      <RouteIcon className="size-3" aria-hidden /> {formatDistance(ride.distanceMeters)}
                    </span>
                  )}
                  {ride.estimatedFareCents != null && (
                    <span>{formatUsd(ride.estimatedFareCents)} {t('estimated-abbr', { defaultValue: 'est.' })}</span>
                  )}
                  <span>
                    {ride.driver ? t('driver-name', { name: ride.driver.name ?? t('unknown', { defaultValue: 'Unknown' }), defaultValue: 'Driver: {{name}}' }) : t('no-driver-matched', { defaultValue: 'No driver matched' })}
                  </span>
                  <span className="ms-auto">
                    {fmt.relative(new Date(ride.scheduledFor ?? ride.requestedAt))}
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-3 py-2">
      <dt className="shrink-0 text-site-text-muted">{label}</dt>
      <dd className="min-w-0 break-words text-end text-site-text">{value}</dd>
    </div>
  );
}
