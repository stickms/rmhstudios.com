/**
 * The words for each campus, in one place: the campus index, the campus pages, the cooling and sustainability tables
 * all read them, and they are spelled out as literal `t()` keys rather than composed from the campus id —
 * `i18next-cli` cannot see through a computed key, so `t(\`fac-${id}-desc\`)` would never reach `locales/` and every
 * other language would serve English forever. The figures live in `lib/datacenter/campuses.ts`.
 */
import { useTranslation } from 'react-i18next';
import type { CampusId } from '@/lib/datacenter/campus-ids';
import type { CoolingDesign, PowerSupply } from '@/lib/datacenter/campuses';

export interface CampusCopy {
  /** The one-line cooling description from the spec table. */
  cooling: string;
  /** The campus's paragraph. */
  desc: string;
  /** What the campus page adds: the floor as someone who works it would describe it. */
  floor: string;
}

export function useCampusCopy(): Record<CampusId, CampusCopy> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    'ash-01': {
      cooling: t('fac-ash-cooling', { defaultValue: 'Rear-door heat exchangers, N+2 chillers' }),
      desc: t('fac-ash-desc', {
        defaultValue:
          'The anchor campus, and the one the rest of the estate is measured against. Four halls on a 62 MW utility feed, two substations on separate transmission paths, and the densest peering fabric we touch anywhere — fourteen carriers enter the building through two diverse conduits.',
      }),
      floor: t('fac-ash-floor', {
        defaultValue:
          'Hall 4 is the accelerator hall: twelve rows of liquid-ready cabinets on manifolds that were plumbed before the first customer signed. The meet-me room sits on the ground floor between the two conduit entries, so no cross-connect climbs a riser.',
      }),
    },
    'dub-02': {
      cooling: t('fac-dub-cooling', { defaultValue: 'Indirect free cooling, 8,400 h/year' }),
      desc: t('fac-dub-desc', {
        defaultValue:
          'The European landing point and the most efficient hall we run: Irish ambient means indirect free cooling for all but a few hundred hours a year, and the supply is 100% renewable on a fifteen-year wind PPA. Data stays in the EU by contract as well as by geography.',
      }),
      floor: t('fac-dub-floor', {
        defaultValue:
          'The air handlers are the size of the hall beside them, because moving a lot of mild air slowly costs less than chilling a little of it. The compressors that back them up ran for 312 hours in the last twelve months.',
      }),
    },
    'sin-01': {
      cooling: t('fac-sin-cooling', { defaultValue: 'Direct-to-chip liquid, 40 kW racks' }),
      desc: t('fac-sin-desc', {
        defaultValue:
          'The APAC hall, liquid cooled end to end because at 30 °C ambient with 80% humidity air is the expensive coolant. It carries the worst PUE in the estate and the best watts-per-rack, which is the trade tropical density actually makes.',
      }),
      floor: t('fac-sin-floor', {
        defaultValue:
          'Eighteen metres to the roof, the tallest hall we own, so the coolant distribution units and the manifolds run overhead and the floor stays clear for cabinets. Every row has its own CDU and its own leak detection loop.',
      }),
    },
    'fra-03': {
      cooling: t('fac-fra-cooling', { defaultValue: 'Adiabatic, with district heat export' }),
      desc: t('fac-fra-desc', {
        defaultValue:
          'Continental Europe’s interconnection point, and the campus that exports its waste heat: recovered water leaves the building at 42 °C into a district heating loop that serves about 1,300 homes over a winter.',
      }),
      floor: t('fac-fra-floor', {
        defaultValue:
          'Eighteen carriers land here, more than at Ashburn, because Frankfurt is where Europe’s networks meet. The heat exchanger plant that feeds the district loop sits in the old loading bay and has its own meter the city reads.',
      }),
    },
    'pdx-01': {
      cooling: t('fac-pdx-cooling', { defaultValue: 'Evaporative, WUE 0.21 L/kWh' }),
      desc: t('fac-pdx-desc', {
        defaultValue:
          'The west-coast site, on hydro supply and the transpacific cable landings. Smaller than the others on purpose: it exists so a US customer can hold a second copy of their estate on a different grid interconnection without leaving the country.',
      }),
      floor: t('fac-pdx-floor', {
        defaultValue:
          'Two halls and land for six more. Most of the floor is the warm standby side of customers whose primary is in Ashburn, so its busiest days are the rehearsed failovers, twice a year per customer.',
      }),
    },
    'gru-01': {
      cooling: t('fac-gru-cooling', { defaultValue: 'Chilled water, N+1' }),
      desc: t('fac-gru-desc', {
        defaultValue:
          'The newest campus, opened to serve South American latency rather than to chase capacity. Two halls, room on the land for four more, and the only site in the estate where we still buy grid power on a spot contract.',
      }),
      floor: t('fac-gru-floor', {
        defaultValue:
          'Opened in 2024 with chilled water because the local maintenance market knows it well; the second phase is designed for liquid. It is the campus with the most room, and it is priced to fill.',
      }),
    },
  };
}

/** How a campus buys power, in words. */
export function useSupplyLabels(): Record<PowerSupply, string> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    'solar-wind-ppa': t('supply-solar-wind', { defaultValue: 'Solar and wind PPAs' }),
    'wind-ppa': t('supply-wind', { defaultValue: 'Wind PPA' }),
    hydro: t('supply-hydro', { defaultValue: 'Hydro, on a utility green tariff' }),
    'solar-import': t('supply-solar-import', { defaultValue: 'Regional solar PPA, grid for the rest' }),
    'spot-grid': t('supply-spot', { defaultValue: 'Grid power on a spot contract' }),
  };
}

/** The cooling families, in words. */
export function useCoolingLabels(): Record<CoolingDesign, string> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    rdhx: t('cooling-rdhx', { defaultValue: 'Rear-door heat exchangers' }),
    free: t('cooling-free', { defaultValue: 'Indirect free cooling' }),
    dlc: t('cooling-dlc', { defaultValue: 'Direct-to-chip liquid' }),
    adiabatic: t('cooling-adiabatic', { defaultValue: 'Adiabatic, with heat export' }),
    evaporative: t('cooling-evaporative', { defaultValue: 'Evaporative' }),
    chilled: t('cooling-chilled', { defaultValue: 'Chilled water' }),
  };
}
