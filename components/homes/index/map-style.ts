/**
 * The plat sheet's base map: the key-less OpenStreetMap raster, laid on a paper-coloured background layer at 55%
 * opacity, taken to greyscale and a little flat, so the streets read as ink on survey paper and the lots are the
 * strongest thing on the sheet. The paint is applied in the GL layer, not as a CSS filter, so the pins above stay
 * crisp. The colour is the survey ground (`--hm-survey`, `SURVEY_GROUND`); a test holds the two together.
 */
import type { StyleSpecification } from 'maplibre-gl';
import { SURVEY_GROUND } from '@/lib/homes/pages';

export const PLAT_STYLE: StyleSpecification = {
  version: 8,
  sources: {
    osm: {
      type: 'raster',
      tiles: ['https://tile.openstreetmap.org/{z}/{x}/{y}.png'],
      tileSize: 256,
      attribution: '© OpenStreetMap contributors',
    },
  },
  layers: [
    { id: 'paper', type: 'background', paint: { 'background-color': SURVEY_GROUND } },
    {
      id: 'osm',
      type: 'raster',
      source: 'osm',
      paint: {
        'raster-opacity': 0.55,
        'raster-saturation': -1,
        'raster-brightness-max': 0.9,
        'raster-contrast': -0.1,
      },
    },
  ],
};
