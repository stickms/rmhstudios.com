/**
 * RMHHomes, your homes (/homes/manage): a key cabinet. A wall board with three rows of hooks (your listings, saved homes,
 * alerts); every home is a key on a manila tag with its typed line. Taking a key off its hook opens its card, which holds
 * the actions. `?tab=` still names the row that is lit. Saved homes can be clipped together and compared.
 */
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Checkbox } from '@/components/ui/checkbox';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { FavoriteButton } from '@/components/homes/FavoriteButton';
import { FavoriteNote } from '@/components/homes/FavoriteNote';
import { SheetRef } from '@/components/homes/chrome/SheetRef';
import { api, apiQuery } from '@/lib/contract/client';
import {
  deleteHomeListingApi,
  deleteHomeWatchApi,
  listHomeWatchesApi,
  listMyHomeListingsApi,
  setHomeListingStatusApi,
  setHomeWatchActiveApi,
} from '@/lib/homes/homes.contract';
import { compareIdsParam, MAX_COMPARE } from '@/lib/homes/compare';
import { formatBaths, formatBeds, formatLocation, formatPrice, formatSqft, propertyTypeLabel, statusLabel, summarizeWatch } from '@/lib/homes/format';
import { LOT_CODES } from '@/lib/homes/lot';
import type { Listing, ListingStatus, Watch } from '@/lib/homes/types';

export type ManageTab = 'listings' | 'saved' | 'alerts';
type Open = { kind: 'listing' | 'saved'; id: string } | { kind: 'alert'; id: string } | null;

/** The hook, the key on it and the string to the tag: one drawing, decorative. */
function KeyArt() {
  return (
    <svg className="km-art" viewBox="0 0 120 104" aria-hidden="true" focusable="false">
      <path className="km-hook" d="M44 0V16A10 10 0 0 0 64 16V12" />
      <circle className="km-bow" cx="60" cy="30" r="12" />
      <rect className="km-shaft" x="57" y="40" width="6" height="40" />
      <path className="km-shaft" d="M63 62H72V67H63ZM63 71H69V75H63Z" />
      <path className="km-string" d="M60 80C60 90 60 92 60 100" />
    </svg>
  );
}

function Slot({ children, off }: { children: ReactNode; off?: boolean }) {
  return (
    <li className="km-slot" data-off={off || undefined}>
      <KeyArt />
      {children}
    </li>
  );
}

function EmptyHooks() {
  return (
    <>
      {[0, 1, 2].map((i) => (
        <li key={i} className="km-slot km-slot-bare" aria-hidden="true">
          <svg className="km-art" viewBox="0 0 120 104" focusable="false">
            <path className="km-hook" d="M44 0V16A10 10 0 0 0 64 16V12" />
          </svg>
        </li>
      ))}
    </>
  );
}

/**
 * Signed out (or still opening): the same cabinet with its three rows of bare hooks, so the page shows what it is for.
 * The board is a picture (`aria-hidden`); the heading, the line and the sign-in link carry the meaning.
 */
export function CabinetGhost({ children }: { children: ReactNode }) {
  const { t: ts } = useTranslation('site');
  const rows = [
    ['listings', ts('homes-tab-listings', { defaultValue: 'My listings' })],
    ['saved', ts('homes-tab-saved', { defaultValue: 'Saved' })],
    ['alerts', ts('homes-tab-alerts', { defaultValue: 'Alerts' })],
  ] as const;
  return (
    <div className="hm-page hm-p-manage km">
      <div className="km-in">
        <SheetRef page="manage" />
        <header className="km-head">
          <h1 className="km-h1">{ts('homes-manage-title', { defaultValue: 'Your homes' })}</h1>
        </header>
        <div className="km-ghostwrap">
          <div className="km-board km-board-ghost" aria-hidden="true">
            {rows.map(([id, name]) => (
              <div key={id} className={`km-row km-row-${id}`}>
                <div className="km-plate">
                  <span>{name}</span>
                  <b>—</b>
                </div>
                <div className="km-rail">
                  <div className="km-bar" />
                  <ul className="km-slots">
                    <EmptyHooks />
                    <EmptyHooks />
                  </ul>
                </div>
              </div>
            ))}
          </div>
          <div className="km-ghostcard">{children}</div>
        </div>
      </div>
    </div>
  );
}

export function KeyCabinet({ tab, onTab }: { tab: ManageTab; onTab: (t: ManageTab) => void }) {
  const { t } = useTranslation('c-homes');
  const { t: ts } = useTranslation('site');
  const { t: tn } = useTranslation('homes-compare');
  const confirm = useConfirm();
  const qc = useQueryClient();
  const mine = useQuery(apiQuery(listMyHomeListingsApi, { query: { scope: 'mine' } }));
  const saved = useQuery(apiQuery(listMyHomeListingsApi, { query: { scope: 'favorites' } }));
  const alerts = useQuery(apiQuery(listHomeWatchesApi));
  const [removed, setRemoved] = useState<ReadonlySet<string>>(new Set());
  const [notes, setNotes] = useState<Readonly<Record<string, string | null>>>({});
  const [picked, setPicked] = useState<readonly string[]>([]);
  const [open, setOpen] = useState<Open>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const rowRefs = useRef<Record<ManageTab, HTMLElement | null>>({ listings: null, saved: null, alerts: null });

  const mineList = useMemo(() => (mine.data?.listings ?? []).filter((l) => !removed.has(`m:${l.id}`)), [mine.data, removed]);
  const savedList = useMemo(() => (saved.data?.listings ?? []).filter((l) => !removed.has(`s:${l.id}`)), [saved.data, removed]);
  const alertList = useMemo(() => (alerts.data?.watches ?? []).filter((w) => !removed.has(`a:${w.id}`)), [alerts.data, removed]);
  const noteOf = useCallback((id: string, savedNote: string | null | undefined) => (id in notes ? notes[id] : savedNote) ?? null, [notes]);

  useEffect(() => {
    if (open) dialog.current?.showModal();
  }, [open]);
  const close = () => dialog.current?.close();

  const pickedNow = picked.filter((id) => savedList.some((l) => l.id === id));
  const toggle = (id: string, on: boolean) =>
    setPicked((prev) => (on ? (prev.includes(id) || prev.length >= MAX_COMPARE ? prev : [...prev, id]) : prev.filter((x) => x !== id)));

  const openListing = open && open.kind !== 'alert' ? (open.kind === 'listing' ? mineList : savedList).find((l) => l.id === open.id) : undefined;
  const openAlert = open?.kind === 'alert' ? alertList.find((w) => w.id === open.id) : undefined;

  async function setStatus(l: Listing, status: ListingStatus) {
    try {
      await api(setHomeListingStatusApi, { params: { id: l.id }, body: { status } });
      toast.success(t('marked', { defaultValue: 'Marked {{status}}', status: statusLabel(status).toLowerCase() }));
      await qc.invalidateQueries();
    } catch {
      toast.error(t('err-status', { defaultValue: 'Could not update the status' }));
    }
  }
  async function removeListing(l: Listing) {
    if (!(await confirm({ title: t('delete-title', { defaultValue: 'Delete this listing? This cannot be undone.' }), danger: true }))) return;
    try {
      await api(deleteHomeListingApi, { params: { id: l.id } });
      toast.success(t('deleted', { defaultValue: 'Listing deleted' }));
      setRemoved((p) => new Set(p).add(`m:${l.id}`));
      close();
    } catch {
      toast.error(t('err-delete', { defaultValue: 'Could not delete the listing' }));
    }
  }
  async function toggleWatch(w: Watch) {
    try {
      await api(setHomeWatchActiveApi, { body: { id: w.id, active: !w.active } });
      toast.success(!w.active ? ts('homes-alert-on', { defaultValue: 'Alert on' }) : ts('homes-alert-off', { defaultValue: 'Alert paused' }));
      await alerts.refetch();
    } catch {
      toast.error(ts('homes-alert-err', { defaultValue: 'Could not update alert' }));
    }
  }
  async function removeWatch(w: Watch) {
    try {
      await api(deleteHomeWatchApi, { query: { id: w.id } });
      setRemoved((p) => new Set(p).add(`a:${w.id}`));
      close();
    } catch {
      toast.error(ts('homes-alert-del-err', { defaultValue: 'Could not delete alert' }));
    }
  }

  const rows: Array<{ id: ManageTab; name: string; count: number | null; loading: boolean; error: boolean; refetch: () => void; empty: string; emptyDesc: string }> = [
    {
      id: 'listings',
      name: ts('homes-tab-listings', { defaultValue: 'My listings' }),
      count: mine.data ? mineList.length : null,
      loading: mine.isPending,
      error: mine.isError,
      refetch: () => void mine.refetch(),
      empty: t('km-empty-mine', { defaultValue: 'Nothing filed under My listings.' }),
      emptyDesc: ts('homes-empty-mine-desc', { defaultValue: "Post your first rental or house and it'll show up here." }),
    },
    {
      id: 'saved',
      name: ts('homes-tab-saved', { defaultValue: 'Saved' }),
      count: saved.data ? savedList.length : null,
      loading: saved.isPending,
      error: saved.isError,
      refetch: () => void saved.refetch(),
      empty: t('km-empty-saved', { defaultValue: 'Nothing filed under Saved.' }),
      emptyDesc: t('km-empty-saved-desc', { defaultValue: 'Save a home from the map and its key hangs here.' }),
    },
    {
      id: 'alerts',
      name: ts('homes-tab-alerts', { defaultValue: 'Alerts' }),
      count: alerts.data ? alertList.length : null,
      loading: alerts.isPending,
      error: alerts.isError,
      refetch: () => void alerts.refetch(),
      empty: t('km-empty-alerts', { defaultValue: 'Nothing filed under Alerts.' }),
      emptyDesc: t('km-empty-alerts-desc', { defaultValue: 'Run a search on Browse and tap “Watch” to get notified when a new matching listing is posted.' }),
    },
  ];

  const lead = (l: Listing) => {
    const code = LOT_CODES[l.propertyType];
    return { code, line: [formatBeds(l.beds), formatBaths(l.baths), formatSqft(l.sqft)].filter(Boolean).join(' · ') };
  };

  function ListingTag({ l, kind }: { l: Listing; kind: 'listing' | 'saved' }) {
    const { code, line } = lead(l);
    const isOpen = open?.id === l.id && open.kind === kind;
    return (
      <Slot off={isOpen}>
        <button type="button" className="km-tag" aria-haspopup="dialog" onClick={() => setOpen({ kind, id: l.id })} aria-label={t('km-take', { defaultValue: 'Take the key for {{title}} off the hook', title: l.title })}>
          <span className={`km-stripe hm-lot-${code.fill}`}>
            <b>{code.letter}</b> {propertyTypeLabel(l.propertyType)}
          </span>
          <span className="km-price"><bdi dir="ltr">{formatPrice(l.price, l.listingType)}</bdi></span>
          <span className="km-typed">{line}</span>
          <span className="km-addr" dir="auto">{l.title}</span>
          <span className="km-typed">{formatLocation(l)}</span>
          {(l.status !== 'ACTIVE' || kind === 'listing') && <span className="km-stamp">{statusLabel(l.status)}</span>}
          {kind === 'saved' && noteOf(l.id, l.note) && <span className="km-noted">{t('km-noted', { defaultValue: 'Note' })}</span>}
        </button>
        {kind === 'saved' && (
          <label className="km-clip">
            <Checkbox checked={pickedNow.includes(l.id)} disabled={!pickedNow.includes(l.id) && pickedNow.length >= MAX_COMPARE} onChange={(e) => toggle(l.id, e.target.checked)} />
            <span>
              {t('km-clip', { defaultValue: 'Clip to compare' })}
              <span className="hm-vh">{` — ${l.title}`}</span>
            </span>
          </label>
        )}
      </Slot>
    );
  }

  return (
    <div className="hm-page hm-p-manage km">
      <div className="km-in">
        <SheetRef page="manage" />
        <header className="km-head">
          <h1 className="km-h1">{ts('homes-manage-title', { defaultValue: 'Your homes' })}</h1>
          <Link to="/homes/submit" className="km-new">
            {ts('homes-new-listing', { defaultValue: 'New listing' })}
          </Link>
        </header>

        <div className="km-board">
          {rows.map((row) => (
            <section key={row.id} ref={(el) => { rowRefs.current[row.id] = el; }} className={`km-row km-row-${row.id}${tab === row.id ? ' is-lit' : ''}`} aria-labelledby={`km-plate-${row.id}`} aria-busy={row.loading || undefined}>
              <button
                type="button"
                id={`km-plate-${row.id}`}
                className="km-plate"
                aria-current={tab === row.id ? 'true' : undefined}
                onClick={() => {
                  onTab(row.id);
                  rowRefs.current[row.id]?.scrollIntoView({ block: 'nearest' });
                }}
              >
                <span>{row.name}</span>
                <b aria-label={row.count == null ? undefined : t('km-count', { defaultValue_one: '{{count}} key', defaultValue_other: '{{count}} keys', defaultValue: '{{count}} keys', count: row.count })}>{row.count ?? '·'}</b>
              </button>
              <div className="km-rail" role="region" tabIndex={0} aria-label={row.name}>
                <div className="km-bar" aria-hidden="true" />
                <ul className="km-slots">
                  {row.loading && <EmptyHooks />}
                  {!row.loading && row.error && <EmptyHooks />}
                  {!row.loading && !row.error && row.id === 'listings' && (mineList.length === 0 ? <EmptyHooks /> : mineList.map((l) => <ListingTag key={l.id} l={l} kind="listing" />))}
                  {!row.loading && !row.error && row.id === 'saved' && (savedList.length === 0 ? <EmptyHooks /> : savedList.map((l) => <ListingTag key={l.id} l={l} kind="saved" />))}
                  {!row.loading && !row.error && row.id === 'alerts' &&
                    (alertList.length === 0 ? (
                      <EmptyHooks />
                    ) : (
                      alertList.map((w) => (
                        <Slot key={w.id} off={open?.kind === 'alert' && open.id === w.id}>
                          <button type="button" className="km-tag km-tag-alert" aria-haspopup="dialog" onClick={() => setOpen({ kind: 'alert', id: w.id })} aria-label={t('km-take-alert', { defaultValue: 'Take the key for the alert {{title}} off the hook', title: w.label })}>
                            <span className="km-stripe km-stripe-alert">{w.active ? ts('homes-alert-on-word', { defaultValue: 'Watching' }) : ts('homes-alert-paused', { defaultValue: 'Paused' })}</span>
                            <span className="km-addr km-addr-big" dir="auto">{w.label}</span>
                            <span className="km-typed">{summarizeWatch(w)}</span>
                            {w.locationLabel && <span className="km-typed">{w.locationLabel.split(',')[0]}{w.radiusKm ? ` · ${w.radiusKm} km` : ''}</span>}
                          </button>
                        </Slot>
                      ))
                    ))}
                </ul>
              </div>
              {row.loading && (
                <p className="km-note" role="status">
                  {t('km-loading', { defaultValue: 'Fetching the keys…' })}
                </p>
              )}
              {!row.loading && row.error && (
                <p className="km-note">
                  {t('km-error', { defaultValue: 'Could not load this row.' })}{' '}
                  <button type="button" className="km-link" onClick={row.refetch}>
                    {tn('retry', { defaultValue: 'Try again' })}
                  </button>
                </p>
              )}
              {!row.loading && !row.error && row.count === 0 && (
                <p className="km-note">
                  <b>{row.empty}</b> {row.emptyDesc}
                </p>
              )}
            </section>
          ))}

          <div className="km-handle">
            <p role="status">
              {pickedNow.length < 2
                ? tn('compare-hint', { defaultValue: 'Tick two to {{max}} homes to compare them side by side.', max: MAX_COMPARE })
                : tn('compare-count', { defaultValue: '{{count}} of {{max}} ticked', count: pickedNow.length, max: MAX_COMPARE })}
            </p>
            {pickedNow.length >= 2 ? (
              <Link to="/homes/compare" search={{ ids: compareIdsParam(pickedNow) }} className="km-compare">
                {t('km-compare', { defaultValue: 'Compare {{count}}', count: pickedNow.length })}
              </Link>
            ) : (
              <span className="km-compare is-off" aria-disabled="true">
                {tn('compare-go', { defaultValue: 'Compare' })}
              </span>
            )}
          </div>
        </div>
        <p className="km-alerts-hint">{ts('homes-alerts-hint', { defaultValue: 'You’ll get a notification when a new listing matches one of your active alerts.' })}</p>
      </div>

      <dialog ref={dialog} className="km-card" onClose={() => setOpen(null)} aria-label={openListing?.title ?? openAlert?.label ?? t('km-card', { defaultValue: 'Key card' })}>
        {openListing && open && (
          <>
            <div className="km-card-top">
              <span className={`km-stripe hm-lot-${LOT_CODES[openListing.propertyType].fill}`}>
                <b>{LOT_CODES[openListing.propertyType].letter}</b> {propertyTypeLabel(openListing.propertyType)}
              </span>
              <span className="km-stamp">{statusLabel(openListing.status)}</span>
            </div>
            <h2 className="km-card-h" dir="auto">{openListing.title}</h2>
            <div className="km-punch"><span>{t('km-filed', { defaultValue: 'Filed' })}</span></div>
            <p className="km-typed-big"><bdi dir="ltr">{formatPrice(openListing.price, openListing.listingType)}</bdi></p>
            <p className="km-typed">{[formatBeds(openListing.beds), formatBaths(openListing.baths), formatSqft(openListing.sqft)].filter(Boolean).join(' · ')}</p>
            <p className="km-typed" dir="auto">{[openListing.address, formatLocation(openListing)].filter(Boolean).join(', ')}</p>
            {open.kind === 'listing' && (
              <p className="km-typed">{t('km-views', { defaultValue_one: '{{count}} view', defaultValue_other: '{{count}} views', defaultValue: '{{count}} views', count: openListing.viewsCount })}</p>
            )}
            {open.kind === 'saved' && (
              <div className="km-saved">
                <FavoriteNote listingId={openListing.id} note={noteOf(openListing.id, openListing.note)} onChange={(next) => setNotes((prev) => ({ ...prev, [openListing.id]: next }))} />
                <FavoriteButton
                  listingId={openListing.id}
                  favorited
                  priceAlerts={openListing.priceAlerts}
                  confirmUnsave={async () =>
                    noteOf(openListing.id, openListing.note) == null ||
                    (await confirm({
                      title: tn('unsave-title', { defaultValue: 'Remove this saved home?' }),
                      description: tn('unsave-desc', { defaultValue: 'Your note on it is deleted with it.' }),
                      confirmLabel: tn('unsave-confirm', { defaultValue: 'Remove and delete note' }),
                      danger: true,
                    }))
                  }
                  onChange={(fav) => {
                    if (!fav) {
                      setRemoved((p) => new Set(p).add(`s:${openListing.id}`));
                      close();
                    }
                  }}
                />
              </div>
            )}
            <div className="km-acts">
              <Link to="/homes/listing/$id" params={{ id: openListing.id }} className="km-act">
                {t('km-open', { defaultValue: 'Open listing' })}
              </Link>
              {open.kind === 'listing' && (
                <>
                  <Link to="/homes/submit" search={{ edit: openListing.id }} className="km-act">
                    {t('km-edit', { defaultValue: 'Edit' })}
                  </Link>
                  {openListing.status === 'ACTIVE' ? (
                    <button type="button" className="km-act" onClick={() => void setStatus(openListing, openListing.listingType === 'RENT' ? 'RENTED' : 'SOLD')}>
                      {openListing.listingType === 'RENT' ? t('km-mark-rented', { defaultValue: 'Mark rented' }) : t('km-mark-sold', { defaultValue: 'Mark sold' })}
                    </button>
                  ) : (
                    <button type="button" className="km-act" onClick={() => void setStatus(openListing, 'ACTIVE')}>
                      {t('km-mark-active', { defaultValue: 'Mark active again' })}
                    </button>
                  )}
                  <button type="button" className="km-act km-danger" onClick={() => void removeListing(openListing)}>
                    {t('km-delete', { defaultValue: 'Delete' })}
                  </button>
                </>
              )}
            </div>
          </>
        )}
        {openAlert && (
          <>
            <div className="km-card-top">
              <span className="km-stripe km-stripe-alert">{openAlert.active ? ts('homes-alert-on-word', { defaultValue: 'Watching' }) : ts('homes-alert-paused', { defaultValue: 'Paused' })}</span>
            </div>
            <h2 className="km-card-h" dir="auto">{openAlert.label}</h2>
            <div className="km-punch"><span>{t('km-filed', { defaultValue: 'Filed' })}</span></div>
            <p className="km-typed-big">{summarizeWatch(openAlert)}</p>
            {openAlert.locationLabel && <p className="km-typed" dir="auto">{openAlert.locationLabel}{openAlert.radiusKm ? ` · ${openAlert.radiusKm} km` : ''}</p>}
            <div className="km-acts">
              <button type="button" className="km-act" aria-pressed={openAlert.active} onClick={() => void toggleWatch(openAlert)}>
                {openAlert.active ? t('km-pause', { defaultValue: 'Pause this alert' }) : t('km-resume', { defaultValue: 'Resume this alert' })}
              </button>
              <button type="button" className="km-act km-danger" onClick={() => void removeWatch(openAlert)}>
                {t('km-stop', { defaultValue: 'Stop watching' })}
              </button>
            </div>
          </>
        )}
        <button type="button" className="km-hang" onClick={close}>
          {t('km-hang', { defaultValue: 'Hang the key back' })}
        </button>
      </dialog>
    </div>
  );
}
