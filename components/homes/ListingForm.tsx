import { useRef, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { SheetRef } from '@/components/homes/chrome/SheetRef';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { Tabs } from '@/components/ui/tabs';
import { Select } from '@/components/ui/select';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { altTextSettingQuery } from '@/lib/settings/prefs.queries';
import { normalizeAlts, undescribedCount } from '@/lib/homes/photos';
import { foreignListingPhotoIndexes, listingPhotoOriginRefusal } from '@/lib/homes/photo-origin';
import { AMENITY_OPTIONS, propertyTypeLabel } from '@/lib/homes/format';
import { PROPERTY_TYPES, type Listing, type ListingType, type PropertyType } from '@/lib/homes/types';
import { LocationSearch, type HomesPlace } from './LocationSearch';
import { ImageUploader } from './ImageUploader';
import { Checkbox } from '@/components/ui/checkbox';
import { YardSign, type Draft } from './submit/YardSign';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

type Step = 'what' | 'where' | 'photos' | 'review';
const STEPS: readonly Step[] = ['what', 'where', 'photos', 'review'];

interface ListingFormProps {
  /** When set, the form edits this listing instead of creating a new one. */
  listing?: Listing;
  /** The session or the listing being edited is still loading: the fields are disabled. */
  pending?: boolean;
}

/** Best-effort city/state from a Nominatim display label. */
function parseCityState(label: string): {
  city: string;
  state: string;
} {
  const tokens = label
    .split(',')
    .map((t) => t.trim())
    .filter(Boolean)
    .filter((t) => !/^(united states|usa)$/i.test(t))
    .filter((t) => !/^\d{4,}$/.test(t)); // drop ZIP
  if (tokens.length === 0)
    return {
      city: '',
      state: '',
    };
  const state = tokens[tokens.length - 1] ?? '';
  const city = /^\d/.test(tokens[0]) ? (tokens[1] ?? '') : tokens[0];
  return {
    city,
    state,
  };
}

export function ListingForm({ listing, pending = false }: ListingFormProps) {
  const navigate = useNavigate();
  const { t } = useTranslation('listing-photo-alt');
  const { t: tc } = useTranslation('c-homes');
  const lf = useLocaleFormat();
  const confirm = useConfirm();
  const refusalText = useRefusalText();
  const { data: session } = useSession();
  const memberId = session?.user?.id ?? null;
  // The member's Settings > Content switch: when on, saving with undescribed photos asks once (nothing is required).
  const { data: altSetting } = useQuery(altTextSettingQuery());
  const isEditing = Boolean(listing);

  const [listingType, setListingType] = useState<ListingType>(listing?.listingType ?? 'RENT');
  const [propertyType, setPropertyType] = useState<PropertyType>(listing?.propertyType ?? 'APARTMENT');
  const [title, setTitle] = useState(listing?.title ?? '');
  const [description, setDescription] = useState(listing?.description ?? '');
  const [price, setPrice] = useState(listing ? String(listing.price) : '');
  const [beds, setBeds] = useState(listing ? String(listing.beds) : '1');
  const [baths, setBaths] = useState(listing ? String(listing.baths) : '1');
  const [sqft, setSqft] = useState(listing?.sqft ? String(listing.sqft) : '');

  const [addressQuery, setAddressQuery] = useState(listing?.address ?? '');
  const [city, setCity] = useState(listing?.city ?? '');
  const [state, setState] = useState(listing?.state ?? '');
  const [postalCode, setPostalCode] = useState(listing?.postalCode ?? '');
  const [coords, setCoords] = useState<{
    lat: number;
    lng: number;
  } | null>(
    listing
      ? {
          lat: listing.lat,
          lng: listing.lng,
        }
      : null,
  );

  const [amenities, setAmenities] = useState<string[]>(listing?.amenities ?? []);
  const [petsAllowed, setPetsAllowed] = useState(listing?.petsAllowed ?? false);
  const [availableFrom, setAvailableFrom] = useState(listing?.availableFrom ? listing.availableFrom.slice(0, 10) : '');
  const [images, setImages] = useState<string[]>(listing?.images ?? []);
  const [aiImages, setAiImages] = useState<string[]>(listing?.aiImages ?? []);
  const [imageAlts, setImageAlts] = useState<string[]>(normalizeAlts(listing?.images ?? [], listing?.imageAlts));

  const [step, setStep] = useState<Step>('what');
  const [signOpen, setSignOpen] = useState(false);
  const signDialog = useRef<HTMLDialogElement>(null);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // A community listing names its author's own site photos only (the server refuses any other, `lib/homes/photo-origin.ts`);
  // an older listing that still holds an outside photo marks it here until it is replaced.
  const foreignPhotos = memberId ? new Set(foreignListingPhotoIndexes(images, memberId)) : new Set<number>();

  function onPickPlace(place: HomesPlace) {
    setAddressQuery(place.label);
    setCoords({
      lat: place.lat,
      lng: place.lng,
    });
    const parsed = parseCityState(place.label);
    if (parsed.city && !city) setCity(parsed.city);
    if (parsed.state && !state) setState(parsed.state);
  }

  function toggleAmenity(a: string) {
    setAmenities((prev) => (prev.includes(a) ? prev.filter((x) => x !== a) : [...prev, a]));
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    // Enter inside a field on an earlier step goes to the next step; only the review step posts.
    if (step !== 'review') return go(1);

    const priceNum = Number(price);
    const fail = (at: Step, msg: string) => {
      setStep(at);
      setError(msg);
    };
    if (title.trim().length < 3) return fail('what', tc('sg-e-title', { defaultValue: 'Give your listing a title.' }));
    if (description.trim().length < 10) return fail('what', tc('sg-e-desc', { defaultValue: 'Add a short description.' }));
    if (!Number.isFinite(priceNum) || priceNum <= 0) return fail('what', tc('sg-e-price', { defaultValue: 'Enter a valid price.' }));
    if (!city.trim() || !state.trim()) return fail('where', tc('sg-e-city', { defaultValue: 'City and state are required.' }));
    if (images.length === 0) return fail('photos', tc('sg-e-photo', { defaultValue: 'Add at least one photo.' }));

    const photoRefusal = memberId ? listingPhotoOriginRefusal(images, memberId) : null;
    if (photoRefusal) return fail('photos', refusalText(photoRefusal));

    const alts = normalizeAlts(images, imageAlts);
    const missing = undescribedCount(images, alts);
    if (altSetting?.requireAltText && missing > 0) {
      const go = await confirm({
        title: t('save-reminder', {
          defaultValue_one: '{{count}} photo has no description. Save anyway?',
          defaultValue: '{{count}} photos have no description. Save anyway?',
          count: missing,
        }),
        description: t('save-reminder-hint', {
          defaultValue:
            'You asked to be reminded to describe images. People who use a screen reader will hear a generic label.',
        }),
        confirmLabel: t('save-anyway', { defaultValue: 'Save anyway' }),
        cancelLabel: t('keep-editing', { defaultValue: 'Keep editing' }),
      });
      if (!go) return;
    }

    const body = {
      listingType,
      propertyType,
      title: title.trim(),
      description: description.trim(),
      price: priceNum,
      beds: Number(beds) || 0,
      baths: Number(baths) || 0,
      sqft: sqft ? Number(sqft) : null,
      address: addressQuery.trim() || null,
      city: city.trim(),
      state: state.trim(),
      postalCode: postalCode.trim() || null,
      lat: coords?.lat,
      lng: coords?.lng,
      amenities,
      petsAllowed,
      availableFrom: availableFrom ? new Date(availableFrom).toISOString() : null,
      images,
      aiImages,
      imageAlts: alts,
    };

    setSubmitting(true);
    try {
      const res = await fetch(isEditing ? `/api/homes/listings/${listing!.id}` : '/api/homes/listings', {
        method: isEditing ? 'PATCH' : 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify(body),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(refusalText.maybe(data) || 'Could not save listing');
      toast.success(isEditing ? 'Listing updated' : 'Listing posted');
      const id = isEditing ? listing!.id : data.id;
      navigate({
        to: '/homes/listing/$id',
        params: {
          id,
        },
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Something went wrong');
    } finally {
      setSubmitting(false);
    }
  }

  const priceLabel = listingType === 'RENT' ? tc('sg-price-rent', { defaultValue: 'Monthly rent (USD)' }) : tc('sg-price-sale', { defaultValue: 'Sale price (USD)' });
  const at = STEPS.indexOf(step);
  function go(dir: 1 | -1) {
    const next = STEPS[Math.min(STEPS.length - 1, Math.max(0, at + dir))] ?? 'what';
    setError(null);
    setStep(next);
    window.scrollTo({ top: 0, behavior: 'auto' });
  }
  const stepName: Record<Step, string> = {
    what: tc('sg-step-what', { defaultValue: 'What' }),
    where: tc('sg-step-where', { defaultValue: 'Where' }),
    photos: tc('sg-step-photos', { defaultValue: 'Photos' }),
    review: tc('sg-step-review', { defaultValue: 'Review' }),
  };
  const draft: Draft = {
    listingType,
    propertyType,
    price,
    beds,
    baths,
    city,
    state,
    title,
    poster: session?.user?.name ?? '',
    photos: images,
  };
  const panel = (id: Step) => ({ id: `sg-p-${id}`, role: 'group' as const, 'aria-labelledby': `sg-t-${id}`, hidden: step !== id });
  const summaryRows: Array<[Step, string, string]> = [
    ['what', tc('sg-r-type', { defaultValue: 'Listing' }), `${listingType === 'RENT' ? tc('sg-for-rent-l', { defaultValue: 'For rent' }) : tc('sg-for-sale-l', { defaultValue: 'For sale' })}, ${propertyTypeLabel(propertyType)}`],
    ['what', tc('sg-r-title', { defaultValue: 'Title' }), title || '—'],
    ['what', tc('sg-r-price', { defaultValue: 'Price' }), price ? `$${price}` : '—'],
    ['what', tc('sg-r-rooms', { defaultValue: 'Rooms' }), `${beds === '0' ? tc('sg-studio-l', { defaultValue: 'Studio' }) : tc('sg-n-beds', { defaultValue: '{{n}} beds', n: beds })}, ${tc('sg-n-baths', { defaultValue: '{{n}} baths', n: baths })}${sqft ? `, ${sqft} sqft` : ''}`],
    ['what', tc('sg-r-desc', { defaultValue: 'Description' }), description || '—'],
    ['what', tc('sg-r-amen', { defaultValue: 'Amenities' }), [...amenities, ...(petsAllowed ? [tc('sg-pets-short', { defaultValue: 'Pets welcome' })] : [])].join(', ') || '—'],
    ['where', tc('sg-r-where', { defaultValue: 'Where' }), [addressQuery, [city, state, postalCode].filter(Boolean).join(', ')].filter(Boolean).join(' · ') || '—'],
    ['where', tc('sg-r-avail', { defaultValue: 'Available from' }), availableFrom || '—'],
    ['photos', tc('sg-r-photos', { defaultValue: 'Photos' }), tc('sg-n-photos', { defaultValue_one: '{{count}} photo', defaultValue_other: '{{count}} photos', defaultValue: '{{count}} photos', count: images.length })],
  ];

  return (
    <div className="hm-page hm-p-submit sg">
      <aside className="sg-poster" aria-label={tc('sg-sign-label', { defaultValue: 'Your sign, as you type' })}>
        <div className="sg-poster-in">
          <YardSign draft={draft} settle={at} />
        </div>
      </aside>

      <button type="button" className="sg-strip" onClick={() => { setSignOpen(true); signDialog.current?.showModal(); }}>
        <span className="sg-strip-head">{listingType === 'RENT' ? tc('sg-for-rent', { defaultValue: 'FOR RENT' }) : tc('sg-for-sale', { defaultValue: 'FOR SALE' })}</span>
        <span className="sg-strip-price" dir="ltr">{Number(price) > 0 ? `$${lf.number(Number(price))}${listingType === 'RENT' ? tc('sg-per-mo', { defaultValue: '/MO' }) : ''}` : '$ — — —'}</span>
        <span className="sg-strip-more">{tc('sg-strip-open', { defaultValue: 'See the sign' })}</span>
      </button>
      <dialog ref={signDialog} className="sg-dialog" onClose={() => setSignOpen(false)} aria-label={tc('sg-sign-label', { defaultValue: 'Your sign, as you type' })}>
        {signOpen && <YardSign draft={draft} settle={at} />}
        <button type="button" className="sg-btn sg-btn-quiet" onClick={() => signDialog.current?.close()}>
          {tc('sg-close', { defaultValue: 'Close' })}
        </button>
      </dialog>

      <div className="sg-main">
        <SheetRef page="submit" />
        <h1 className="sg-h1">{isEditing ? tc('sg-h-edit', { defaultValue: 'Edit listing' }) : tc('sg-h-new', { defaultValue: 'Post a listing' })}</h1>
        <nav aria-label={tc('sg-steps', { defaultValue: 'Steps' })}>
          <ol className="sg-rail">
            {STEPS.map((s, i) => (
              <li key={s}>
                <button type="button" className="sg-step" aria-current={s === step ? 'step' : undefined} aria-controls={`sg-p-${s}`} onClick={() => { setError(null); setStep(s); }}>
                  <b>{i + 1}</b>
                  <span>{stepName[s]}</span>
                </button>
              </li>
            ))}
          </ol>
        </nav>

        <form onSubmit={submit} className="sg-form" noValidate>
          <fieldset disabled={pending} aria-busy={pending || undefined} className="sg-fieldset">
            {error && (
              <div role="alert" className="sg-error">
                {error}
              </div>
            )}

            <div {...panel('what')} className="sg-panel">
              <h2 id="sg-t-what" className="sg-t">{tc('sg-t-what', { defaultValue: '1. What is it?' })}</h2>
              <Tabs
                tabs={[
                  { id: 'RENT', label: tc('sg-for-rent-l', { defaultValue: 'For rent' }) },
                  { id: 'SALE', label: tc('sg-for-sale-l', { defaultValue: 'For sale' }) },
                ]}
                value={listingType}
                onChange={(id) => setListingType(id as ListingType)}
                aria-label={tc('sg-type-label', { defaultValue: 'Listing type' })}
              />
              <Field label={tc('sg-property', { defaultValue: 'Property type' })} htmlFor="property-type">
                <Select id="property-type" value={propertyType} onChange={(e) => setPropertyType(e.target.value as PropertyType)} containerClassName="sm:w-56">
                  {PROPERTY_TYPES.map((pt) => (
                    <option key={pt} value={pt}>
                      {propertyTypeLabel(pt)}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={tc('sg-title-l', { defaultValue: 'Title' })} htmlFor="title">
                <Input id="title" value={title} maxLength={120} onChange={(e) => setTitle(e.target.value)} placeholder={tc('sg-title-ph', { defaultValue: 'Sunny 2-bed near downtown' })} />
              </Field>
              <Field label={tc('sg-desc-l', { defaultValue: 'Description' })} htmlFor="description">
                <Textarea id="description" value={description} maxLength={4000} onChange={(e) => setDescription(e.target.value)} placeholder={tc('sg-desc-ph', { defaultValue: "Describe the place, the neighborhood, lease terms, what's included…" })} className="min-h-32" />
              </Field>
              <div className="sg-two">
                <Field label={priceLabel} htmlFor="price">
                  <Input id="price" type="number" min={0} value={price} onChange={(e) => setPrice(e.target.value)} placeholder={listingType === 'RENT' ? '1800' : '350000'} />
                </Field>
                <div className="sg-three">
                  <Field label={tc('sg-beds-l', { defaultValue: 'Beds' })} htmlFor="beds">
                    <Select id="beds" value={beds} onChange={(e) => setBeds(e.target.value)}>
                      {[0, 1, 2, 3, 4, 5, 6].map((b) => (
                        <option key={b} value={b}>
                          {b === 0 ? tc('sg-studio-l', { defaultValue: 'Studio' }) : b}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label={tc('sg-baths-l', { defaultValue: 'Baths' })} htmlFor="baths">
                    <Select id="baths" value={baths} onChange={(e) => setBaths(e.target.value)}>
                      {['1', '1.5', '2', '2.5', '3', '3.5', '4'].map((b) => (
                        <option key={b} value={b}>
                          {b}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label={tc('sg-sqft-l', { defaultValue: 'Sqft' })} htmlFor="sqft">
                    <Input id="sqft" type="number" min={0} value={sqft} onChange={(e) => setSqft(e.target.value)} placeholder="—" />
                  </Field>
                </div>
              </div>
              <div className="sg-fl">
                <span className="sg-lab">{tc('sg-amen-l', { defaultValue: 'Amenities' })}</span>
                <div className="sg-chips">
                  {AMENITY_OPTIONS.map((a) => {
                    const on = amenities.includes(a);
                    return (
                      <button key={a} type="button" className="sg-chip" aria-pressed={on} onClick={() => toggleAmenity(a)}>
                        <b aria-hidden="true">{on ? '✓' : '+'}</b> {a}
                      </button>
                    );
                  })}
                </div>
              </div>
              <label className="sg-check">
                <Checkbox checked={petsAllowed} onChange={(e) => setPetsAllowed(e.target.checked)} />
                {tc('sg-pets', { defaultValue: 'Pet-friendly' })}
              </label>
            </div>

            <div {...panel('where')} className="sg-panel">
              <h2 id="sg-t-where" className="sg-t">{tc('sg-t-where', { defaultValue: '2. Where is it?' })}</h2>
              <div className="sg-fl">
                <span className="sg-lab">{tc('sg-loc-l', { defaultValue: 'Location' })}</span>
                <LocationSearch
                  value={addressQuery}
                  onQueryChange={(q) => {
                    setAddressQuery(q);
                    setCoords(null);
                  }}
                  onSelect={onPickPlace}
                  placeholder={tc('sg-loc-ph', { defaultValue: 'Search an address or neighborhood' })}
                />
                <p className="sg-hint">{tc('sg-loc-hint', { defaultValue: 'Pick a suggestion to set the map location. Exact address is optional — city & state are used publicly.' })}</p>
              </div>
              <div className="sg-three sg-three-wide">
                <Field label={tc('sg-city', { defaultValue: 'City' })} htmlFor="city">
                  <Input id="city" value={city} onChange={(e) => setCity(e.target.value)} />
                </Field>
                <Field label={tc('sg-state', { defaultValue: 'State' })} htmlFor="state">
                  <Input id="state" value={state} onChange={(e) => setState(e.target.value)} />
                </Field>
                <Field label={tc('sg-zip', { defaultValue: 'ZIP' })} htmlFor="zip">
                  <Input id="zip" value={postalCode} onChange={(e) => setPostalCode(e.target.value)} />
                </Field>
              </div>
              <Field label={tc('sg-avail', { defaultValue: 'Available from' })} htmlFor="avail">
                <Input id="avail" type="date" value={availableFrom} onChange={(e) => setAvailableFrom(e.target.value)} className="w-auto" />
              </Field>
            </div>

            <div {...panel('photos')} className="sg-panel">
              <h2 id="sg-t-photos" className="sg-t">{tc('sg-t-photos', { defaultValue: '3. Photos' })}</h2>
              <p className="sg-hint">{tc('sg-photos-hint', { defaultValue: 'The first photo is the cover. The first three are taped to the post.' })}</p>
              <ImageUploader
                value={images}
                aiImages={aiImages}
                alts={imageAlts}
                foreign={foreignPhotos}
                onChange={(imgs, ai, alts) => {
                  setImages(imgs);
                  setAiImages(ai);
                  setImageAlts(alts);
                }}
                max={8}
              />
            </div>

            <div {...panel('review')} className="sg-panel">
              <h2 id="sg-t-review" className="sg-t">{tc('sg-t-review', { defaultValue: '4. Check the sign' })}</h2>
              <dl className="sg-review">
                {summaryRows.map(([target, label, value]) => (
                  <div key={label}>
                    <dt>{label}</dt>
                    <dd dir="auto">{value}</dd>
                    <button type="button" className="sg-edit" onClick={() => setStep(target)} aria-label={tc('sg-edit-row', { defaultValue: 'Change: {{what}}', what: label })}>
                      {tc('sg-edit', { defaultValue: 'Change' })}
                    </button>
                  </div>
                ))}
              </dl>
            </div>

            <div className="sg-actions">
              {at > 0 && (
                <button type="button" className="sg-btn sg-btn-quiet" onClick={() => go(-1)}>
                  {tc('sg-back', { defaultValue: 'Back' })}
                </button>
              )}
              {step !== 'review' ? (
                <button type="button" className="sg-btn" onClick={() => go(1)}>
                  {tc('sg-next', { defaultValue: 'Next: {{step}}', step: stepName[STEPS[at + 1] ?? 'review'] })}
                </button>
              ) : (
                <Button type="submit" variant="primary" loading={submitting} className="sg-btn sg-post">
                  {isEditing ? tc('sg-save', { defaultValue: 'Save changes' }) : tc('sg-post', { defaultValue: 'Post listing' })}
                </Button>
              )}
              <button type="button" className="sg-btn sg-btn-quiet sg-cancel" onClick={() => navigate({ to: isEditing ? '/homes/manage' : '/homes' })}>
                {tc('sg-cancel', { defaultValue: 'Cancel' })}
              </button>
            </div>
          </fieldset>
        </form>
      </div>
    </div>
  );
}

function Field({ label, htmlFor, children }: { label: string; htmlFor: string; children: React.ReactNode }) {
  return (
    <div className="sg-fl">
      <label htmlFor={htmlFor}>{label}</label>
      {children}
    </div>
  );
}
