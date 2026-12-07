/**
 * RMH Cars: request a ride (/rmh-cars/ride). Ported from the rideshare's own page with
 * every call, poll and panel intact; only the frame around it is the Mews'.
 */
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { m as motion } from 'framer-motion';
import {
  Loader2,
  Navigation,
  Route as RouteIcon,
  Car,
  CheckCircle2,
  CalendarClock,
  Clock,
  RefreshCw,
  XCircle,
} from 'lucide-react';
import { toast } from '@/lib/toast';
import { formatWeekdayDateTime } from '@/lib/format-date';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { EmptyState } from '@/components/ui/empty-state';
import { Input } from '@/components/ui/input';
import { Spinner } from '@/components/ui/spinner';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { useSession } from '@/components/Providers';
import { LocationSearch, type SavedPlaceOption } from '@/components/rideshare/LocationSearch';
import { RideMap } from '@/components/rideshare/RideMap';
import { FareFigure } from '@/components/rideshare/FareFigure';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RideClassPicker } from '@/components/rideshare/RideClassPicker';
import { FareBreakdown } from '@/components/rideshare/FareBreakdown';
import { ActiveRidePanel, type ActiveRideMap } from '@/components/rideshare/ActiveRidePanel';
import { ReportTripButton } from '@/components/rideshare/RideSafety';
import { withinRideReportWindow } from '@/lib/rideshare/report-window';
import { SavedPlaces } from '@/components/rideshare/SavedPlaces';
import { fareBreakdown, formatDistance, type RidePlace } from '@/lib/rideshare/geo';
import { RIDE_CLASSES, rideClassName, type RideClassId } from '@/lib/rideshare/classes';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import {
  createRideApi,
  listRidesApi,
  listSavedPlacesApi,
  rideActionApi,
  rideDirectionsApi,
} from '@/lib/rideshare/rideshare.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

interface RideVehicle {
  vehicleMake: string;
  vehicleModel: string;
  vehicleColor: string;
  vehicleYear: number;
  licensePlate: string;
  seats: number;
}
interface RidePerson {
  id: string;
  name: string | null;
  handle: string | null;
  image: string | null;
}
interface Ride {
  id: string;
  rideClass: string;
  status: 'SCHEDULED' | 'REQUESTED' | 'ACCEPTED' | 'IN_PROGRESS' | 'COMPLETED' | 'CANCELLED';
  pickupLabel: string;
  dropoffLabel: string;
  distanceMeters: number | null;
  durationSeconds: number | null;
  requestedAt: string;
  scheduledFor: string | null;
  acceptedAt: string | null;
  completedAt: string | null;
  cancelledAt: string | null;
  driver: (RidePerson & { rideshareDriver: RideVehicle | null }) | null;
}

const STATUS_META: Record<
  Ride['status'],
  { label: string; variant: 'default' | 'warning' | 'success' }
> = {
  SCHEDULED: { label: 'Scheduled', variant: 'default' },
  REQUESTED: { label: 'Finding a driver', variant: 'warning' },
  ACCEPTED: { label: 'Driver on the way', variant: 'default' },
  IN_PROGRESS: { label: 'On your trip', variant: 'default' },
  COMPLETED: { label: 'Completed', variant: 'success' },
  CANCELLED: { label: 'Cancelled', variant: 'default' },
};

const ACTIVE = new Set<Ride['status']>(['REQUESTED', 'ACCEPTED', 'IN_PROGRESS']);

/** Minimum selectable datetime-local value (now + 5 min), in local time. */
function minScheduleValue(): string {
  const d = new Date(Date.now() + 5 * 60 * 1000 - new Date().getTimezoneOffset() * 60 * 1000);
  return d.toISOString().slice(0, 16);
}

export function RidePage() {
  const { t } = useTranslation('rideshare');
  const refusalText = useRefusalText();
  const fmt = useLocaleFormat();
  const { data: session, isPending } = useSession();
  // While a trip is in flight its panel hands over the route to draw, so the one big map follows the trip.
  const [tripMap, setTripMap] = useState<ActiveRideMap | null>(null);

  const [pickup, setPickup] = useState<RidePlace | null>(null);
  const [dropoff, setDropoff] = useState<RidePlace | null>(null);
  const [rideClass, setRideClass] = useState<RideClassId>('RMH_X');
  const [notes, setNotes] = useState('');
  const [scheduleMode, setScheduleMode] = useState(false);
  const [scheduledFor, setScheduledFor] = useState('');

  const [routeInfo, setRouteInfo] = useState<{
    distanceMeters: number;
    durationSeconds: number;
  } | null>(null);
  const [routing, setRouting] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const [rides, setRides] = useState<Ride[]>([]);
  const [loadingRides, setLoadingRides] = useState(true);
  const [savedPlaces, setSavedPlaces] = useState<SavedPlaceOption[]>([]);
  const arrival = useArrival(!isPending);
  // The ride rows animate themselves; only the empty history needs the M9 fade.
  const ridesArrival = useArrival(!loadingRides);

  const loadRides = useCallback(async () => {
    try {
      const data = await api(listRidesApi, { query: { scope: 'mine' }, retries: 0 });
      setRides(data.rides ?? []);
    } catch {
      /* a failed load leaves the list as it was */
    } finally {
      setLoadingRides(false);
    }
  }, []);

  const loadPlaces = useCallback(async () => {
    try {
      const data = await api(listSavedPlacesApi, { retries: 0 });
      setSavedPlaces(
        (data.places ?? []).map((p) => ({
          id: p.id,
          savedLabel: p.label,
          label: p.address,
          lat: p.lat,
          lng: p.lng,
        })),
      );
    } catch {
      /* a failed read leaves the list as it was */
    }
  }, []);

  useEffect(() => {
    if (session) {
      loadRides();
      loadPlaces();
    } else {
      setLoadingRides(false);
    }
  }, [session, loadRides, loadPlaces]);

  // Fetch road distance/duration whenever both endpoints are set.
  useEffect(() => {
    // A new pair of endpoints: the previous route's fare no longer applies.
    setRouteInfo(null);
    if (!pickup || !dropoff) {
      setRouting(false);
      return;
    }
    const abort = new AbortController();
    let cancelled = false;
    setRouting(true);
    const params = new URLSearchParams({
      fromLat: String(pickup.lat),
      fromLng: String(pickup.lng),
      toLat: String(dropoff.lat),
      toLng: String(dropoff.lng),
    });
    api(rideDirectionsApi, {
      query: Object.fromEntries(params),
      signal: abort.signal,
      retries: 0,
    })
      .then((data) => {
        if (cancelled) return;
        if (typeof data.distanceMeters === 'number') {
          setRouteInfo({
            distanceMeters: data.distanceMeters,
            durationSeconds: data.durationSeconds,
          });
        }
      })
      .catch(() => {})
      .finally(() => !cancelled && setRouting(false));
    return () => {
      cancelled = true;
      abort.abort();
      // The next run (if any) sets it again; a cleared endpoint must not
      // leave the spinner on.
      setRouting(false);
    };
  }, [pickup, dropoff]);

  const fareLabels = useMemo(() => {
    if (!routeInfo) return undefined;
    const out: Partial<Record<RideClassId, string>> = {};
    for (const c of RIDE_CLASSES) {
      out[c.id] = fmt.number(fareBreakdown(routeInfo.distanceMeters, routeInfo.durationSeconds, c.id).totalCents / 100, { style: 'currency', currency: 'USD' });
    }
    return out;
  }, [routeInfo, fmt]);

  const activeRide = rides.find((r) => ACTIVE.has(r.status));

  // Keep the live panel mounted through completion (so the rider can rate) until
  // they dismiss it; a fresh active ride re-focuses automatically.
  const [focusRideId, setFocusRideId] = useState<string | null>(null);
  useEffect(() => {
    if (activeRide) setFocusRideId(activeRide.id);
  }, [activeRide?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  async function submit() {
    if (!pickup || !dropoff) {
      toast.error(
        t('error-missing-locations', { defaultValue: 'Please set both a pickup and a drop-off.' }),
      );
      return;
    }
    if (scheduleMode && !scheduledFor) {
      toast.error(
        t('error-missing-schedule-time', {
          defaultValue: 'Pick a date and time for your scheduled ride.',
        }),
      );
      return;
    }
    setSubmitting(true);
    try {
      await api(createRideApi, {
        body: {
          rideClass,
          pickupLabel: pickup.label,
          pickupLat: pickup.lat,
          pickupLng: pickup.lng,
          dropoffLabel: dropoff.label,
          dropoffLat: dropoff.lat,
          dropoffLng: dropoff.lng,
          notes: notes.trim() || undefined,
          scheduledFor:
            scheduleMode && scheduledFor ? new Date(scheduledFor).toISOString() : undefined,
        },
      });
      toast.success(
        scheduleMode
          ? t('success-ride-scheduled', {
              defaultValue: "Ride scheduled! We'll match a driver near your pickup time.",
            })
          : t('success-ride-requested', {
              defaultValue: 'Ride requested! Hang tight while we find a driver.',
            }),
      );
      setPickup(null);
      setDropoff(null);
      setNotes('');
      setRouteInfo(null);
      setScheduleMode(false);
      setScheduledFor('');
      loadRides();
    } catch (e) {
      if (e instanceof HttpError) {
        toast.error(
          refusalText.maybe(e) || t('error-request-failed', { defaultValue: 'Could not request your ride.' }),
        );
      } else {
        toast.error(t('error-generic', { defaultValue: 'Something went wrong. Please try again.' }));
      }
    } finally {
      setSubmitting(false);
    }
  }

  async function cancelScheduled(id: string) {
    try {
      await api(rideActionApi, { params: { id }, body: { action: 'cancel' } });
      toast.success(t('success-ride-cancelled', { defaultValue: 'Scheduled ride cancelled.' }));
      loadRides();
    } catch (e) {
      toast.error(refusalText.maybe(e) || t('error-cancel-failed', { defaultValue: 'Could not cancel.' }));
    }
  }

  const title = t('page-title', { defaultValue: 'Request a ride' });

  if (isPending) {
    return (
      <div className="rmhc-pg rmhc-site-tokens rd-bare" data-pg="ride">
        <Spinner className="text-site-text-muted" />
      </div>
    );
  }

  if (!session) {
    return (
      <div className="rmhc-pg rmhc-site-tokens rd-bare" data-pg="ride">
        <SignedOutPrompt
          className={arrival}
          icon={Navigation}
          callbackURL="/rmh-cars/ride"
          title={t('sign-in-heading', { defaultValue: 'Sign in to request a ride' })}
          description={t('sign-in-description', {
            defaultValue: 'You need an RMH account to use RMH Rideshare.',
          })}
          actionLabel={t('sign-in-button', { defaultValue: 'Sign in' })}
        />
      </div>
    );
  }

  const upcomingRides = rides.filter((r) => r.status === 'SCHEDULED');
  const pastRides = rides.filter((r) => r.id !== focusRideId && r.status !== 'SCHEDULED');
    const estimateCents = routeInfo
    ? fareBreakdown(routeInfo.distanceMeters, routeInfo.durationSeconds, rideClass).totalCents
    : null;
  const requestLabel = scheduleMode
    ? t('schedule-ride-button', { rideClass: rideClassName(rideClass), defaultValue: 'Schedule {{rideClass}}' })
    : t('request-ride-button', { rideClass: rideClassName(rideClass), defaultValue: 'Request {{rideClass}}' });

  return (
    <div className={cn('rmhc-pg rd-app rmhc-site-tokens', arrival)} data-pg="ride">
      <div className="rd-sheet">
        {focusRideId ? (
          /* The live trip takes the sheet over while a ride is in flight; the map beside it follows the trip. */
          <div className="rd-live">
            <h1 className="rd-title">{title}</h1>
            <ActiveRidePanel
              rideId={focusRideId}
              currentUserId={session.user.id}
              onChange={loadRides}
              onMap={setTripMap}
              onClose={() => {
                setFocusRideId(null);
                setTripMap(null);
                loadRides();
              }}
            />
          </div>
        ) : (
          <>
            <div className="rd-sheet-body">
              <h1 className="rd-title">{title}</h1>

              <section className="rd-step" aria-labelledby="rd-where">
                <h2 id="rd-where">{t('where-to-heading', { defaultValue: 'Where to?' })}</h2>
                <LocationSearch
                  label={t('pickup-label', { defaultValue: 'Pickup' })}
                  value={pickup}
                  onSelect={setPickup}
                  dotClassName="bg-site-success"
                  placeholder={t('pickup-placeholder', { defaultValue: 'Enter pickup location' })}
                  savedPlaces={savedPlaces}
                  allowCurrentLocation
                />
                <LocationSearch
                  label={t('dropoff-label', { defaultValue: 'Drop-off' })}
                  value={dropoff}
                  onSelect={setDropoff}
                  dotClassName="bg-site-accent"
                  placeholder={t('dropoff-placeholder', { defaultValue: 'Enter destination' })}
                  savedPlaces={savedPlaces}
                  allowCurrentLocation
                />
                {routing && !routeInfo && (
                  <p className="rd-calc" role="status">
                    <Loader2 className="h-4 w-4 animate-spin" aria-hidden />{' '}
                    {t('calculating-route', { defaultValue: 'Calculating route…' })}
                  </p>
                )}
              </section>

              <section className="rd-step" aria-labelledby="rd-pick">
                <h2 id="rd-pick">{t('pick-your-ride-heading', { defaultValue: 'Pick your ride' })}</h2>
                <RideClassPicker value={rideClass} onChange={setRideClass} fareLabels={fareLabels} />
              </section>

              {routeInfo ? (
                <FareBreakdown
                  rowsOnly
                  distanceMeters={routeInfo.distanceMeters}
                  durationSeconds={routeInfo.durationSeconds}
                  classId={rideClass}
                />
              ) : null}

              <div className="rd-step">
                <label htmlFor="ride-notes" className="mb-0 block text-sm font-medium text-site-text">
                  {t('notes-label', { defaultValue: 'Notes for your driver (optional)' })}
                </label>
                <Textarea
                  id="ride-notes"
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  maxLength={500}
                  rows={2}
                  className="resize-none"
                  placeholder={t('notes-placeholder', { defaultValue: "e.g. I'll be by the main entrance" })}
                />
              </div>

              <div className="rd-step">
                <div className="flex items-center justify-between gap-3">
                  <span id="ride-schedule-label" className="flex items-center gap-2 text-sm font-medium text-site-text">
                    <CalendarClock className="h-4 w-4 text-site-accent" aria-hidden />{' '}
                    {t('schedule-for-later', { defaultValue: 'Schedule for later' })}
                  </span>
                  <Switch checked={scheduleMode} onCheckedChange={setScheduleMode} aria-labelledby="ride-schedule-label" />
                </div>
                {scheduleMode && (
                  <Input
                    type="datetime-local"
                    value={scheduledFor}
                    min={minScheduleValue()}
                    onChange={(e) => setScheduledFor(e.target.value)}
                    aria-label={t('schedule-for-later', { defaultValue: 'Schedule for later' })}
                  />
                )}
              </div>
            </div>

            <div className="rd-request">
              <div className="rd-fare-bar">
                <p className="rd-fare-label">
                  <span className="rd-seg">{t('estimated-fare', { defaultValue: 'Estimated fare' })}</span>{' '}
                  <span className="rd-seg rd-seg-class">{rideClassName(rideClass)}</span>
                </p>
                <FareFigure cents={estimateCents} />
                {estimateCents == null && (
                  <p className="rd-fare-note">
                    {t('fare-waiting', { defaultValue: 'Set a pickup and a drop-off and the fare appears here.' })}
                  </p>
                )}
              </div>
              <Button className="rd-go" onClick={submit} loading={submitting} disabled={!pickup || !dropoff}>
                {scheduleMode ? <CalendarClock aria-hidden /> : <Car aria-hidden />}
                {requestLabel}
                              </Button>
            </div>
          </>
        )}

        <div className="rd-more">
          {upcomingRides.length > 0 && (
            <section className="rd-step" aria-labelledby="rd-upcoming">
              <h2 id="rd-upcoming">{t('upcoming-rides-heading', { defaultValue: 'Upcoming rides' })}</h2>
              <ul className="rd-list">
                {upcomingRides.map((ride) => (
                  <motion.li key={ride.id} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}>
                    <div className="rd-trip-head">
                      <span>{rideClassName(ride.rideClass)}</span>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="min-h-11 shrink-0 text-site-danger"
                        onClick={() => cancelScheduled(ride.id)}
                      >
                        <XCircle aria-hidden /> {t('cancel-button', { defaultValue: 'Cancel' })}
                      </Button>
                    </div>
                    {ride.scheduledFor && (
                      <p className="rd-trip-meta">
                        <Clock className="h-3 w-3" aria-hidden /> {formatWeekdayDateTime(new Date(ride.scheduledFor))}
                      </p>
                    )}
                    <p className="rd-trip-line" title={`${ride.pickupLabel} → ${ride.dropoffLabel}`}>
                      <span>{ride.pickupLabel} → {ride.dropoffLabel}</span>
                    </p>
                  </motion.li>
                ))}
              </ul>
            </section>
          )}

          <section className="rd-step" aria-labelledby="rd-history">
            <div className="flex items-center justify-between gap-3">
              <h2 id="rd-history">{t('ride-history-heading', { defaultValue: 'Ride history' })}</h2>
              <IconButton
                type="button"
                icon={RefreshCw}
                size="icon-xs"
                label={t('refresh-button', { defaultValue: 'Refresh' })}
                onClick={loadRides}
              />
            </div>
            {loadingRides ? (
              <div className="flex justify-center py-6">
                <Spinner size={20} className="text-site-text-muted" />
              </div>
            ) : pastRides.length === 0 ? (
              <EmptyState
                className={ridesArrival}
                icon={Car}
                title={
                  focusRideId || upcomingRides.length > 0
                    ? t('past-trips-placeholder', { defaultValue: 'Your past trips will appear here.' })
                    : t('no-rides-placeholder', { defaultValue: 'No rides yet. Request your first ride!' })
                }
              />
            ) : (
              <ul className="rd-list">
                {pastRides.map((ride) => (
                  <motion.li key={ride.id} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}>
                    <div className="rd-trip-head">
                      <span>{rideClassName(ride.rideClass)}</span>
                      <Badge variant={STATUS_META[ride.status].variant}>{STATUS_META[ride.status].label}</Badge>
                    </div>
                    <p className="rd-trip-line">
                      <span className="rd-dot rd-dot-from" aria-hidden="true" />
                      <span title={ride.pickupLabel}>{ride.pickupLabel}</span>
                    </p>
                    <p className="rd-trip-line">
                      <span className="rd-dot rd-dot-to" aria-hidden="true" />
                      <span title={ride.dropoffLabel}>{ride.dropoffLabel}</span>
                    </p>
                    <p className="rd-trip-meta">
                      {ride.distanceMeters != null && (
                        <span className="flex items-center gap-1">
                          <RouteIcon className="h-3 w-3" aria-hidden /> {formatDistance(ride.distanceMeters)}
                        </span>
                      )}
                      {ride.status === 'COMPLETED' && (
                        <span className="flex items-center gap-1">
                          <CheckCircle2 className="h-3 w-3" aria-hidden /> {t('done-label', { defaultValue: 'Done' })}
                        </span>
                      )}
                    </p>
                    {ride.driver && ride.acceptedAt && withinRideReportWindow(ride.completedAt ?? ride.cancelledAt) && (
                      <ReportTripButton rideId={ride.id} className="mt-2" />
                    )}
                  </motion.li>
                ))}
              </ul>
            )}
          </section>

          {!focusRideId && <SavedPlaces places={savedPlaces} onChanged={loadPlaces} />}
        </div>
      </div>

      <div className="rd-mapwrap">
        {focusRideId ? (
          <RideMap pickup={tripMap?.pickup ?? null} dropoff={tripMap?.dropoff ?? null} driverLocation={tripMap?.driverLocation} fill />
        ) : (
          <RideMap pickup={pickup} dropoff={dropoff} fill />
        )}
      </div>
    </div>
  );
}
