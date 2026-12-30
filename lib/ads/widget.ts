/**
 * Fills the places for an advertisement on a page drawn by Rust (`web-rs/crates/ui/src/ui/ad.rs`), as
 * `components/ads/AdSlot.tsx` does on a React one: the same gate, nothing asked for until the place is near the window,
 * its height held before the creative lands, and the place gone when there is nothing to show. Built as a widget
 * (vite.islands.config.ts), named by the bridge, and loaded only by a page with such a place.
 */
import { COOKIE_CONSENT_STORAGE_KEY } from '@/lib/cookie-consent';
import { isDiscordActivity } from '@/lib/discord-activity';
import {
  AD_PLACEMENTS,
  ADSENSE_CLIENT_ID,
  adsAllowed,
  adsPersonalized,
  slotIdFor,
  type AdConsent,
  type AdPlacement,
} from './adsense';
import { loadAdSense, preconnectAds, pushAd } from './loader';

function consent(): AdConsent {
  try {
    const said = localStorage.getItem(COOKIE_CONSENT_STORAGE_KEY);
    return said === 'all' || said === 'essential' ? said : null;
  } catch {
    return null;
  }
}

function fill(place: HTMLElement): () => void {
  const placement = place.dataset.adPlacement as AdPlacement;
  const { format, fullWidthResponsive, minHeight } = AD_PLACEMENTS[placement];
  const ins = document.createElement('ins');
  ins.className = 'adsbygoogle block';
  Object.assign(ins.style, { display: 'block', minHeight: `${minHeight}px` });
  Object.assign(ins.dataset, {
    adClient: ADSENSE_CLIENT_ID,
    adSlot: slotIdFor(placement),
    adFormat: format,
    fullWidthResponsive: String(fullWidthResponsive),
  });
  place.append(ins);
  place.hidden = false;

  let left = false;
  const collapse = () => {
    if (!left) place.hidden = true;
  };
  const near = new IntersectionObserver(
    (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      near.disconnect();
      preconnectAds();
      loadAdSense(ADSENSE_CLIENT_ID, adsPersonalized(consent())).then(() => {
        if (!left) pushAd();
      }, collapse);
    },
    { rootMargin: '400px' },
  );
  near.observe(place);
  // The tag says how it went on the element and calls nobody.
  const status = new MutationObserver(() => {
    if (ins.dataset.adStatus === 'unfilled') collapse();
    if (ins.dataset.adStatus) status.disconnect();
  });
  status.observe(ins, { attributes: true, attributeFilter: ['data-ad-status'] });
  return () => {
    left = true;
    near.disconnect();
    status.disconnect();
    ins.remove();
    place.hidden = true;
  };
}

const mounted = new WeakSet<HTMLElement>();
/** Fills the page's places when this reader may be shown one, again when they answer the cookie notice, and empties
    them when they take the answer back. */
export function mountAds(root: ParentNode): void {
  for (const place of root.querySelectorAll<HTMLElement>('[data-ad-placement]')) {
    if (mounted.has(place)) continue;
    mounted.add(place);
    if (!slotIdFor(place.dataset.adPlacement as AdPlacement)) continue;
    let empty: (() => void) | null = null;
    const sync = () => {
      const allowed = adsAllowed({
        clientId: ADSENSE_CLIENT_ID,
        pathname: location.pathname,
        tier: place.dataset.tier ?? null,
        sessionResolved: true,
        consent: consent(),
        discordActivity: isDiscordActivity(),
      });
      if (allowed && !empty) empty = fill(place);
      else if (!allowed && empty) {
        empty();
        empty = null;
      }
    };
    sync();
    addEventListener('rmh:cookie-consent', sync);
    addEventListener('rmh:cookie-consent-reset', sync);
  }
}
