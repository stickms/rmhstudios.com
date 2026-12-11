/**
 * The words of the navigation: one label for every page and section the nav data lists (`lib/deeplink/nav.ts`). Page
 * labels reuse the keys the pages and the walk already carry; every `t()` call is literal so the extractor files them.
 */
import { useTranslation } from 'react-i18next';
import type { NavPath, NavSectionId } from '@/lib/deeplink/nav';

export interface NavLabels {
  page: (to: NavPath) => string;
  section: (id: NavSectionId) => string;
}

export function useNavLabels(): NavLabels {
  const { t } = useTranslation('c-deeplink');
  const pages: Record<string, string> = {
    '/deeplink': t('nav.home-index', { defaultValue: 'Front page' }),
    '/deeplink/overview': t('clinic.link-overview', { defaultValue: 'Overview' }),
    '/deeplink/co-scientist': t('nav.co-scientist', { defaultValue: 'The co-scientist' }),
    '/deeplink/capabilities': t('nav.capabilities', { defaultValue: 'Capabilities' }),
    '/deeplink/instrument': t('nav.instrument', { defaultValue: 'Instrument' }),
    '/deeplink/methods': t('nav.methods', { defaultValue: 'Methods' }),
    '/deeplink/atlas': t('nav.atlas', { defaultValue: 'Atlas' }),
    '/deeplink/glossary': t('nav.glossary', { defaultValue: 'Glossary' }),
    '/deeplink/bibliography': t('nav.bibliography', { defaultValue: 'Bibliography' }),
    '/deeplink/open-problems': t('nav.open-problems', { defaultValue: 'Open problems' }),
    '/deeplink/ethics': t('nav.ethics', { defaultValue: 'Ethics and neuro-rights' }),
    '/deeplink/charter': t('nav.charter', { defaultValue: 'Charter' }),
    '/deeplink/capabilities/decoder-design': t('cap.decoder-design.name', { defaultValue: 'Decoder design' }),
    '/deeplink/capabilities/calibration-drift': t('cap.calibration-drift.name', { defaultValue: 'Calibration and drift' }),
    '/deeplink/capabilities/closed-loop-simulation': t('cap.closed-loop-simulation.name', { defaultValue: 'Closed-loop simulation' }),
    '/deeplink/capabilities/signal-quality': t('cap.signal-quality.name', { defaultValue: 'Signal-quality audit' }),
    '/deeplink/capabilities/dataset-audit': t('cap.dataset-audit.name', { defaultValue: 'Dataset and metric audit' }),
    '/deeplink/capabilities/write-up': t('cap.write-up.name', { defaultValue: 'Experiment write-up' }),
    '/deeplink/atlas/prefrontal': t('region.prefrontal.name', { defaultValue: 'Prefrontal cortex' }),
    '/deeplink/atlas/motor': t('region.motor.name', { defaultValue: 'Motor cortex' }),
    '/deeplink/atlas/somatosensory': t('region.somatosensory.name', { defaultValue: 'Somatosensory cortex' }),
    '/deeplink/atlas/visual': t('region.visual.name', { defaultValue: 'Visual cortex' }),
    '/deeplink/atlas/temporal': t('region.temporal.name', { defaultValue: 'Temporal lobe' }),
    '/deeplink/atlas/hippocampus': t('region.hippocampus.name', { defaultValue: 'Hippocampal system' }),
    '/deeplink/atlas/thalamus': t('region.thalamus.name', { defaultValue: 'Thalamus' }),
    '/deeplink/atlas/cerebellum': t('region.cerebellum.name', { defaultValue: 'Cerebellum' }),
  };
  const sections: Record<NavSectionId, string> = {
    'co-scientist': pages['/deeplink/co-scientist']!,
    capabilities: pages['/deeplink/capabilities']!,
    instrument: pages['/deeplink/instrument']!,
    atlas: pages['/deeplink/atlas']!,
    research: t('nav.section-research', { defaultValue: 'Research' }),
    about: t('nav.section-about', { defaultValue: 'About' }),
  };
  return { page: (to) => pages[to] ?? to, section: (id) => sections[id] };
}
