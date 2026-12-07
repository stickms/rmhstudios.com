/**
 * RMH Cars: the driver's application and cockpit (/rmh-cars/drive), design doc 5.10. Every call, poll and panel of the
 * rideshare's own page is intact; what changed is how it reads: B612 Mono readouts, an annunciator row of lamps (each a
 * shape and a word), an odometer for earnings, the open requests as a ledger and the earnings detail in a logbook drawer.
 */
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { m as motion } from 'framer-motion';
import {
  ShieldCheck,
  Clock,
  XCircle,
  Car,
  CalendarClock,
  RefreshCw,
} from 'lucide-react';
import { toast } from '@/lib/toast';
import { formatWeekdayTime } from '@/lib/format-date';
import { Notice } from '@/components/ui/rules';
import { Badge } from '@/components/ui/badge';
import { IconButton } from '@/components/ui/icon-button';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Input } from '@/components/ui/input';
import { Tabs } from '@/components/ui/tabs';
import { Spinner } from '@/components/ui/spinner';
import { Switch } from '@/components/ui/switch';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useSession } from '@/components/Providers';
import { ActiveRidePanel, type ActiveRideMap } from '@/components/rideshare/ActiveRidePanel';
import { DriverEarnings, useDriverEarnings } from '@/components/rideshare/DriverEarnings';
import { Odometer } from '@/components/rideshare/Odometer';
import { RideMap } from '@/components/rideshare/RideMap';
import { RIDE_CLASSES, rideClassName, type RideClassId } from '@/lib/rideshare/classes';
import { formatDistance, formatDuration, payoutBreakdown } from '@/lib/rideshare/geo';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import {
  applyToDriveApi,
  getDriverApi,
  listRidesApi,
  rideActionApi,
  setDriverOnlineApi,
} from '@/lib/rideshare/rideshare.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

interface DriverRecord {
  status: 'PENDING' | 'APPROVED' | 'REJECTED';
  vehicleMake: string;
  vehicleModel: string;
  vehicleYear: number;
  vehicleColor: string;
  licensePlate: string;
  vehicleClass: string;
  seats: number;
  isOnline: boolean;
  ratingCount: number;
  ratingAvg: number | null;
  rejectionReason: string | null;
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
  estimatedFareCents: number;
  scheduledFor: string | null;
  notes: string | null;
  rider: RidePerson;
}

export function DrivePage() {
  const { t } = useTranslation('rideshare');
  const { data: session, isPending } = useSession();
  const [driver, setDriver] = useState<DriverRecord | null>(null);
  const [loading, setLoading] = useState(true);
  const arrival = useArrival(!(isPending || loading));

  const loadDriver = useCallback(async () => {
    try {
      const data = await api(getDriverApi, { retries: 0 });
      setDriver(data.driver);
    } catch {
      /* a failed load leaves the driver record as it was */
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (session) loadDriver();
    else setLoading(false);
  }, [session, loadDriver]);

  const title = t('drive-page-title', { defaultValue: 'Drive with RMH' });

  if (isPending || loading) {
    return (
      <div className="rmhc-pg rmhc-site-tokens dv-bare" data-pg="drive">
        <Spinner className="text-site-text-muted" />
      </div>
    );
  }

  if (!session) {
    return (
      <div className="rmhc-pg rmhc-site-tokens dv-bare" data-pg="drive">
        <SignedOutPrompt
          className={arrival}
          icon={Car}
          callbackURL="/rmh-cars/drive"
          title={t('sign-in-to-drive', { defaultValue: 'Sign in to drive' })}
          description={t('sign-in-required', {
            defaultValue: 'You need an RMH account to apply as a driver.',
          })}
        />
      </div>
    );
  }

  if (driver?.status === 'APPROVED') {
    return (
      <div className={cn('rmhc-pg rmhc-site-tokens dv-app', arrival)} data-pg="drive">
        <DriverDashboard driver={driver} currentUserId={session.user.id} onDriverChange={loadDriver} title={title} />
      </div>
    );
  }

  return (
    <div className={cn('rmhc-pg rmhc-site-tokens dv-app dv-plain', arrival)} data-pg="drive">
      <div className="dv-plain-body">
        <h1 className="dv-title">{title}</h1>
        {driver?.status === 'PENDING' ? (
          <PendingState />
        ) : (
          <ApplicationForm rejected={driver?.status === 'REJECTED' ? driver : null} onApplied={loadDriver} />
        )}
      </div>
    </div>
  );
}

function PendingState() {
  const { t } = useTranslation('rideshare');
  return (
    <motion.div
      initial={{ opacity: 0, y: 16 }}
      animate={{ opacity: 1, y: 0 }}
      className="rounded-site"
    >
      <EmptyState
        icon={Clock}
        title={t('application-under-review', { defaultValue: 'Application under review' })}
        description={t('application-review-desc', {
          defaultValue:
            "Thanks for applying! Our team is reviewing your details and license number. You'll be able to accept rides as soon as you're approved.",
        })}
      />
    </motion.div>
  );
}

function ApplicationForm({
  rejected,
  onApplied,
}: {
  rejected: DriverRecord | null;
  onApplied: () => void;
}) {
  const [form, setForm] = useState({
    vehicleMake: rejected?.vehicleMake ?? '',
    vehicleModel: rejected?.vehicleModel ?? '',
    vehicleYear: rejected ? String(rejected.vehicleYear) : '',
    vehicleColor: rejected?.vehicleColor ?? '',
    licensePlate: rejected?.licensePlate ?? '',
    licenseNumber: '',
    seats: rejected ? String(rejected.seats) : '4',
  });
  const [vehicleClass, setVehicleClass] = useState<RideClassId>(
    (rejected?.vehicleClass as RideClassId) ?? 'RMH_X',
  );
  const [submitting, setSubmitting] = useState(false);
  const { t } = useTranslation('rideshare');
  const refusalText = useRefusalText();

  function set<K extends keyof typeof form>(key: K, value: string) {
    setForm((f) => ({ ...f, [key]: value }));
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!form.licenseNumber.trim()) {
      toast.error(t('error-license-required', { defaultValue: "Please enter your driver's license number." }));
      return;
    }
    setSubmitting(true);
    try {
      await api(applyToDriveApi, { body: { ...form, vehicleClass } });
      toast.success(t('application-submitted', { defaultValue: "Application submitted! We'll review it shortly." }));
      onApplied();
    } catch (e) {
      if (e instanceof HttpError) {
        toast.error(refusalText.maybe(e) || t('error-submit-application', { defaultValue: 'Could not submit your application.' }));
      } else {
        toast.error(t('error-generic-retry', { defaultValue: 'Something went wrong. Please try again.' }));
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form onSubmit={submit} className="dv-form space-y-4">
      <div className="space-y-2">
        <h2 className="site-section-label">
          {t('tell-us-about-your-ride', { defaultValue: 'Tell us about your ride' })}
        </h2>
        <p className="text-sm text-site-text-muted">
          {t('application-form-desc', { defaultValue: "We'll review your vehicle details and license number, then let you know once you're approved to drive." })}
        </p>
      </div>

      {rejected?.rejectionReason && (
        <Notice tone="danger">
          <div className="flex items-start gap-3 text-sm text-site-danger">
            <XCircle className="mt-0.5 h-5 w-5 shrink-0" aria-hidden />
            <div className="space-y-1">
              <p className="font-semibold">{t('previous-application-rejected', { defaultValue: "Your previous application wasn't approved" })}</p>
              <p>{rejected.rejectionReason}</p>
              <p>{t('reapply-hint', { defaultValue: 'You can update your details and re-apply below.' })}</p>
            </div>
          </div>
        </Notice>
      )}

      <div className="py-5">
        <h3 className="site-section-label mb-3">{t('vehicle-details', { defaultValue: 'Vehicle details' })}</h3>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label htmlFor="drv-make" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-make', { defaultValue: 'Make' })}
            </label>
            <Input id="drv-make" required maxLength={60} value={form.vehicleMake} onChange={(e) => set('vehicleMake', e.target.value)} placeholder={t('placeholder-make', { defaultValue: 'Toyota' })} />
          </div>
          <div>
            <label htmlFor="drv-model" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-model', { defaultValue: 'Model' })}
            </label>
            <Input id="drv-model" required maxLength={60} value={form.vehicleModel} onChange={(e) => set('vehicleModel', e.target.value)} placeholder={t('placeholder-model', { defaultValue: 'Camry' })} />
          </div>
          <div>
            <label htmlFor="drv-year" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-year', { defaultValue: 'Year' })}
            </label>
            <Input id="drv-year" required type="number" min={1980} max={new Date().getFullYear() + 2} value={form.vehicleYear} onChange={(e) => set('vehicleYear', e.target.value)} placeholder={t('placeholder-year', { defaultValue: '2022' })} />
          </div>
          <div>
            <label htmlFor="drv-color" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-color', { defaultValue: 'Color' })}
            </label>
            <Input id="drv-color" required maxLength={30} value={form.vehicleColor} onChange={(e) => set('vehicleColor', e.target.value)} placeholder={t('placeholder-color', { defaultValue: 'Silver' })} />
          </div>
          <div>
            <label htmlFor="drv-plate" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-license-plate', { defaultValue: 'License plate' })}
            </label>
            <Input id="drv-plate" required maxLength={16} value={form.licensePlate} onChange={(e) => set('licensePlate', e.target.value.toUpperCase())} placeholder={t('placeholder-license-plate', { defaultValue: 'ABC-1234' })} />
          </div>
          <div>
            <label htmlFor="drv-license" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-drivers-license', { defaultValue: "Driver's license #" })}
            </label>
            <Input id="drv-license" required maxLength={40} value={form.licenseNumber} onChange={(e) => set('licenseNumber', e.target.value.toUpperCase())} placeholder={t('placeholder-drivers-license', { defaultValue: 'D1234567' })} />
          </div>
          <div>
            <label htmlFor="drv-seats" className="mb-2 block text-sm font-medium text-site-text">
              {t('label-passenger-seats', { defaultValue: 'Passenger seats' })}
            </label>
            <Input id="drv-seats" required type="number" min={1} max={8} value={form.seats} onChange={(e) => set('seats', e.target.value)} />
          </div>
        </div>
      </div>

      <div className="space-y-3 py-5">
        <div>
          <h3 className="site-section-label">{t('which-class-drive', { defaultValue: 'Which class will you drive?' })}</h3>
          <p className="mt-2 text-xs text-site-text-muted">{t('class-hint', { defaultValue: 'Pick the option that best matches your vehicle.' })}</p>
        </div>
        <Tabs
          size="sm"
          tabs={RIDE_CLASSES.map((cls) => ({ id: cls.id, label: cls.name }))}
          value={vehicleClass}
          onChange={(id) => setVehicleClass(id as RideClassId)}
          aria-label={t('which-class-drive', { defaultValue: 'Which class will you drive?' })}
        />
      </div>

      <Button type="submit" size="lg" className="w-full" loading={submitting}>
        <ShieldCheck aria-hidden />
        {t('submit-application', { defaultValue: 'Submit application' })}
      </Button>
    </form>
  );
}

type LampShape = 'ring' | 'disc' | 'square';
type LampTone = 'idle' | 'ok' | 'amber' | 'alert';

/** One annunciator lamp: a shape and a word, so state never rests on the colour. A live region, read when it changes. */
function Lamp({ shape, tone, word }: { shape: LampShape; tone: LampTone; word: string }) {
  return (
    <output className="dv-lamp" data-shape={shape} data-tone={tone}>
      <span className="dv-lamp-glyph" aria-hidden="true" />
      <span>{word}</span>
    </output>
  );
}

function DriverDashboard({
  driver,
  currentUserId,
  onDriverChange,
  title,
}: {
  driver: DriverRecord;
  currentUserId: string;
  onDriverChange: () => void;
  title: string;
}) {
  const [available, setAvailable] = useState<Ride[]>([]);
  const [driving, setDriving] = useState<Ride[]>([]);
  const [loading, setLoading] = useState(true);
  const [linkOk, setLinkOk] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [online, setOnline] = useState(driver.isOnline);
  const [togglingOnline, setTogglingOnline] = useState(false);
  const [focusRideId, setFocusRideId] = useState<string | null>(null);
  // While a trip is in flight its panel hands over the route to draw, so the cockpit's one map follows the trip.
  const [tripMap, setTripMap] = useState<ActiveRideMap | null>(null);
  const { t } = useTranslation('rideshare');
  const fmt = useLocaleFormat();
  const refusalText = useRefusalText();
  const earnings = useDriverEarnings();
  // The ride rows animate themselves (LedgerRow); only the empty state needs the M9 fade.
  const arrival = useArrival(!loading);
  // First-strong isolates keep an amount in one piece inside right-to-left text.
  const money = (cents: number) => `\u2068${fmt.number(cents / 100, { style: 'currency', currency: 'USD' })}\u2069`;

  const load = useCallback(async () => {
    try {
      let failed = false;
      const [a, d] = await Promise.all([
        api(listRidesApi, { query: { scope: 'available' }, retries: 0 }).catch(() => {
          failed = true;
          return { rides: [] };
        }),
        api(listRidesApi, { query: { scope: 'driving' }, retries: 0 }).catch(() => {
          failed = true;
          return { rides: [] };
        }),
      ]);
      setLinkOk(!failed);
      setAvailable(a.rides ?? []);
      setDriving(d.rides ?? []);
    } finally {
      setLoading(false);
    }
  }, []);

  // Poll open requests + active trips so drivers see new work without refreshing.
  useEffect(() => {
    load();
    const interval = setInterval(load, 6000);
    return () => clearInterval(interval);
  }, [load]);

  // Keep the live panel up through completion (so the driver can rate the rider)
  // until they dismiss it.
  useEffect(() => {
    if (driving[0]) setFocusRideId(driving[0].id);
  }, [driving[0]?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  async function toggleOnline() {
    const next = !online;
    setTogglingOnline(true);
    setOnline(next); // optimistic
    try {
      await api(setDriverOnlineApi, { body: { isOnline: next } });
      onDriverChange();
    } catch (e) {
      setOnline(!next);
      if (e instanceof HttpError) {
        toast.error(t('error-update-availability', { defaultValue: 'Could not update availability.' }));
      }
    } finally {
      setTogglingOnline(false);
    }
  }

  async function accept(rideId: string) {
    setBusy(rideId);
    try {
      await api(rideActionApi, { params: { id: rideId }, body: { action: 'accept' } });
      toast.success(t('ride-accepted', { defaultValue: 'Ride accepted — head to the pickup!' }));
      load();
    } catch (e) {
      if (e instanceof HttpError) {
        toast.error(refusalText.maybe(e) || t('error-action-failed', { defaultValue: 'Action failed.' }));
      } else {
        toast.error(t('error-generic', { defaultValue: 'Something went wrong. Please try again.' }));
      }
    } finally {
      setBusy(null);
    }
  }

  const e = earnings.data;
  const rating = driver.ratingAvg != null ? fmt.number(driver.ratingAvg, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : null;

  return (
    <div className="dv-cockpit">
      <div className="dv-panel">
        <header className="dv-head">
          <p className="dv-eyebrow">
            <span className="dv-seg">
              {driver.vehicleColor} {driver.vehicleMake} {driver.vehicleModel} ·
            </span>{' '}
            <span className="dv-seg">{driver.licensePlate} ·</span> <span className="dv-seg">{rideClassName(driver.vehicleClass)}</span>
          </p>
          <h1 className="dv-title">{title}</h1>
        </header>

        {/* Annunciators: ring is quiet, disc is good, square wants you. Each says it in a word. */}
        <div className="dv-lamps" role="group" aria-label={t('lamps-label', { defaultValue: 'Status lamps' })}>
          <Lamp
            shape={online ? 'disc' : 'ring'}
            tone={online ? 'ok' : 'idle'}
            word={online ? t('status-online', { defaultValue: 'Online' }) : t('status-offline', { defaultValue: 'Offline' })}
          />
          <Lamp
            shape={available.length > 0 ? 'square' : 'ring'}
            tone={available.length > 0 ? 'amber' : 'idle'}
            word={t('lamp-open', { defaultValue: '{{n}} open', n: fmt.number(available.length) })}
          />
          <Lamp
            shape={focusRideId ? 'disc' : 'ring'}
            tone={focusRideId ? 'ok' : 'idle'}
            word={focusRideId ? t('lamp-on-trip', { defaultValue: 'On trip' }) : t('lamp-no-trip', { defaultValue: 'No trip' })}
          />
          <Lamp
            shape={linkOk ? 'disc' : 'square'}
            tone={linkOk ? 'ok' : 'alert'}
            word={linkOk ? t('lamp-link-ok', { defaultValue: 'Link ok' }) : t('lamp-link-lost', { defaultValue: 'Link lost' })}
          />
        </div>

        <div className="dv-duty">
          <span id="drv-online-label" className="dv-label">
            {t('duty-label', { defaultValue: 'Duty' })}
          </span>
          <span className="dv-duty-state" aria-hidden="true">
            {online ? t('duty-on', { defaultValue: 'On duty' }) : t('duty-off', { defaultValue: 'Off duty' })}
          </span>
          <Switch
            checked={online}
            disabled={togglingOnline}
            onCheckedChange={() => void toggleOnline()}
            aria-labelledby="drv-online-label"
          />
        </div>

        <section className="dv-odometer" aria-label={t('take-home-label', { defaultValue: 'Total take-home' })}>
          <p className="dv-label">{t('take-home-label', { defaultValue: 'Total take-home' })}</p>
          {e ? (
            <Odometer cents={e.earningsCents} />
          ) : (
            <p className="dv-odo-none">{earnings.loading ? '…' : '—'}</p>
          )}
          {e && (
            <p className="dv-odo-sub">
              {t('this-week-sub', { defaultValue: 'This week {{amount}}', amount: money(e.weekEarningsCents) })}
              {rating ? ` · ${t('rating-sub', { defaultValue: 'Rated {{rating}}', rating })}` : ''}
            </p>
          )}
        </section>

        {!online && <p className="dv-note">{t('offline-hint', { defaultValue: "You're offline. Go online to receive new ride requests." })}</p>}

        {/* Available requests: the queue ledger */}
        <section className="dv-ledger-wrap">
          <div className="dv-ledger-head">
            <h2 className="dv-label">{t('open-ride-requests', { defaultValue: 'Open ride requests' })}</h2>
            <IconButton
              type="button"
              icon={RefreshCw}
              size="icon-xs"
              label={t('refresh', { defaultValue: 'Refresh' })}
              onClick={load}
            />
          </div>
          {loading ? (
            <div className="flex justify-center py-8">
              <Spinner size={20} className="text-site-text-muted" />
            </div>
          ) : available.length === 0 ? (
            <EmptyState
              className={arrival}
              icon={Car}
              title={t('no-open-requests', { defaultValue: 'No open requests right now. Check back soon!' })}
            />
          ) : (
            <ol className="dv-ledger">
              {available.map((ride, i) => (
                <LedgerRow key={ride.id} ride={ride} line={i + 1} busy={busy === ride.id}>
                  <Button size="sm" className="dv-accept" onClick={() => accept(ride.id)} loading={busy === ride.id}>
                    {busy !== ride.id && <Car aria-hidden />}
                    {t('accept', { defaultValue: 'Accept' })}
                  </Button>
                </LedgerRow>
              ))}
            </ol>
          )}
        </section>

        {/* Earnings: the logbook drawer */}
        <details className="dv-log">
          <summary>
            <span>{t('logbook', { defaultValue: 'Logbook' })}</span>
            <span className="dv-log-sub">{t('logbook-sub', { defaultValue: 'Earnings, pay split and recent trips' })}</span>
          </summary>
          <DriverEarnings state={earnings} />
        </details>
      </div>

      <section className="dv-trip" aria-label={t('your-active-trip', { defaultValue: 'Your active trip' })}>
        {focusRideId ? (
          <>
            <div className="dv-map">
              <RideMap
                pickup={tripMap?.pickup ?? null}
                dropoff={tripMap?.dropoff ?? null}
                driverLocation={tripMap?.driverLocation}
                fill
              />
            </div>
            <div className="dv-trip-body">
              <h2 className="dv-label">{t('your-active-trip', { defaultValue: 'Your active trip' })}</h2>
              <ActiveRidePanel
                key={focusRideId}
                rideId={focusRideId}
                currentUserId={currentUserId}
                onChange={load}
                onMap={setTripMap}
                onClose={() => {
                  setFocusRideId(null);
                  setTripMap(null);
                  load();
                }}
              />
            </div>
          </>
        ) : (
          <div className="dv-standby">
            <p className="dv-standby-word">{online ? t('standby', { defaultValue: 'Standby' }) : t('stood-down', { defaultValue: 'Off duty' })}</p>
            <p className="dv-standby-line">
              {online
                ? t('standby-line', { defaultValue: 'No trip under way. Accept an open request and its route opens here.' })
                : t('stood-down-line', { defaultValue: 'Go online and requests near you appear in the ledger.' })}
            </p>
            <dl className="dv-standby-figs">
              <div>
                <dt>{t('fig-trips-week', { defaultValue: 'Trips this week' })}</dt>
                <dd>{e ? fmt.number(e.weekTrips) : '—'}</dd>
              </div>
              <div>
                <dt>{t('fig-open', { defaultValue: 'Open requests' })}</dt>
                <dd>{fmt.number(available.length)}</dd>
              </div>
              <div>
                <dt>{t('fig-rating', { defaultValue: 'Rating' })}</dt>
                <dd>{rating ?? '—'}</dd>
              </div>
            </dl>
          </div>
        )}
      </section>
    </div>
  );
}

function LedgerRow({
  ride,
  line,
  busy,
  children,
}: {
  ride: Ride;
  line: number;
  busy: boolean;
  children: React.ReactNode;
}) {
  const { t } = useTranslation('rideshare');
  const fmt = useLocaleFormat();
  return (
    <motion.li initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} className="dv-row" data-busy={busy ? 'yes' : 'no'}>
      <span className="dv-row-no" aria-hidden="true">
        {fmt.number(line, { minimumIntegerDigits: 2 })}
      </span>
      <div className="dv-row-main">
        <p className="dv-row-head">
          <span>{rideClassName(ride.rideClass)}</span>
          {ride.status === 'SCHEDULED' && ride.scheduledFor && (
            <Badge variant="default" icon={<CalendarClock aria-hidden />}>
              {formatWeekdayTime(new Date(ride.scheduledFor))}
            </Badge>
          )}
          <span className="dv-row-for">
            {t('for-rider', { name: ride.rider.name ?? t('a-rider', { defaultValue: 'a rider' }), defaultValue: 'for {{name}}' })}
          </span>
        </p>
        <p className="dv-row-leg" title={ride.pickupLabel}>
          <span className="dv-dot dv-dot-from" aria-hidden="true" />
          <span>{ride.pickupLabel}</span>
        </p>
        <p className="dv-row-leg" title={ride.dropoffLabel}>
          <span className="dv-dot dv-dot-to" aria-hidden="true" />
          <span>{ride.dropoffLabel}</span>
        </p>
        {ride.notes && <p className="dv-row-notes">"{ride.notes}"</p>}
        <p className="dv-row-meta">
          {ride.distanceMeters != null && <span>{formatDistance(ride.distanceMeters)}</span>}
          {ride.durationSeconds != null && <span>{formatDuration(ride.durationSeconds)}</span>}
        </p>
      </div>
      <div className="dv-row-pay">
        <span className="dv-pay">
          {fmt.number(payoutBreakdown(ride.estimatedFareCents).driverEarningsCents / 100, { style: 'currency', currency: 'USD' })}
        </span>
        <span className="dv-pay-label">{t('est-pay', { defaultValue: 'est. pay' })}</span>
        {children}
      </div>
    </motion.li>
  );
}
