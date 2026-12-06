/**
 * The house prices, in SEK, per guest. Pairings are priced separately.
 *
 * Their own module (re-exported by `menu.ts`) because the front page's
 * `Restaurant` JSON-LD names the price in a route `head()`, which ships in the
 * entry bundle, and `menu.ts` brings the globe's geometry with it.
 */
export const MENU_PRICE_SEK = 1450;
export const WINE_PAIRING_SEK = 950;
export const JUICE_PAIRING_SEK = 650;
