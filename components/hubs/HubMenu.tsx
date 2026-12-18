import { Link } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { MorphMenuCard, MorphPanel, MorphPanelTrigger, type MorphPanelTriggerProps } from '@/components/ui/morph-menu';
import { SERVICES, VENTURES, type ChipId } from './identities';
import { MENU_DESTINATIONS } from './menu-data';
import { RebarCollage, RebarPanelGround, RRH_CARD_CLIP, rrhPatchClip } from './rebar';
import { Wordmark } from './Swatches';

/**
 * The picture panel of a folder on /ventures and /services: pressing the folder (anywhere on it) morphs it into three
 * cards, the photo of the place with its wordmark and one arrow to the destination, its main pages in its own colours,
 * a second photo. It is MorphPanel (components/ui/morph-menu.tsx): markup and CSS only, so it works in a static
 * document that ships no script. Each hub defines its own wordmark symbols once (WordmarkSprite); the panel points at
 * them.
 *
 * The folder's trigger is `HubPanelTrigger`; its panel, `HubPanel`, is rendered right after the folder. The ids and the
 * anchor ident come from the chip, so the pair needs nothing else. Brand names are not translated.
 */

/** The panel's id and the dashed ident that ties it to its folder. */
export const hubPanelId = (chip: ChipId) => `hub-panel-${chip}`;
export const hubAnchor = (chip: ChipId) => `--mp-${chip}`;

/** The card pictures: shelf outputs at their final sizes (public/images/hubs-menu, 480px and a larger file). */
const SHAPE = { a: 3 / 4, b: 2 / 3 } as const;
/** Four sources are smaller than 960px across and are not scaled up: their larger file is the source's own width. */
const NARROW: Partial<Record<`${ChipId}-${'a' | 'b'}`, number>> = {
  'adaptive-a': 611,
  'deeplink-b': 607,
  'rideshare-a': 940,
  'cars-b': 540,
};
const SIZES = '(min-width: 768px) 536px, calc(100vw - 56px)';

/**
 * A card photo in its two widths. Lazy and async, and inside a closed popover, so it loads only when its panel opens.
 * The card's link names it, so the picture has no text of its own.
 */
function Photo({ chip, shot }: { chip: ChipId; shot: 'a' | 'b' }) {
  const wide = NARROW[`${chip}-${shot}`] ?? 960;
  const file = (w: number) => `/images/hubs-menu/${chip}-${shot}-${w}.webp`;
  return (
    <span className="hm-pic mp-card__media">
      <img
        src={file(wide)}
        srcSet={`${file(480)} 480w, ${file(wide)} ${wide}w`}
        sizes={SIZES}
        width={wide}
        height={Math.round(wide * SHAPE[shot])}
        alt=""
        loading="lazy"
        decoding="async"
      />
    </span>
  );
}

/** The folder's button: its text is what the folder already shows, and its `::after` covers the whole folder. */
export function HubPanelTrigger({ chip, ...rest }: Omit<MorphPanelTriggerProps, 'panelId' | 'anchor'> & { chip: ChipId }) {
  return <MorphPanelTrigger panelId={hubPanelId(chip)} anchor={hubAnchor(chip)} {...rest} />;
}

const ENTRIES = [...VENTURES, ...SERVICES] as ReadonlyArray<{ chip: ChipId; href: string; name: string }>;

export function HubPanel({ chip }: { chip: ChipId }) {
  const { t } = useTranslation(['site', 'feed']);
  const entry = ENTRIES.find((e) => e.chip === chip)!;
  const { href, name } = entry;

  // Spelled out per destination: i18next-cli cannot see through a computed key, and a key it never sees is never
  // translated. The facts and verbs are the hubs' own strings, under their own keys.
  const fact: Record<ChipId, string> = {
    capital: t('ventures-fact-capital', { defaultValue: 'Long-horizon capital behind the operators' }),
    datacenter: t('ventures-fact-datacenter', { defaultValue: '6 campuses, 148 MW contracted' }),
    pmc: t('ventures-fact-pmc', { defaultValue: 'Operators, intelligence cell, logistics' }),
    research: t('ventures-fact-research-v2', { defaultValue: '12 fields, an archive, the r‑index' }),
    adaptive: t('ventures-fact-adaptive', { defaultValue: 'Applied AI across the platform' }),
    deeplink: t('ventures-fact-deeplink', { defaultValue: 'Neurotechnology' }),
    elections: t('ventures-fact-elections', { defaultValue: 'Live results, forecasts, leagues' }),
    homes: t('services-verb-homes', { defaultValue: 'Find a home' }),
    ladder: t('services-verb-ladder-v2', { defaultValue: 'Find an early‑career job' }),
    rideshare: t('services-verb-rideshare', { defaultValue: 'Get a ride, or drive one' }),
    rebar: t('services-verb-restaurant', { defaultValue: 'Book a table' }),
    med: t('services-verb-medschools', { defaultValue: 'Check a med school' }),
    cars: t('services-verb-cars', { defaultValue: 'Look at a car' }),
    fashion: t('services-verb-fashion', { defaultValue: 'Dress a figure' }),
    exchange: t('services-verb-rmexchange', { defaultValue: 'Trade with play money' }),
  };

  // Keyed `<chip>/<page id>`; the keys are `hub-menu-<chip>-<page id>`.
  const page: Record<string, string> = {
    'capital/businesses': t('hub-menu-capital-businesses', { defaultValue: 'Businesses' }),
    'capital/deals': t('hub-menu-capital-deals', { defaultValue: 'Transactions' }),
    'capital/platform': t('hub-menu-capital-platform', { defaultValue: 'Our platform' }),
    'capital/insights': t('hub-menu-capital-insights', { defaultValue: 'Insights' }),
    'capital/careers': t('hub-menu-capital-careers', { defaultValue: 'Careers' }),
    'datacenter/facilities': t('hub-menu-datacenter-facilities', { defaultValue: 'Facilities' }),
    'datacenter/power': t('hub-menu-datacenter-power', { defaultValue: 'Power' }),
    'datacenter/network': t('hub-menu-datacenter-network', { defaultValue: 'Network' }),
    'datacenter/platform': t('hub-menu-datacenter-platform', { defaultValue: 'Platform' }),
    'datacenter/tour': t('hub-menu-datacenter-tour', { defaultValue: 'Hall tour' }),
    'adaptive/emulator': t('hub-menu-adaptive-emulator', { defaultValue: 'Emulator' }),
    'adaptive/models': t('hub-menu-adaptive-models', { defaultValue: 'Models' }),
    'adaptive/simulations': t('hub-menu-adaptive-simulations', { defaultValue: 'Simulations' }),
    'adaptive/compute': t('hub-menu-adaptive-compute', { defaultValue: 'Compute' }),
    'adaptive/ledger': t('hub-menu-adaptive-ledger', { defaultValue: 'Ledger' }),
    'deeplink/co-scientist': t('hub-menu-deeplink-co-scientist', { defaultValue: 'The co-scientist' }),
    'deeplink/capabilities': t('hub-menu-deeplink-capabilities', { defaultValue: 'Capabilities' }),
    'deeplink/atlas': t('hub-menu-deeplink-atlas', { defaultValue: 'Atlas' }),
    'deeplink/instrument': t('hub-menu-deeplink-instrument', { defaultValue: 'Instrument' }),
    'deeplink/methods': t('hub-menu-deeplink-methods', { defaultValue: 'Methods' }),
    'research/search': t('hub-menu-research-search', { defaultValue: 'Search' }),
    'research/fields': t('hub-menu-research-fields', { defaultValue: 'Fields' }),
    'research/authors': t('hub-menu-research-authors-v2', { defaultValue: 'Researchers' }),
    'research/r-index': t('hub-menu-research-r-index', { defaultValue: 'The r‑index' }),
    'research/psychology': t('hub-menu-research-psychology', { defaultValue: 'Psychology' }),
    'pmc/capabilities': t('hub-menu-pmc-capabilities', { defaultValue: 'Capabilities' }),
    'pmc/operations': t('hub-menu-pmc-operations', { defaultValue: 'Operations' }),
    'pmc/careers': t('hub-menu-pmc-careers', { defaultValue: 'Careers' }),
    'pmc/command': t('hub-menu-pmc-command', { defaultValue: 'Command' }),
    'pmc/contact': t('hub-menu-pmc-contact', { defaultValue: 'Contact' }),
    'elections/map': t('hub-menu-elections-map', { defaultValue: 'Map' }),
    'elections/races': t('hub-menu-elections-races', { defaultValue: 'Races' }),
    'elections/forecast': t('hub-menu-elections-forecast', { defaultValue: 'Forecast' }),
    'elections/leagues': t('hub-menu-elections-leagues', { defaultValue: 'Leagues' }),
    'elections/calendar': t('hub-menu-elections-calendar', { defaultValue: 'Calendar' }),
    'homes/browse': t('hub-menu-homes-browse', { defaultValue: 'Browse' }),
    'homes/compare': t('hub-menu-homes-compare', { defaultValue: 'Compare' }),
    'homes/rent-split': t('hub-menu-homes-rent-split', { defaultValue: 'Rent split' }),
    'homes/submit': t('hub-menu-homes-submit', { defaultValue: 'Post a listing' }),
    'ladder/how-it-works': t('hub-menu-ladder-how-it-works', { defaultValue: 'How it works' }),
    'ladder/rungs': t('hub-menu-ladder-rungs', { defaultValue: 'The rungs' }),
    'ladder/jobs': t('hub-menu-ladder-jobs', { defaultValue: 'Browse jobs' }),
    'ladder/faq': t('hub-menu-ladder-faq', { defaultValue: 'Questions' }),
    'rideshare/rideshare': t('hub-menu-rideshare-rideshare', { defaultValue: 'Rideshare' }),
    'rideshare/fares': t('hub-menu-rideshare-fares', { defaultValue: 'Tariff' }),
    'rideshare/safety': t('hub-menu-rideshare-safety', { defaultValue: 'Safety' }),
    'rideshare/ride': t('hub-menu-rideshare-ride', { defaultValue: 'Request a ride' }),
    'rebar/menu': t('hub-menu-rebar-menu', { defaultValue: 'The menu' }),
    'rebar/kitchen': t('hub-menu-rebar-kitchen', { defaultValue: 'The kitchen' }),
    'rebar/cellar': t('hub-menu-rebar-cellar', { defaultValue: 'The cellar' }),
    'rebar/reservations': t('hub-menu-rebar-reservations', { defaultValue: 'Reservations' }),
    'rebar/visit': t('hub-menu-rebar-visit', { defaultValue: 'Visit' }),
    'med/schools': t('hub-menu-med-schools', { defaultValue: 'All schools' }),
    'med/tracker': t('hub-menu-med-tracker', { defaultValue: 'My cycle' }),
    'med/practice': t('hub-menu-med-practice', { defaultValue: 'Interview practice' }),
    'med/live': t('hub-menu-med-live', { defaultValue: 'Live activity' }),
    'med/ask': t('hub-menu-med-ask', { defaultValue: 'Ask about schools' }),
    'cars/models': t('hub-menu-cars-models', { defaultValue: 'Showroom' }),
    'cars/fares': t('hub-menu-cars-fares', { defaultValue: 'Tariff' }),
    'cars/ownership': t('hub-menu-cars-ownership', { defaultValue: 'Ownership' }),
    'cars/heritage': t('hub-menu-cars-heritage', { defaultValue: 'Heritage' }),
    'cars/safety': t('hub-menu-cars-safety', { defaultValue: 'Safety' }),
    'fashion/maison': t('hub-menu-fashion-maison', { defaultValue: 'The Maison' }),
    'fashion/collections': t('hub-menu-fashion-collections', { defaultValue: 'Collections' }),
    'fashion/atelier': t('hub-menu-fashion-atelier', { defaultValue: 'Atelier' }),
    'fashion/studio': t('hub-menu-fashion-studio', { defaultValue: 'Studio' }),
    'fashion/lookbook': t('hub-menu-fashion-lookbook', { defaultValue: 'Lookbook' }),
    'exchange/trade': t('hub-menu-exchange-trade', { defaultValue: 'Trade' }),
    'exchange/leaderboard': t('hub-menu-exchange-leaderboard', { defaultValue: 'Leaderboard' }),
    'exchange/street': t('hub-menu-exchange-street', { defaultValue: 'Street' }),
    'exchange/api': t('hub-menu-exchange-api', { defaultValue: 'API' }),
  };

  const pages = MENU_DESTINATIONS[chip].pages;
  const first = pages[0]!;
  const firstLabel = page[`${chip}/${first.id}`] ?? first.id;
  const pagesId = `hm-pages-${chip}`;
  const isVenture = VENTURES.some((v) => v.chip === chip);
  // Rebar & Rutabaga's panel is its own maximalist site in small: collages in place of photos, torn cards, a colour
  // patch under each page (hub-menu.css `.hm-panel--rr`, rebar.tsx). Everything else is the shared panel's.
  const rr = chip === 'rebar';
  const panelClass = isVenture ? 'hm-panel' : rr ? 'hm-panel hm-panel--flat hm-panel--rr' : 'hm-panel hm-panel--flat';
  const art = (shot: 'a' | 'b') => (rr ? <RebarCollage shot={shot} /> : <Photo chip={chip} shot={shot} />);
  const clip = (k: keyof typeof RRH_CARD_CLIP) => (rr ? { clipPath: RRH_CARD_CLIP[k] } : undefined);

  return (
    <MorphPanel
      id={hubPanelId(chip)}
      label={name}
      closeLabel={t('hub-menu-close', { defaultValue: 'Close' })}
      anchor={hubAnchor(chip)}
      tint={isVenture ? chip : undefined}
      className={panelClass}
    >
      {rr && <RebarPanelGround />}
      <MorphMenuCard index={0} variant="picture" style={clip('a')}>
        {art('a')}
        <div className="hm-cap">
          <span className="hm-wm hm-wm--card" aria-hidden="true">
            <Wordmark chip={chip} name={name} />
          </span>
          <Link to={href} className="hm-link" aria-label={t('hub-menu-open', { defaultValue: 'Open {{name}}', name })}>
            <span className="mp-card__arrow">
              <ArrowRight aria-hidden className="rtl-flip" />
            </span>
          </Link>
        </div>
      </MorphMenuCard>
      <MorphMenuCard index={1} variant="info" data-chip={chip} className="hm-info" style={clip('info')}>
        <p className="hm-fact">
          <bdi>{fact[chip]}</bdi>
        </p>
        <p id={pagesId} className="hm-meta hm-pages-heading">
          {t('hub-menu-pages', { defaultValue: 'Main pages' })}
        </p>
        <ul className="hm-pages" aria-labelledby={pagesId}>
          {pages.map((p, i) => (
            <li key={p.id} style={rr ? ({ '--rrh-patch': rrhPatchClip(i) } as React.CSSProperties) : undefined}>
              <Link to={p.href}>{page[`${chip}/${p.id}`] ?? p.id}</Link>
            </li>
          ))}
        </ul>
      </MorphMenuCard>
      <MorphMenuCard index={2} variant="picture" style={clip('b')}>
        {art('b')}
        <div className="hm-cap">
          <Link to={first.href} className="hm-link hm-link--text hm-meta">
            {firstLabel}
          </Link>
        </div>
      </MorphMenuCard>
    </MorphPanel>
  );
}
