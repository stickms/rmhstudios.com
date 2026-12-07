import { useTranslation } from 'react-i18next';
import type { Rung } from '@/lib/adaptive-intelligence/compute';

/** Names and one-paragraph status of each rung of the scale ladder (shared by the home page and the compute flythrough). */
export function useRungText() {
  const { t } = useTranslation('c-rmhtech');
  const text: Record<Rung['id'], { name: string; today: string; source: string }> = {
    neuron: {
      name: t('home.rung.neuron.name', { defaultValue: 'One neuron' }),
      today: t('home.rung.neuron.today', {
        defaultValue:
          'Routine since Hodgkin and Huxley. A single conductance-based cell runs far faster than real time on a laptop; the open question is the parameters, not the speed.',
      }),
      source: 'Hodgkin & Huxley 1952',
    },
    brunel: {
      name: t('home.rung.brunel.name', { defaultValue: 'A Brunel network' }),
      today: t('home.rung.brunel.today', {
        defaultValue:
          '12,500 leaky integrate-and-fire neurons, 10,000 excitatory and 2,500 inhibitory, each with 1,250 inputs. A textbook network, and the first regime-classification test the Emulator runs.',
      }),
      source: 'Brunel 2000',
    },
    microcircuit: {
      name: t('home.rung.microcircuit.name', { defaultValue: 'A cortical microcircuit' }),
      today: t('home.rung.microcircuit.today', {
        defaultValue:
          '77,169 neurons and about 0.3 billion synapses: one square millimetre of cortex in eight populations. Full-scale runs are feasible on a cluster and are used to benchmark simulators.',
      }),
      source: 'Potjans & Diesmann 2014',
    },
    worm: {
      name: t('home.rung.worm.name', { defaultValue: 'C. elegans' }),
      today: t('home.rung.worm.today', {
        defaultValue:
          '302 neurons, wired and counted. The graph is small enough to simulate on a phone; what is missing is not the wiring but the strengths, signs and timescales of the connections.',
      }),
      source: 'White et al. 1986',
    },
    fly: {
      name: t('home.rung.fly.name', { defaultValue: 'A fly brain' }),
      today: t('home.rung.fly.today', {
        defaultValue:
          'The FlyWire reconstruction gives the wiring of an adult fly brain, about 139,000 neurons and more than 50 million synapses. Simulating the whole graph is within reach of one cluster; knowing what each connection does is not.',
      }),
      source: 'Dorkenwald et al. 2024',
    },
    mouse: {
      name: t('home.rung.mouse.name', { defaultValue: 'A mouse brain' }),
      today: t('home.rung.mouse.today', {
        defaultValue:
          'Tens of millions of neurons, order of magnitude. No complete mouse connectome exists yet, so a simulation at this scale would be of statistics, not of a particular animal.',
      }),
      source: '',
    },
    human: {
      name: t('home.rung.human.name', { defaultValue: 'A human brain' }),
      today: t('home.rung.human.today', {
        defaultValue:
          'About 86 billion neurons. Whole-brain emulation of a human has not been achieved and nobody has a wiring diagram to emulate. The number below is what a simple point-neuron model would cost, and a lower bound on anything real.',
      }),
      source: 'Azevedo et al. 2009',
    },
  };
  return text;
}
