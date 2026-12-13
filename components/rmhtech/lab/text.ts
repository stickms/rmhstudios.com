/**
 * The lab's words that belong to data: preset titles and notes, population names, firing types and what each source
 * is cited for. Literal `t()` calls only, so the extractor finds every key (literal-keys.test.ts).
 */
import { useTranslation } from 'react-i18next';
import type { PresetId } from '@/lib/adaptive-intelligence/lab/presets';
import type { SourceId } from '@/lib/adaptive-intelligence/lab/sources';
import type { IzhType } from '@/lib/adaptive-intelligence/lab/types';

export interface PresetText {
  title: string;
  stage: string;
  body: string;
  limits: string;
}

export function usePresetText(): Record<PresetId, PresetText> {
  const { t } = useTranslation('c-rmhtech');
  return {
    'nerve-net': {
      title: t('lab.preset.nerve-net.title', { defaultValue: 'A nerve net' }),
      stage: t('lab.preset.nerve-net.stage', { defaultValue: 'Cnidarian, Hydra-like' }),
      body: t('lab.preset.nerve-net.body', {
        defaultValue:
          'Hydra has no brain. Imaging its whole nervous system found separate networks that do not overlap, each firing together. Here, three uncoupled nets of slowly connected cells, each igniting and burning out on its own rhythm.',
      }),
      limits: t('lab.preset.nerve-net.limits', {
        defaultValue: 'Leaves out the body, the gap junctions that couple real nerve nets, and the minutes between real contraction bursts.',
      }),
    },
    worm: {
      title: t('lab.preset.worm.title', { defaultValue: 'A worm’s touch circuit' }),
      stage: t('lab.preset.worm.stage', { defaultValue: 'Bilaterian, C. elegans' }),
      body: t('lab.preset.worm.body', {
        defaultValue:
          'A nerve cord with command cells. Touch the head and AVD and AVA drive the A-type motor neurons, and the worm backs away. Touch the tail and PVC and AVB drive the B-type cells forward. Cell counts are the worm’s own.',
      }),
      limits: t('lab.preset.worm.limits', {
        defaultValue: 'Leaves out the muscles, the gap junctions and the bending wave that runs down the body.',
      }),
    },
    insect: {
      title: t('lab.preset.insect.title', { defaultValue: 'A mushroom body' }),
      stage: t('lab.preset.insect.stage', { defaultValue: 'Insect, fly-like' }),
      body: t('lab.preset.insect.body', {
        defaultValue:
          'Two odours reach 2,000 Kenyon cells, each sampling about seven projection neurons at random. One giant inhibitory cell, APL, pools them all and holds the code sparse, so each odour lights a small, distinct set. The outputs are plastic.',
      }),
      limits: t('lab.preset.insect.limits', {
        defaultValue: 'Leaves out dopamine, which gates learning in the real mushroom body. Timing-based plasticity stands in for it.',
      }),
    },
    hindbrain: {
      title: t('lab.preset.hindbrain.title', { defaultValue: 'A swimming rhythm' }),
      stage: t('lab.preset.hindbrain.stage', { defaultValue: 'Vertebrate hindbrain and cord' }),
      body: t('lab.preset.hindbrain.body', {
        defaultValue:
          'The half-centre. Each side excites itself and sends inhibition across the midline; adaptation ends each burst, and the sides take turns. Steady drive in, alternating left and right out, as in the lamprey’s cord.',
      }),
      limits: t('lab.preset.hindbrain.limits', {
        defaultValue: 'One segment of a chain, with no sensory feedback from the moving body.',
      }),
    },
    tectum: {
      title: t('lab.preset.tectum.title', { defaultValue: 'Turning toward a flash' }),
      stage: t('lab.preset.tectum.stage', { defaultValue: 'Vertebrate midbrain' }),
      body: t('lab.preset.tectum.body', {
        defaultValue:
          'Each tectum maps the opposite half of the visual field. A flash on the left drives the right tectum, which commands a turn to the left, while inhibition across the midline keeps the other side quiet.',
      }),
      limits: t('lab.preset.tectum.limits', {
        defaultValue: 'Two points of space instead of a map, and no layers.',
      }),
    },
    thalamocortical: {
      title: t('lab.preset.thalamocortical.title', { defaultValue: 'A thalamocortical loop' }),
      stage: t('lab.preset.thalamocortical.stage', { defaultValue: 'Vertebrate forebrain' }),
      body: t('lab.preset.thalamocortical.body', {
        defaultValue:
          'Relay cells pass a sensory pulse to cortex; cortex projects back to the relay and to the reticular nucleus, whose inhibition closes the loop. Firing types are Izhikevich’s thalamocortical, low-threshold, regular and fast spiking.',
      }),
      limits: t('lab.preset.thalamocortical.limits', {
        defaultValue: 'One cortical layer instead of six, and no dendrites.',
      }),
    },
    'basal-ganglia': {
      title: t('lab.preset.basal-ganglia.title', { defaultValue: 'Choosing one action' }),
      stage: t('lab.preset.basal-ganglia.stage', { defaultValue: 'Vertebrate basal ganglia' }),
      body: t('lab.preset.basal-ganglia.body', {
        defaultValue:
          'Two plans compete. The output nuclei fire all the time and hold both thalamic channels shut. A plan’s striatum silences its own channel’s output; the subthalamic nucleus excites both outputs. Plan A opens its channel, and plan B waits until A ends.',
      }),
      limits: t('lab.preset.basal-ganglia.limits', {
        defaultValue: 'Two channels instead of many, and no dopamine.',
      }),
    },
    cortex: {
      title: t('lab.preset.cortex.title', { defaultValue: 'A balanced cortex' }),
      stage: t('lab.preset.cortex.stage', { defaultValue: 'Vertebrate cortex' }),
      body: t('lab.preset.cortex.body', {
        defaultValue:
          '20,000 cells and four million synapses. Inhibition is strong enough to cancel excitation on average, so each cell fires irregularly, at a low rate, out of step with the rest. The largest preset.',
      }),
      limits: t('lab.preset.cortex.limits', {
        defaultValue: 'Random wiring, one cell type of each sign, no layers or areas.',
      }),
    },
  };
}

/** Preset population names, keyed `preset.population`. */
export function usePopNames(): Record<string, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    'nerve-net.cb': t('lab.pop.nerve-net.cb', { defaultValue: 'Contraction burst net' }),
    'nerve-net.rp1': t('lab.pop.nerve-net.rp1', { defaultValue: 'Rhythmic potential net 1' }),
    'nerve-net.rp2': t('lab.pop.nerve-net.rp2', { defaultValue: 'Rhythmic potential net 2' }),
    'worm.alm': t('lab.pop.worm.alm', { defaultValue: 'Head touch (ALM, AVM)' }),
    'worm.plm': t('lab.pop.worm.plm', { defaultValue: 'Tail touch (PLM)' }),
    'worm.avd': t('lab.pop.worm.avd', { defaultValue: 'AVD' }),
    'worm.ava': t('lab.pop.worm.ava', { defaultValue: 'AVA (backward)' }),
    'worm.pvc': t('lab.pop.worm.pvc', { defaultValue: 'PVC' }),
    'worm.avb': t('lab.pop.worm.avb', { defaultValue: 'AVB (forward)' }),
    'worm.mna': t('lab.pop.worm.mna', { defaultValue: 'A-type motor (VA, DA)' }),
    'worm.mnb': t('lab.pop.worm.mnb', { defaultValue: 'B-type motor (VB, DB)' }),
    'worm.mnd': t('lab.pop.worm.mnd', { defaultValue: 'D-type motor (DD, VD)' }),
    'insect.pna': t('lab.pop.insect.pna', { defaultValue: 'Projection neurons, odour A' }),
    'insect.pnb': t('lab.pop.insect.pnb', { defaultValue: 'Projection neurons, odour B' }),
    'insect.kc': t('lab.pop.insect.kc', { defaultValue: 'Kenyon cells' }),
    'insect.apl': t('lab.pop.insect.apl', { defaultValue: 'APL' }),
    'insect.mbon': t('lab.pop.insect.mbon', { defaultValue: 'Output neurons (MBONs)' }),
    'hindbrain.drive': t('lab.pop.hindbrain.drive', { defaultValue: 'Brainstem drive' }),
    'hindbrain.el': t('lab.pop.hindbrain.el', { defaultValue: 'Excitatory, left' }),
    'hindbrain.er': t('lab.pop.hindbrain.er', { defaultValue: 'Excitatory, right' }),
    'hindbrain.il': t('lab.pop.hindbrain.il', { defaultValue: 'Crossing inhibitory, left' }),
    'hindbrain.ir': t('lab.pop.hindbrain.ir', { defaultValue: 'Crossing inhibitory, right' }),
    'hindbrain.ml': t('lab.pop.hindbrain.ml', { defaultValue: 'Motor neurons, left' }),
    'hindbrain.mr': t('lab.pop.hindbrain.mr', { defaultValue: 'Motor neurons, right' }),
    'tectum.rl': t('lab.pop.tectum.rl', { defaultValue: 'Retina, left field' }),
    'tectum.rr': t('lab.pop.tectum.rr', { defaultValue: 'Retina, right field' }),
    'tectum.tr': t('lab.pop.tectum.tr', { defaultValue: 'Right tectum' }),
    'tectum.tl': t('lab.pop.tectum.tl', { defaultValue: 'Left tectum' }),
    'tectum.itr': t('lab.pop.tectum.itr', { defaultValue: 'Inhibition, right' }),
    'tectum.itl': t('lab.pop.tectum.itl', { defaultValue: 'Inhibition, left' }),
    'tectum.turnl': t('lab.pop.tectum.turnl', { defaultValue: 'Turn left' }),
    'tectum.turnr': t('lab.pop.tectum.turnr', { defaultValue: 'Turn right' }),
    'thalamocortical.in': t('lab.pop.thalamocortical.in', { defaultValue: 'Sensory input' }),
    'thalamocortical.tc': t('lab.pop.thalamocortical.tc', { defaultValue: 'Thalamic relay' }),
    'thalamocortical.trn': t('lab.pop.thalamocortical.trn', { defaultValue: 'Reticular nucleus' }),
    'thalamocortical.ce': t('lab.pop.thalamocortical.ce', { defaultValue: 'Cortex, excitatory' }),
    'thalamocortical.ci': t('lab.pop.thalamocortical.ci', { defaultValue: 'Cortex, inhibitory' }),
    'basal-ganglia.ca': t('lab.pop.basal-ganglia.ca', { defaultValue: 'Cortex, plan A' }),
    'basal-ganglia.cb': t('lab.pop.basal-ganglia.cb', { defaultValue: 'Cortex, plan B' }),
    'basal-ganglia.sa': t('lab.pop.basal-ganglia.sa', { defaultValue: 'Striatum A' }),
    'basal-ganglia.sb': t('lab.pop.basal-ganglia.sb', { defaultValue: 'Striatum B' }),
    'basal-ganglia.stn': t('lab.pop.basal-ganglia.stn', { defaultValue: 'Subthalamic nucleus' }),
    'basal-ganglia.gpe': t('lab.pop.basal-ganglia.gpe', { defaultValue: 'GPe' }),
    'basal-ganglia.ga': t('lab.pop.basal-ganglia.ga', { defaultValue: 'GPi/SNr A' }),
    'basal-ganglia.gb': t('lab.pop.basal-ganglia.gb', { defaultValue: 'GPi/SNr B' }),
    'basal-ganglia.tha': t('lab.pop.basal-ganglia.tha', { defaultValue: 'Thalamus A' }),
    'basal-ganglia.thb': t('lab.pop.basal-ganglia.thb', { defaultValue: 'Thalamus B' }),
    'cortex.e': t('lab.pop.cortex.e', { defaultValue: 'Excitatory' }),
    'cortex.i': t('lab.pop.cortex.i', { defaultValue: 'Inhibitory' }),
    'starter.e': t('lab.pop.starter.e', { defaultValue: 'Excitatory' }),
    'starter.i': t('lab.pop.starter.i', { defaultValue: 'Inhibitory' }),
  };
}

export function useIzhNames(): Record<IzhType, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    rs: t('lab.izh.rs', { defaultValue: 'Regular spiking' }),
    ib: t('lab.izh.ib', { defaultValue: 'Intrinsically bursting' }),
    ch: t('lab.izh.ch', { defaultValue: 'Chattering' }),
    fs: t('lab.izh.fs', { defaultValue: 'Fast spiking' }),
    lts: t('lab.izh.lts', { defaultValue: 'Low-threshold spiking' }),
    tc: t('lab.izh.tc', { defaultValue: 'Thalamocortical' }),
    rz: t('lab.izh.rz', { defaultValue: 'Resonator' }),
  };
}

/** What each source is cited for, one short line. */
export function useSourceNotes(): Record<SourceId, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    'gerstner-2014': t('lab.src.gerstner-2014', { defaultValue: 'The leaky integrate-and-fire cell and the noise models' }),
    'izhikevich-2003': t('lab.src.izhikevich-2003', { defaultValue: 'The two-variable cell and its named firing types' }),
    'izhikevich-2004': t('lab.src.izhikevich-2004', { defaultValue: 'Which firing types the presets give each population' }),
    'brunel-2000': t('lab.src.brunel-2000', { defaultValue: 'The balanced cortex and the starting network' }),
    'van-vreeswijk-1996': t('lab.src.van-vreeswijk-1996', { defaultValue: 'Why balanced networks fire irregularly' }),
    'faisal-2008': t('lab.src.faisal-2008', { defaultValue: 'Membrane noise, synaptic failure and timing jitter' }),
    'bi-poo-1998': t('lab.src.bi-poo-1998', { defaultValue: 'The timing window measured at real synapses' }),
    'song-2000': t('lab.src.song-2000', { defaultValue: 'The pair-based plasticity rule, with traces' }),
    'dupre-yuste-2017': t('lab.src.dupre-yuste-2017', { defaultValue: 'Separate networks in Hydra, behind the nerve net preset' }),
    'bosch-2017': t('lab.src.bosch-2017', { defaultValue: 'Cnidarian nervous systems and what they tell us' }),
    'satterlie-2011': t('lab.src.satterlie-2011', { defaultValue: 'How centralised a cnidarian net can be' }),
    'arendt-2016': t('lab.src.arendt-2016', { defaultValue: 'From nerve net to nerve cord and brain' }),
    'chalfie-1985': t('lab.src.chalfie-1985', { defaultValue: 'The touch circuit behind the worm preset' }),
    'white-1986': t('lab.src.white-1986', { defaultValue: 'The worm’s wiring and its cell counts' }),
    'goodman-1998': t('lab.src.goodman-1998', { defaultValue: 'Why the worm preset uses graded rate units' }),
    'wen-2012': t('lab.src.wen-2012', { defaultValue: 'The bending wave the worm preset leaves out' }),
    'heisenberg-2003': t('lab.src.heisenberg-2003', { defaultValue: 'The mushroom body as a site of learning' }),
    'caron-2013': t('lab.src.caron-2013', { defaultValue: 'Random wiring from projection neurons to Kenyon cells' }),
    'lin-2014': t('lab.src.lin-2014', { defaultValue: 'APL’s inhibition and the sparse odour code' }),
    'aso-2014': t('lab.src.aso-2014', { defaultValue: 'The mushroom body’s output neurons' }),
    'brown-1911': t('lab.src.brown-1911', { defaultValue: 'The half-centre idea' }),
    'grillner-2003': t('lab.src.grillner-2003', { defaultValue: 'The swimming rhythm preset, after the lamprey' }),
    'marder-bucher-2001': t('lab.src.marder-bucher-2001', { defaultValue: 'Central pattern generators in general' }),
    'kiehn-2016': t('lab.src.kiehn-2016', { defaultValue: 'Crossing inhibition in the spinal cord' }),
    'isa-2021': t('lab.src.isa-2021', { defaultValue: 'Orienting to one side, behind the tectum preset' }),
    'striedter-2006': t('lab.src.striedter-2006', { defaultValue: 'How brains change across vertebrates' }),
    'izhikevich-edelman-2008': t('lab.src.izhikevich-edelman-2008', { defaultValue: 'The thalamocortical preset' }),
    'redgrave-1999': t('lab.src.redgrave-1999', { defaultValue: 'The basal ganglia as a selection device' }),
    'gurney-2001': t('lab.src.gurney-2001', { defaultValue: 'Competing channels, behind the basal ganglia preset' }),
    'grillner-robertson-2016': t('lab.src.grillner-robertson-2016', { defaultValue: 'The basal ganglia across vertebrates' }),
    'stanley-2002': t('lab.src.stanley-2002', { defaultValue: 'Growing networks by splitting connections' }),
    'ohno-1970': t('lab.src.ohno-1970', { defaultValue: 'Duplication as a source of new parts' }),
    'sims-1994': t('lab.src.sims-1994', { defaultValue: 'Bodies and brains evolved together in simulation' }),
  };
}
