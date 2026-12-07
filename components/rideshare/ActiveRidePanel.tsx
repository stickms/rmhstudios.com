import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { m as motion } from 'framer-motion';
import { Car, Star, Navigation, Flag, CheckCircle2, XCircle, MapPin, Crosshair } from 'lucide-react';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { RideMap } from './RideMap';
import { RideChat, type RideChatMessage } from './RideChat';
import { ReportTripButton } from './RideSafety';
import { FareBreakdown } from './FareBreakdown';
import { PayoutBreakdown } from './PayoutBreakdown';
import { TipPrompt } from './TipPrompt';
import { StarRating } from './StarRating';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { rideClassName } from '@/lib/rideshare/classes';
import { formatDistance, formatDuration, type LatLng, type RidePlace } from '@/lib/rideshare/geo';
import { useDriverLocationShare } from '@/lib/rideshare/useDriverLocationShare';
import { Spinner } from '@/components/ui/spinner';
import { rideReportable } from '@/lib/rideshare/report-window';
import { api } from '@/lib/contract/client';
import {
  rateRideApi,
  rideActionApi,
  sendRideMessageApi,
  syncRideApi,
} from '@/lib/rideshare/rideshare.contract';

type RideStatus = 'REQUESTED' | 'ACCEPTED' | 'IN_PROGRESS' | 'COMPLETED' | 'CANCELLED';

interface Vehicle {
  vehicleMake: string;
  vehicleModel: string;
  vehicleColor: string;
  vehicleYear: number;
  licensePlate: string;
  seats: number;
  lastLat: number | null;
  lastLng: number | null;
  locationUpdatedAt: string | null;
  ratingCount: number;
  ratingTotal: number;
}
interface Person {
  id: string;
  name: string | null;
  handle: string | null;
  image: string | null;
}
interface SyncRide {
  id: string;
  status: RideStatus;
  rideClass: string;
  pickupLabel: string;
  pickupLat: number;
  pickupLng: number;
  dropoffLabel: string;
  dropoffLat: number;
  dropoffLng: number;
  distanceMeters: number | null;
  durationSeconds: number | null;
  estimatedFareCents: number;
  tipCents: number;
  ratingByRider: number | null;
  ratingByDriver: number | null;
  acceptedAt: string | null;
  completedAt: string | null;
  cancelledAt: string | null;
  chatClosed: boolean;
  rider: Person;
  driver: (Person & { rideshareDriver: Vehicle | null }) | null;
  messages: RideChatMessage[];
}

const STEPS: { key: RideStatus; label: string; icon: typeof Car }[] = [
  { key: 'REQUESTED', label: 'Requested', icon: Navigation },
  { key: 'ACCEPTED', label: 'Matched', icon: Car },
  { key: 'IN_PROGRESS', label: 'On trip', icon: MapPin },
  { key: 'COMPLETED', label: 'Done', icon: Flag },
];
const STEP_ORDER: Record<RideStatus, number> = {
  REQUESTED: 0,
  ACCEPTED: 1,
  IN_PROGRESS: 2,
  COMPLETED: 3,
  CANCELLED: -1,
};

/** Location is "live" if updated within the last 2 minutes. */
function isFresh(iso: string | null): boolean {
  if (!iso) return false;
  return Date.now() - new Date(iso).getTime() < 120_000;
}

export interface ActiveRideMap {
  pickup: RidePlace;
  dropoff: RidePlace;
  driverLocation: LatLng | null;
}

export function ActiveRidePanel({
  rideId,
  currentUserId,
  onChange,
  onClose,
  onMap,
}: {
  rideId: string;
  currentUserId: string;
  onChange?: () => void;
  onClose?: () => void;
  /** When given, the page draws the trip's map itself (the rider app's full-screen map) and this panel omits its own. */
  onMap?: (map: ActiveRideMap | null) => void;
}) {
  const { t } = useTranslation("c-rideshare");
  const refusalText = useRefusalText();
  const confirm = useConfirm();
  const [ride, setRide] = useState<SyncRide | null>(null);
  const [role, setRole] = useState<'rider' | 'driver'>('rider');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const lastStatus = useRef<RideStatus | null>(null);
  const intervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  // Latest-wins token for `sync` (a slow poll must not overwrite a newer
  // response, or land on a different ride), and a flag that pauses the poll
  // while an action is in flight so it can't paint the pre-action state.
  const syncSeq = useRef(0);
  const actingRef = useRef(false);
  // The star value being submitted; the stars go read-only while it is set.
  const [rating, setRating] = useState<number | null>(null);

  // A different ride: drop everything that belonged to the previous one.
  useEffect(() => {
    syncSeq.current += 1;
    lastStatus.current = null;
    actingRef.current = false;
    setRide(null);
    setLoading(true);
    setBusy(false);
    setRating(null);
  }, [rideId]);

  const sync = useCallback(async () => {
    const seq = ++syncSeq.current;
    try {
      const data = await api(syncRideApi, { params: { id: rideId }, retries: 0 });
      if (seq !== syncSeq.current) return;
      // The panel only renders matched trips, so the SCHEDULED state the wire type
      // allows never reaches it.
      setRide(data.ride as SyncRide);
      setRole(data.role);
      if (lastStatus.current && lastStatus.current !== data.ride.status) {
        onChange?.();
      }
      lastStatus.current = data.ride.status as RideStatus;
      // Stop polling once the trip is over — nothing else will change.
      if ((data.ride.status === 'COMPLETED' || data.ride.status === 'CANCELLED') && intervalRef.current) {
        clearInterval(intervalRef.current);
        intervalRef.current = null;
      }
    } catch {
      /* transient — the next poll retries */
    } finally {
      if (seq === syncSeq.current) setLoading(false);
    }
  }, [rideId, onChange]);

  useEffect(() => {
    sync();
    intervalRef.current = setInterval(() => {
      if (!actingRef.current) void sync();
    }, 4000);
    return () => {
      if (intervalRef.current) clearInterval(intervalRef.current);
    };
  }, [sync]);

  const isDriver = role === 'driver';
  const status = ride?.status;
  const sharingActive = isDriver && (status === 'ACCEPTED' || status === 'IN_PROGRESS');
  const locationState = useDriverLocationShare(sharingActive);

  async function act(action: 'start' | 'complete' | 'cancel') {
    if (actingRef.current) return;
    if (action === 'cancel' && !(await confirm({ title: t("cancel-this-ride", { defaultValue: "Cancel this ride?" }), danger: true }))) return;
    if (actingRef.current) return;
    actingRef.current = true;
    setBusy(true);
    try {
      await api(rideActionApi, { params: { id: rideId }, body: { action } });
      await sync();
      onChange?.();
    } catch (e) {
      toast.error(refusalText.maybe(e) || t("action-failed", { defaultValue: "Action failed." }));
    } finally {
      actingRef.current = false;
      setBusy(false);
    }
  }

  async function sendMessage(content: string) {
    try {
      await api(sendRideMessageApi, { params: { id: rideId }, body: { content } });
    } catch (e) {
      toast.error(refusalText.maybe(e) || t("could-not-send-message", { defaultValue: "Could not send message." }));
      return;
    }
    sync();
  }

  async function rate(value: number) {
    if (rating !== null) return;
    setRating(value);
    try {
      await api(rateRideApi, { params: { id: rideId }, body: { rating: value } });
      // Stays read-only at the submitted value until sync reports it.
      toast.success(t("thanks-for-rating", { defaultValue: "Thanks for your rating!" }));
      sync();
    } catch (e) {
      setRating(null);
      toast.error(refusalText.maybe(e) || t("could-not-submit-rating", { defaultValue: "Could not submit rating." }));
    }
  }

  async function tip(cents: number) {
    try {
      await api(rideActionApi, { params: { id: rideId }, body: { action: 'tip', tipCents: cents } });
    } catch (e) {
      toast.error(refusalText.maybe(e) || t("could-not-add-tip", { defaultValue: "Could not add your tip." }));
      return;
    }
    toast.success(t("tip-sent", { defaultValue: "Tip sent — thank you!" }));
    await sync();
  }

  // Hand the trip's map to the page, but only when what is drawn has changed: a poll that finds the same trip does not
  // redraw the route.
  const mapKey = ride
    ? JSON.stringify([ride.pickupLat, ride.pickupLng, ride.dropoffLat, ride.dropoffLng, !isDriver ? ride.driver?.rideshareDriver?.lastLat : null, !isDriver ? ride.driver?.rideshareDriver?.lastLng : null])
    : null;
  useEffect(() => {
    if (!onMap) return;
    if (!ride) {
      onMap(null);
      return;
    }
    const v = ride.driver?.rideshareDriver ?? null;
    const loc: LatLng | null =
      !isDriver && v?.lastLat != null && v?.lastLng != null && isFresh(v.locationUpdatedAt) ? { lat: v.lastLat, lng: v.lastLng } : null;
    onMap({
      pickup: { label: ride.pickupLabel, lat: ride.pickupLat, lng: ride.pickupLng },
      dropoff: { label: ride.dropoffLabel, lat: ride.dropoffLat, lng: ride.dropoffLng },
      driverLocation: loc,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- mapKey stands for the coordinates read above
  }, [mapKey, onMap]);
  useEffect(() => () => onMap?.(null), [onMap]);

  if (loading) {
    return (
      <div className="flex justify-center rounded-site py-12">
        <Spinner size={24} className="text-site-text-muted" />
      </div>
    );
  }
  if (!ride) return null;

  const driverVehicle = ride.driver?.rideshareDriver ?? null;
  const driverLoc: LatLng | null =
    !isDriver && driverVehicle?.lastLat != null && driverVehicle?.lastLng != null && isFresh(driverVehicle.locationUpdatedAt)
      ? { lat: driverVehicle.lastLat, lng: driverVehicle.lastLng }
      : null;
  const driverRatingAvg =
    driverVehicle && driverVehicle.ratingCount > 0
      ? (driverVehicle.ratingTotal / driverVehicle.ratingCount).toFixed(1)
      : null;

  const other = isDriver ? ride.rider : ride.driver;
  const myRatingGiven = isDriver ? ride.ratingByDriver : ride.ratingByRider;
  const chatDisabled = status !== 'ACCEPTED' && status !== 'IN_PROGRESS';

  return (
    <motion.div initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} className="space-y-4">
      {/* Status timeline */}
      <div className="py-5">
        <div className="mb-4 flex items-center justify-between">
          <h2 className="text-lg font-semibold text-site-text">{rideClassName(ride.rideClass)}</h2>
          {status === 'CANCELLED' ? (
            <span className="flex items-center gap-1 rounded-full bg-site-surface-hover px-2.5 py-1 text-xs font-medium text-site-text-muted">
              <XCircle className="h-3.5 w-3.5" /> {t("cancelled", { defaultValue: "Cancelled" })}
            </span>
          ) : (
            <span className="text-xs text-site-text-muted">
              {formatDistance(ride.distanceMeters)} · {formatDuration(ride.durationSeconds)}
            </span>
          )}
        </div>

        {status !== 'CANCELLED' && (
          <div className="flex items-center">
            {STEPS.map((step, i) => {
              const reached = STEP_ORDER[status!] >= STEP_ORDER[step.key];
              return (
                <div key={step.key} className="flex flex-1 items-center last:flex-none">
                  <div className="flex flex-col items-center gap-1">
                    <div
                      className={`flex h-9 w-9 items-center justify-center rounded-full transition-colors ${
                        reached ? 'bg-site-accent text-(--site-accent-fg)' : 'bg-site-surface-hover text-site-text-muted'
                      }`}
                    >
                      <step.icon className="h-4 w-4" />
                    </div>
                    <span className={`text-xs ${reached ? 'text-site-text' : 'text-site-text-muted'}`}>
                      {step.key === 'REQUESTED' ? t("step-requested", { defaultValue: "Requested" })
                        : step.key === 'ACCEPTED' ? t("step-matched", { defaultValue: "Matched" })
                        : step.key === 'IN_PROGRESS' ? t("step-on-trip", { defaultValue: "On trip" })
                        : t("step-done", { defaultValue: "Done" })}
                    </span>
                  </div>
                  {i < STEPS.length - 1 && (
                    <div
                      className={`mx-1 h-0.5 flex-1 rounded ${
                        STEP_ORDER[status!] > STEP_ORDER[step.key] ? 'bg-site-accent' : 'bg-site-surface-hover'
                      }`}
                    />
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Other party */}
      {other && (
        <div className="flex items-center gap-3 py-5">
          <div className="flex h-11 w-11 items-center justify-center rounded-full bg-site-accent/15 text-site-accent">
            <Car className="h-5 w-5" />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <span className="font-semibold text-site-text">{other.name ?? (isDriver ? t("your-rider", { defaultValue: "Your rider" }) : t("your-driver", { defaultValue: "Your driver" }))}</span>
              {!isDriver && driverRatingAvg && (
                <span className="flex items-center gap-0.5 text-xs text-site-warning">
                  <Star className="h-3 w-3 fill-site-warning" /> {driverRatingAvg}
                </span>
              )}
            </div>
            {!isDriver && driverVehicle && (
              <p className="truncate text-xs text-site-text-muted">
                {driverVehicle.vehicleColor} {driverVehicle.vehicleMake} {driverVehicle.vehicleModel} ·{' '}
                <span className="font-medium text-site-text">{driverVehicle.licensePlate}</span>
              </p>
            )}
          </div>
        </div>
      )}

      {/* Driver location-sharing hint */}
      {sharingActive && (
        <div className="flex items-center gap-2 py-2.5 text-xs">
          <Crosshair className={`h-4 w-4 ${locationState === 'sharing' ? 'text-site-success' : 'text-site-warning'}`} />
          <span className="text-site-text-muted">
            {locationState === 'sharing'
              ? t("location-sharing", { defaultValue: "Sharing your live location with the rider." })
              : locationState === 'denied'
                ? t("location-denied", { defaultValue: "Enable location access so your rider can track your approach." })
                : locationState === 'unavailable'
                  ? t("location-unavailable", { defaultValue: "Live location isn't available on this device." })
                  : t("location-starting", { defaultValue: "Starting location sharing…" })}
          </span>
        </div>
      )}

      {/* Map */}
      {!onMap && <RideMap
        pickup={{ label: ride.pickupLabel, lat: ride.pickupLat, lng: ride.pickupLng }}
        dropoff={{ label: ride.dropoffLabel, lat: ride.dropoffLat, lng: ride.dropoffLng }}
        driverLocation={driverLoc}
        className="h-64"
      />}

      {/* Fare (rider) / pay (driver) */}
      {isDriver ? (
        <PayoutBreakdown
          fareCents={ride.estimatedFareCents}
          tipCents={ride.tipCents}
          estimate={status !== 'COMPLETED'}
        />
      ) : (
        <FareBreakdown distanceMeters={ride.distanceMeters} durationSeconds={ride.durationSeconds} classId={ride.rideClass} />
      )}

      {/* Chat */}
      <RideChat
        messages={ride.messages}
        currentUserId={currentUserId}
        onSend={sendMessage}
        disabled={chatDisabled}
        closed={ride.chatClosed && !chatDisabled}
        otherName={other?.name ?? undefined}
      />

      {/* A trip with a matched driver can be reported by either party, for 30 days after it ends or is cancelled */}
      {rideReportable({
        hasDriver: !!ride.driver,
        acceptedAt: ride.acceptedAt,
        completedAt: ride.completedAt,
        cancelledAt: ride.cancelledAt,
      }) && (
        <ReportTripButton rideId={ride.id} />
      )}

      {/* Completed → rate */}
      {status === 'COMPLETED' && (
        <div className="py-5 text-center">
          <CheckCircle2 className="mx-auto h-8 w-8 text-site-success" />
          <h3 className="mt-2 font-semibold text-site-text">
            {myRatingGiven ? t("thanks-for-riding", { defaultValue: "Thanks for riding with RMH!" }) : (isDriver ? t("rate-your-rider", { defaultValue: "Rate your rider" }) : t("rate-your-driver", { defaultValue: "Rate your driver" }))}
          </h3>
          {myRatingGiven ? (
            <div className="mt-2 flex justify-center">
              <StarRating value={myRatingGiven} readOnly size={22} />
            </div>
          ) : (
            <div className="mt-3 flex justify-center">
              {rating !== null ? (
                <StarRating value={rating} readOnly size={30} />
              ) : (
                <StarRating value={0} onChange={rate} size={30} />
              )}
            </div>
          )}
        </div>
      )}

      {/* Completed → rider can tip the driver */}
      {status === 'COMPLETED' && !isDriver && ride.driver && (
        <TipPrompt fareCents={ride.estimatedFareCents} tipCents={ride.tipCents} onTip={tip} />
      )}

      {/* Dismiss a finished trip */}
      {(status === 'COMPLETED' || status === 'CANCELLED') && onClose && (
        <Button type="button" variant="default" className="w-full" onClick={onClose}>
          {t("done", { defaultValue: "Done" })}
        </Button>
      )}

      {/* Actions */}
      {status !== 'COMPLETED' && status !== 'CANCELLED' && (
        <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
          {isDriver && status === 'ACCEPTED' && (
            <Button className="sm:flex-1" onClick={() => act('start')} disabled={busy}>
              <Navigation aria-hidden /> {t("start-trip", { defaultValue: "Start trip" })}
            </Button>
          )}
          {isDriver && status === 'IN_PROGRESS' && (
            <Button className="bg-site-success text-site-success-fg sm:flex-1" onClick={() => act('complete')} disabled={busy}>
              <Flag aria-hidden /> {t("complete-trip", { defaultValue: "Complete trip" })}
            </Button>
          )}
          <Button variant="default" className="text-site-danger" onClick={() => act('cancel')} disabled={busy}>
            <XCircle aria-hidden /> {t("cancel", { defaultValue: "Cancel" })}
          </Button>
        </div>
      )}
    </motion.div>
  );
}
