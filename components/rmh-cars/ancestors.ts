/**
 * The picture of the carriage each body descends from, and the caption that says exactly what the picture is
 * (a design drawing, an etching, an enamel knob: never the machine it stands for). Shared by the model poster and
 * the heritage road. Every file is recorded in public/images/rmh-cars/CREDITS.md.
 */
import type { ModelSlug } from '@/lib/rmh-cars/site';

export const ANCESTOR: Record<ModelSlug, { src: string; w: number; h: number }> = {
  x: { src: '/images/rmh-cars/ancestor-x.webp', w: 1200, h: 827 },
  comfort: { src: '/images/rmh-cars/ancestor-comfort.webp', w: 1200, h: 830 },
  black: { src: '/images/rmh-cars/ancestor-black.webp', w: 1200, h: 812 },
  green: { src: '/images/rmh-cars/ancestor-green.webp', w: 1200, h: 846 },
  xl: { src: '/images/rmh-cars/ancestor-xl.webp', w: 1200, h: 869 },
  bike: { src: '/images/rmh-cars/ancestor-bike.webp', w: 1000, h: 732 },
  heli: { src: '/images/rmh-cars/ancestor-heli.webp', w: 880, h: 1100 },
};

/** What each ancestor picture is, said plainly: the print or drawing, its maker, its date and who holds it. */
export function pictureCaption(t: (key: string, opts: { defaultValue: string }) => string, slug: ModelSlug): string {
  switch (slug) {
    case 'x':
      return t('mp-pic-x', { defaultValue: 'A hansom cab: Brewster & Co. design drawing, 1884. The Metropolitan Museum of Art.' });
    case 'comfort':
      return t('mp-pic-comfort', { defaultValue: 'A brougham: Brewster & Co. design drawing, 1877. The Metropolitan Museum of Art.' });
    case 'black':
      return t('mp-pic-black', { defaultValue: 'A landau: Brewster & Co. design drawing, mid-nineteenth century. The Metropolitan Museum of Art.' });
    case 'green':
      return t('mp-pic-green', { defaultValue: 'The Bersey electric cab, a plate from a motoring journal of 1896. Wikimedia Commons, public domain.' });
    case 'xl':
      return t('mp-pic-xl', {
        defaultValue: 'A wagonette, Brewster & Co. design drawing: the nearest body in the Met’s collection to a char-à-bancs.',
      });
    case 'bike':
      return t('mp-pic-bike', {
        defaultValue: '“A match between a race horse, and a hobby horse”: an etching of a draisine and its riders, about 1819. Library of Congress.',
      });
    case 'heli':
      return t('mp-pic-heli', { defaultValue: 'A balloon ascent on an enamel knob, about 1783. The Metropolitan Museum of Art.' });
  }
}

