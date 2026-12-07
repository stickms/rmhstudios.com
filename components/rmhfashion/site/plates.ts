/**
 * The real pictures RMH Fashion uses (public/rmh-fashion/, recorded in its CREDITS.md): one Heideloff hand-coloured
 * fashion plate per collection (The Met, Open Access, CC0), the ambientCG silk of each, and the robe à la française.
 * Paths are static strings; nothing is fetched from elsewhere.
 */
import type { CollectionId } from '@/lib/fashion/collection-ids';

export interface HeideloffPlate {
  src: string;
  width: number;
  height: number;
  /** The year printed on the plate record, for the caption. */
  year: number;
  /** The Met's object number, for the credit line. */
  object: number;
}

export const PLATES: Record<CollectionId, HeideloffPlate> = {
  'galerie-des-glaces': { src: '/rmh-fashion/plates/glaces.webp', width: 515, height: 625, year: 1796, object: 137686 },
  'petit-trianon': { src: '/rmh-fashion/plates/trianon.webp', width: 515, height: 625, year: 1795, object: 137683 },
  'fetes-de-nuit': { src: '/rmh-fashion/plates/nuit.webp', width: 515, height: 625, year: 1800, object: 137699 },
  orangerie: { src: '/rmh-fashion/plates/orangerie.webp', width: 514, height: 625, year: 1799, object: 137695 },
};

export const SILKS: Record<CollectionId, string> = {
  'galerie-des-glaces': '/rmh-fashion/silk/glaces.webp',
  'petit-trianon': '/rmh-fashion/silk/trianon.webp',
  'fetes-de-nuit': '/rmh-fashion/silk/nuit.webp',
  orangerie: '/rmh-fashion/silk/orangerie.webp',
};

export const ROBE = { src: '/rmh-fashion/specimen/robe-francaise.webp', width: 455, height: 625, object: 159498 } as const;
