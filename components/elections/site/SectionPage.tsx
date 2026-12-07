/**
 * /elections/<section> — the microsite's sub-pages, one template per section (each its own file, palette and display
 * face). Each reads the one live store from the layout (`useElectionsLive`), so none polls on its own for the snapshot.
 *
 * URL state stays shareable: `?state=` is the map's open state, `?race=` the explorer's pinned race (an id, or the
 * short key prediction markets link), `?p=` a painted map, `?league=` a league invite.
 */
import type { ElectionSection } from '@/lib/elections/site';
import { MethodologyPage } from './MethodologyPage';
import { MapPage } from './MapPage';
import { RacesPage } from './RacesPage';
import { CalendarPage } from './CalendarPage';
import { BallotPage } from './BallotPage';
import { ForecastPage } from './ForecastPage';
import { LeaguesPage } from './LeaguesPage';
import { NewswirePage } from './NewswirePage';
import { WatchPage } from './WatchPage';

export function SectionPage({ section }: { section: ElectionSection }) {
  switch (section) {
    case 'map':
      return <MapPage />;
    case 'races':
      return <RacesPage />;
    case 'ballot':
      return <BallotPage />;
    case 'forecast':
      return <ForecastPage />;
    case 'leagues':
      return <LeaguesPage />;
    case 'calendar':
      return <CalendarPage />;
    case 'newswire':
      return <NewswirePage />;
    case 'watch':
      return <WatchPage />;
    case 'methodology':
      return <MethodologyPage />;
  }
}
