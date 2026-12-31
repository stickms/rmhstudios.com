/**
 * What the brand sites in Rust (web-rs/sites/, docs/web-rs.md) take from the Vite build: each page's stylesheets in the
 * order its React route links them, and the faces its first screen preloads. The names are those of the sources the
 * React routes import; `asset` finds what Vite built from each.
 */

export interface BrandPage {
  /** Stylesheets after the site's app sheet, in order, as paths in the repository. */
  sheets: string[];
  /** The woff2 files the page preloads, as paths under `app/fonts/vendor/`. */
  faces: string[];
  themeColor?: string;
}

const face = (family: string, file: string, set = '@fontsource') => `app/fonts/vendor/${set}/${family}/files/${file}.woff2`;
const latin = (family: string, weight = '400') => face(family, `${family}-latin-${weight}-normal`);
const variable = (family: string, rest = 'wght-normal') =>
  face(family, `${family}-latin-${rest}`, '@fontsource-variable');

const FX = 'components/venture-fx/venture-fx.css';

function cars(slug: string, ...own: string[]): [string, BrandPage] {
  return [
    `brand:cars/${slug}`,
    {
      sheets: [
        'app/fonts/rmh-cars.css',
        FX,
        'components/rmh-cars/rmh-cars.css',
        ...own.map((name) => `components/rmh-cars/pages/${name}.css`),
      ],
      faces: [latin('marcellus-sc'), variable('lora')],
      themeColor: '#0b0809',
    },
  ];
}

function fashion(slug: string, own: string): [string, BrandPage] {
  return [
    `brand:fashion/${slug}`,
    {
      sheets: [
        'app/fonts/rmh-fashion.css',
        FX,
        'components/rmhfashion/site/fashion-house.css',
        `components/rmhfashion/site/fashion-${own}.css`,
      ],
      faces: [latin('instrument-serif'), variable('newsreader')],
    },
  ];
}

function rebar(slug: string, own: string, faces: string[], fontsFirst = false): [string, BrandPage] {
  const base = 'components/rebar-rutabaga/pages/rr-base.css';
  const page = `components/rebar-rutabaga/pages/rr-${own}.css`;
  const fonts = `app/fonts/rr-${own}.css`;
  return [
    `brand:rebar/${slug}`,
    {
      sheets: [
        'app/fonts/rebar-rutabaga.css',
        FX,
        'components/rebar-rutabaga/rebar-rutabaga.css',
        'components/rebar-rutabaga/rr-chrome.css',
        'components/rebar-rutabaga/pages/rr-status.css',
        ...(fontsFirst ? [fonts, base] : [base, fonts]),
        page,
      ],
      faces: [variable('alegreya'), variable('besley'), latin('bagel-fat-one'), ...faces],
    },
  ];
}

export const BRAND_PAGES: Record<string, BrandPage> = Object.fromEntries([
  cars('index', 'index'),
  cars('models', 'models'),
  cars('model', 'model'),
  cars('rideshare', 'rideshare'),
  cars('fares', 'fares'),
  cars('safety', 'safety'),
  cars('ownership', 'ownership'),
  cars('heritage', 'heritage'),
  fashion('index', 'index'),
  fashion('maison', 'maison'),
  fashion('plan', 'plan'),
  fashion('album', 'album'),
  fashion('atelier', 'atelier'),
  fashion('studio', 'studio'),
  fashion('lookbook', 'lookbook'),
  fashion('appointments', 'appointments'),
  rebar('index', 'index', [latin('bungee-shade'), latin('rubik-wet-paint'), latin('gloock')]),
  rebar('menu', 'menu', [latin('shrikhand'), variable('bodoni-moda', 'opsz-italic'), latin('major-mono-display')], true),
  rebar('course', 'course', [variable('climate-crisis', 'year-normal'), latin('rampart-one'), latin('syne-mono')]),
  rebar('kitchen', 'kitchen', [latin('rye'), latin('bowlby-one'), latin('courier-prime')]),
  rebar('rooms', 'rooms', [latin('cinzel-decorative', '900'), latin('syncopate', '700'), latin('codystar')]),
  rebar('private', 'private', [latin('unifrakturcook', '700'), latin('pinyon-script'), latin('rubik-beastly')]),
  rebar('cellar', 'cellar', [latin('pirata-one'), latin('rubik-glitch')]),
  rebar('house', 'house', [latin('abril-fatface'), latin('monoton'), latin('vt323')]),
  rebar('visit', 'visit', [latin('rubik-mono-one'), latin('lobster'), latin('limelight')]),
  rebar('reservations', 'reservations', [latin('sancreek'), latin('ewert'), latin('smokum')]),
]);
