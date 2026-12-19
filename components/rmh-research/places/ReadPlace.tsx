/**
 * /rmh-research/read: papers that can be read here, as a place on the silo wall, and the reader for a PDF the reader
 * has (`?own=1`, a leaf). The place is the pulse's open-access papers, each opening in the site's reader, and one sheet
 * that opens a file from the device. `readPlace` (read-place.ts) makes the `Place` and `PlaceSheet` draws it as the
 * document and publishes it to the room.
 *
 * What only the document has: the sentence that the index did not answer, with the way to ask again. The sheet that
 * opens a file stays when it fails, since a local file needs no index.
 */
import { getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { useFieldNames } from '../labels';
import { Failed } from '../paper/lists';
import PlaceSheet from '../paper/PlaceSheet';
import { Part } from '../paper/Sheet';
import LocalReaderPage from '../reader/LocalReaderPage';
import { isReaderAddress } from '../silo/silo-data';
import { readPlace, type ReadFeed } from './read-place';

const route = getRouteApi('/rmh-research/read/');

function FreeToRead() {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const pulse = useQuery(pulseQueryOptions());
  const feed: ReadFeed = pulse.isPending
    ? { status: 'loading' }
    : {
        status: 'ready',
        // 'top' is a pulse that could not be fetched: its list is empty
        papers: pulse.data && pulse.data.mode !== 'top' ? pulse.data.results.filter((w) => w.locations.readable && isReaderAddress(w.id)) : [],
      };
  const place = readPlace(feed, {
    title: t('pp-nav-reader', { defaultValue: 'Free to read' }),
    line: t('pp-silo-line-reader', { defaultValue: 'Papers you can read here' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    reports: t('pp-nav-reports', { defaultValue: 'Reports' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
    own: t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' }),
    ownNote: t('rr-rd-local-private', { defaultValue: 'Read in your browser. The file has not left this device.' }),
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    etAl: t('rr-et-al', { defaultValue: 'et al.' }),
    field: (id) => names.field(id),
  });
  return (
    <PlaceSheet
      place={place}
      listLabel={t('pp-nav-reader', { defaultValue: 'Free to read' })}
      extra={
        pulse.isError || (pulse.data && pulse.data.mode === 'top') ? (
          <Part label={t('pp-lib-papers', { defaultValue: 'Papers' })}>
            <Failed onRetry={() => void pulse.refetch()}>{t('pp-fu-failed', { defaultValue: 'The index did not answer.' })}</Failed>
          </Part>
        ) : null
      }
    />
  );
}

export default function ReadPlace() {
  const { own } = route.useSearch();
  return own ? <LocalReaderPage /> : <FreeToRead />;
}
