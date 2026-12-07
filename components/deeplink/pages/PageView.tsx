/** Dispatches a `/deeplink/$page` address to the body of a page that has not been redesigned yet. */
import type { DeeplinkPage } from '@/lib/deeplink/site';
import type { DriftResult } from '../math/kalman';
import { CapabilitiesIndex } from './CapabilityPage';
import { CoScientistPage } from './CoScientistPage';
import { EthicsPage } from './EthicsPage';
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
    case 'open-problems':
      return <OpenProblemsPage />;
    case 'ethics':
      return <EthicsPage />;
    // Glossary, bibliography and charter are redesigned: each has its own route file and never reaches this switch.
    default:
      return null;
  }
}
