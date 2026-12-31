/**
 * What the Rust pages of Adaptive Intelligence take from the React app's own modules (`data.ts` puts it in
 * `web-rs.json`): the photographs, the references, the Careers neuron, and how each language lists a few names.
 */
import { HALL_PHOTO_IDS } from '@/components/rmhtech/keynote/hall-ids';
import { PHOTOS, photoImg, type KeynotePhotoId } from '@/components/rmhtech/keynote/photos';
import { REF_IDS, REFERENCES } from '@/components/rmhtech/references';
import { growArbor } from '@/lib/adaptive-intelligence/arbor';
import { LOCALES } from '@/lib/i18n/config';

/** The Careers page's neuron (`SOMA` and `TIPS` of pages/CareersPage.tsx). */
const arbor = () =>
  growArbor(
    88,
    { x: 104, y: 300, r: 36 },
    [0, 1, 2, 3, 4, 5].map((i) => [500, 70 + i * 104] as const),
  );

/** A conjunction of one to four names, each a `{n}` to fill, as `Intl.ListFormat` writes it in each language. */
const lists = () =>
  Object.fromEntries(
    LOCALES.map((locale) => {
      const format = new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' });
      return [locale, [1, 2, 3, 4].map((n) => format.format(Array.from({ length: n }, (_, i) => `{${i}}`)))];
    }),
  );

export function adaptive() {
  return {
    photos: (Object.keys(PHOTOS) as KeynotePhotoId[]).map((id) => {
      const { year, credit, source, bitmap, w, h } = PHOTOS[id];
      const { src, srcSet } = photoImg(id);
      return { id, src, srcset: srcSet, width: w, height: h, year, bitmap: Boolean(bitmap), credit, source };
    }),
    hall: HALL_PHOTO_IDS,
    refs: REF_IDS.map((id) => REFERENCES[id]),
    arbor: arbor(),
    lists: lists(),
  };
}
