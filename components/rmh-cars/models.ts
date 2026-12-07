/**
 * The seven bodies of the Mews, with everything a visitor reads about them.
 *
 * Geometry and figures come from data (`lib/rideshare/cars.ts`,
 * `lib/rideshare/classes.ts`, `lib/rmh-cars/specs.ts`); the prose is written out
 * below as literal `t()` defaults, one key per string, because `i18next-cli`
 * reads defaults literally: a default passed in a variable extracts as an empty
 * string, lands in `locales/en/` as `""`, and is then served to every locale.
 */
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { getRideClass, type RideClassInfo } from '@/lib/rideshare/classes';
import { getCarBody, type CarBodySpec } from '@/lib/rideshare/cars';
import { MODEL_CLASS, MODEL_SLUGS, type ModelSlug } from '@/lib/rmh-cars/site';
import { bodyDimensions, type BodyDimensions } from '@/lib/rmh-cars/specs';

export interface ModelCopy {
  /** "The hackney": the carriage the body descends from, as an epithet. */
  epithet: string;
  tagline: string;
  blurb: string;
  drivetrain: string;
  /** The ancestor carriage's name. */
  ancestor: string;
  /** Two or three sentences on the ancestor and what the body kept. */
  ancestry: string;
  /** The livery it is shown in. */
  livery: string;
}

export interface MewsModel {
  slug: ModelSlug;
  info: RideClassInfo;
  body: CarBodySpec;
  dims: BodyDimensions;
  copy: ModelCopy;
}

type T = TFunction | ((key: string, opts: { defaultValue: string }) => string);

/** The prose for one model. A literal switch, so every default reaches `locales/en/`. */
export function modelCopy(t: T, slug: ModelSlug): ModelCopy {
  const tt = t as (key: string, opts: { defaultValue: string }) => string;
  switch (slug) {
    case 'x':
      return {
        epithet: tt('model-x-epithet', { defaultValue: 'The hackney' }),
        tagline: tt('model-x-tagline', { defaultValue: 'The everyday one' }),
        blurb: tt('model-x-blurb', {
          defaultValue: 'A five-door hatchback for up to four people, and the profile the rest of the Mews is drawn from.',
        }),
        drivetrain: tt('model-x-drivetrain', { defaultValue: 'Petrol or hybrid, front-wheel drive' }),
        ancestor: tt('model-x-ancestor', { defaultValue: 'The hackney carriage' }),
        ancestry: tt('model-x-ancestry', {
          defaultValue:
            'A hackney was a coach you hailed rather than owned, and British law still calls a licensed taxi a hackney carriage. RMH-X keeps the job and loses the horses: four seats, five doors, the shortest wait in the fleet.',
        }),
        livery: tt('model-x-livery', { defaultValue: 'Mews scarlet over coach black' }),
      };
    case 'comfort':
      return {
        epithet: tt('model-comfort-epithet', { defaultValue: 'The brougham' }),
        tagline: tt('model-comfort-tagline', { defaultValue: 'Extra legroom' }),
        blurb: tt('model-comfort-blurb', {
          defaultValue: 'A long-wheelbase saloon: a low nose, a cabin set well back and a real boot behind it.',
        }),
        drivetrain: tt('model-comfort-drivetrain', { defaultValue: 'Hybrid, rear-wheel drive' }),
        ancestor: tt('model-comfort-ancestor', { defaultValue: 'The brougham' }),
        ancestry: tt('model-comfort-ancestry', {
          defaultValue:
            'Lord Brougham had a light, closed four-wheeler built in 1838 with the coachman outside, and the type took his name; coachbuilders later gave it to car bodies with the driver ahead and the passengers enclosed behind. Comfort keeps the priorities: length between the wheels, and the cabin where the ride is smoothest.',
        }),
        livery: tt('model-comfort-livery', { defaultValue: 'Royal claret with a single gilt line' }),
      };
    case 'black':
      return {
        epithet: tt('model-black-epithet', { defaultValue: 'The state landau' }),
        tagline: tt('model-black-tagline', { defaultValue: 'Premium luxury' }),
        blurb: tt('model-black-blurb', {
          defaultValue: 'An executive saloon with the longest bonnet in the fleet and the lowest roofline over it.',
        }),
        drivetrain: tt('model-black-drivetrain', { defaultValue: 'Electric, all-wheel drive' }),
        ancestor: tt('model-black-ancestor', { defaultValue: 'The state landau' }),
        ancestry: tt('model-black-ancestry', {
          defaultValue:
            'A landau folds its roof back in two halves so the people inside can be seen, and takes its name from the town of Landau in the Palatinate. State landaus still carry heads of state in procession. RMH-Black is the closed version, for passengers who would rather not be seen.',
        }),
        livery: tt('model-black-livery', { defaultValue: 'Coach black, double gilt lining' }),
      };
    case 'green':
      return {
        epithet: tt('model-green-epithet', { defaultValue: 'The Hummingbird' }),
        tagline: tt('model-green-tagline', { defaultValue: 'Ride electric' }),
        blurb: tt('model-green-blurb', {
          defaultValue: 'A one-box electric. With no engine bay to leave room for, the cabin starts at the nose.',
        }),
        drivetrain: tt('model-green-drivetrain', { defaultValue: 'Battery electric' }),
        ancestor: tt('model-green-ancestor', { defaultValue: 'The Bersey electric cab' }),
        ancestry: tt('model-green-ancestry', {
          defaultValue:
            'Walter Bersey’s battery cabs plied London’s streets from 1897, and the whine of their motors earned them the name Hummingbirds. Green finishes what they started: no engine, no tailpipe, and the cabin pushed forward into the space an engine would have taken.',
        }),
        livery: tt('model-green-livery', { defaultValue: 'Coachwork green with a gilt waistline' }),
      };
    case 'xl':
      return {
        epithet: tt('model-xl-epithet', { defaultValue: 'The charabanc' }),
        tagline: tt('model-xl-tagline', { defaultValue: 'Room for the crew' }),
        blurb: tt('model-xl-blurb', {
          defaultValue: 'A three-row people carrier with a squared-off tail: the tallest, widest body on the road fleet.',
        }),
        drivetrain: tt('model-xl-drivetrain', { defaultValue: 'Hybrid, all-wheel drive' }),
        ancestor: tt('model-xl-ancestor', { defaultValue: 'The char-à-bancs' }),
        ancestry: tt('model-xl-ancestry', {
          defaultValue:
            'A char-à-bancs is a carriage with benches: rows of forward-facing seats for a party on an outing, and later the name of the first motor coaches. XL seats six on three rows, for the trip where everyone arrives together or nobody does.',
        }),
        livery: tt('model-xl-livery', { defaultValue: 'Scarlet and ivory, the outing livery' }),
      };
    case 'bike':
      return {
        epithet: tt('model-bike-epithet', { defaultValue: 'The dandy horse' }),
        tagline: tt('model-bike-tagline', { defaultValue: 'Beat the traffic' }),
        blurb: tt('model-bike-blurb', {
          defaultValue: 'A single-rider e-bike: a frame, a saddle and two wheels, for a quick solo hop across town.',
        }),
        drivetrain: tt('model-bike-drivetrain', { defaultValue: 'Pedal-assist electric' }),
        ancestor: tt('model-bike-ancestor', { defaultValue: 'The Laufmaschine' }),
        ancestry: tt('model-bike-ancestry', {
          defaultValue:
            'Karl Drais rode his running machine, a two-wheeler pushed along with the feet, through Mannheim in 1817; London sold it as the hobby horse and mocked its riders as dandies. The Bike adds pedals and a motor that only helps while you pedal, and keeps the idea: one rider, two wheels, no queue.',
        }),
        livery: tt('model-bike-livery', { defaultValue: 'Gilt frame, scarlet guards' }),
      };
    case 'heli':
      return {
        epithet: tt('model-heli-epithet', { defaultValue: 'The balloon' }),
        tagline: tt('model-heli-tagline', { defaultValue: 'Skip the ground' }),
        blurb: tt('model-heli-blurb', {
          defaultValue: 'A four-seat light helicopter: a glass pod, a tail boom, and the only body in the Mews that never touches the road.',
        }),
        drivetrain: tt('model-heli-drivetrain', { defaultValue: 'Turbine, five-blade main rotor' }),
        ancestor: tt('model-heli-ancestor', { defaultValue: 'The Montgolfier balloon' }),
        ancestry: tt('model-heli-ancestry', {
          defaultValue:
            'In November 1783 a Montgolfier hot-air balloon carried the first people into free flight over Paris. Every other body in the Mews descends from something with wheels; this one descends from that, and is priced at twelve times an RMH-X fare to match.',
        }),
        livery: tt('model-heli-livery', { defaultValue: 'Coach black with a gilt rotor band' }),
      };
  }
}

/** Every model, in showroom order, with its figures and translated copy. */
export function useModels(): MewsModel[] {
  const { t } = useTranslation('c-rmh-cars');
  return MODEL_SLUGS.map((slug) => {
    const info = getRideClass(MODEL_CLASS[slug])!;
    const body = getCarBody(MODEL_CLASS[slug])!;
    return { slug, info, body, dims: bodyDimensions(body), copy: modelCopy(t, slug) };
  });
}
