/** Dispatches a `/deeplink/$page` address to the body of a page that has not been redesigned yet. */
import type { DeeplinkPage } from '@/lib/deeplink/site';
import { EthicsPage } from './EthicsPage';
import { InstrumentPage } from './InstrumentPage';
import { MethodsPage } from './MethodsPage';
import { OpenProblemsPage } from './OpenProblemsPage';

export function DeeplinkPageView({ page }: { page: DeeplinkPage }) {
  switch (page) {
    case 'instrument':
      return <InstrumentPage />;
    case 'methods':
      return <MethodsPage />;
    case 'open-problems':
      return <OpenProblemsPage />;
    case 'ethics':
      return <EthicsPage />;
    // The atlas, capabilities, co-scientist, glossary, bibliography and charter are redesigned: each has its own route file and never reaches this switch.
    default:
      return null;
  }
}
