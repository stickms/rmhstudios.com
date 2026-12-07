/** Dispatches a `/deeplink/$page` address to its page body. */
import type { DeeplinkPage } from '@/lib/deeplink/site';
import type { DriftResult } from '../math/kalman';
import { BibliographyPage } from './BibliographyPage';
import { CapabilitiesIndex } from './CapabilityPage';
import { CharterPage } from './CharterPage';
import { CoScientistPage } from './CoScientistPage';
import { EthicsPage } from './EthicsPage';
import { GlossaryPage } from './GlossaryPage';
import { InstrumentPage } from './InstrumentPage';
import { MethodsPage } from './MethodsPage';
import { OpenProblemsPage } from './OpenProblemsPage';
import { AtlasIndex } from './RegionPage';

export function DeeplinkPageView({ page, drift }: { page: DeeplinkPage; drift: DriftResult | null }) {
  switch (page) {
    case 'co-scientist':
      return drift ? <CoScientistPage drift={drift} /> : null;
    case 'capabilities':
      return <CapabilitiesIndex />;
    case 'instrument':
      return <InstrumentPage />;
    case 'methods':
      return <MethodsPage />;
    case 'atlas':
      return <AtlasIndex />;
    case 'glossary':
      return <GlossaryPage />;
    case 'bibliography':
      return <BibliographyPage />;
    case 'open-problems':
      return <OpenProblemsPage />;
    case 'ethics':
      return <EthicsPage />;
    case 'charter':
      return <CharterPage />;
  }
}
