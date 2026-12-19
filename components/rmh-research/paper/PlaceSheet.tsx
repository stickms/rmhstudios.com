/**
 * A place of the silo as a document: the list the wall shows, drawn once from the same `Place` the room hangs.
 *
 * Every page that is a list on the wall (Fields, Researchers, the papers of a search, a library) renders this with the
 * `Place` its builder made from its data. Rendering it publishes the place to the room (`usePublishPlace`,
 * silo/RoomHost.tsx), so the wall and this document are one list read two ways and cannot drift:
 *
 *  - one link per sheet, in the order the sheets hang (`placeSlot`): the choices (sorts, filters) first, as the links
 *    they are, with `aria-current` on the one in force, then the content; after them the way back and the neighbours
 *    (`prev`, `next`, which the wall hangs as sheets of the place and the ring finds there);
 *  - a place that is loading shows its blanks as a loading line; a failed or empty place is its one sentence, and the
 *    failed one asks again;
 *  - `extra` is what only the document has (a census table, a pager, a picker). It is not rendered while the room runs
 *    (`mode === 'scene'`), so Tab walks exactly what hangs on the wall.
 *
 * With the room running the document is out of sight (silo.css, `[data-rr-place]`) and stays in the accessibility
 * tree and the tab order. Focus on a link turns the room to its sheet; Enter follows it. The room itself takes the
 * arrow keys, PageUp and PageDown (silo/TypeAnywhere.tsx).
 *
 * Cost here: no frame loop and no request; one JSON string of the place for the publish check.
 */
import type { FocusEvent, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { SheetLink, Face } from '../silo/SheetLink';
import { usePublishPlace, useRoom } from '../silo/RoomHost';
import type { Place, PlaceSheet as Sheet } from '../silo/silo-types';
import { Empty, Failed, Loading, Rows } from './lists';
import { Part, SheetBody, SheetRecord } from './Sheet';

export interface PlaceSheetProps {
  place: Place;
  /** The placard's kind word; a list called what it is leaves it out. Defaults to the title. */
  kind?: string;
  /** The label of the list in the margin column. Defaults to the title. */
  listLabel?: string;
  /** Only in the flat document: not rendered while the room runs. */
  extra?: ReactNode;
  /** The failed place's one sheet asks again. */
  retry?: () => void;
}

const sentence = (place: Place): string => place.sheets[0]?.record.title ?? '';

export default function PlaceSheet({ place, kind, listLabel, extra, retry }: PlaceSheetProps) {
  const { t } = useTranslation('c-rmh-research');
  const room = useRoom();
  usePublishPlace(place, retry);
  const scene = room.mode === 'scene';
  const faceOn = (sheet: Sheet) => (e: FocusEvent<HTMLElement>) => {
    if (scene && e.currentTarget.matches(':focus-visible')) room.api?.face({ kind: 'sheet', id: sheet.record.id });
  };
  const blur = () => room.api?.blur?.();
  // Previous and Next hang as sheets of the place (silo/Room.tsx `withPager`): the ring goes on theirs
  const pagerOn = (id: 'prev' | 'next') => (e: FocusEvent<HTMLElement>) => {
    // (a neighbour in the ring of places is not a sheet of this list: the room finds no sheet and turns nowhere)
    if (scene && e.currentTarget.matches(':focus-visible')) room.api?.face({ kind: 'sheet', id: `pager:${id}` });
  };
  const intend = (sheet: Sheet) => () => room.api?.intend({ kind: 'sheet', id: sheet.record.id });
  const label = listLabel ?? place.title;
  const settled = place.state === 'ready';

  const list = settled ? (
    <Rows className="pp-home-list" label={label}>
      {place.sheets.map((sheet) => (
        <li key={sheet.record.id} className="pp-home-sheet" data-role={sheet.role} data-current={sheet.current ? '' : undefined}>
          <SheetLink
            target={sheet.target}
            className="pp-home-face"
            aria-current={sheet.current ? 'true' : undefined}
            onFocus={faceOn(sheet)}
            onBlur={blur}
            onClick={intend(sheet)}
          >
            <Face record={sheet.record} />
          </SheetLink>
        </li>
      ))}
    </Rows>
  ) : place.state === 'loading' ? (
    <Loading />
  ) : place.state === 'failed' ? (
    <Failed onRetry={retry}>{sentence(place)}</Failed>
  ) : (
    <Empty>{sentence(place)}</Empty>
  );

  const way = place.back.slice(0, 3);
  return (
    <SheetBody className="pp-place">
      <SheetRecord kind={kind ?? place.title} title={place.title} typed={place.line || undefined} />
      <Part label={label}>{list}</Part>
      {way.length || place.prev || place.next ? (
        <nav className="pp-part pp-home-sec pp-place-way" aria-label={t('pp-pl-way', { defaultValue: 'Neighbouring places' })}>
          <div className="pp-part-body">
            <Rows className="pp-home-list">
              {way.map((b, i) => (
                <li key={`back:${b.href}`} className="pp-home-sheet">
                  <SheetLink
                    target={{ kind: 'href', href: b.href }}
                    className="pp-home-face"
                    onFocus={(e) => {
                      if (scene && e.currentTarget.matches(':focus-visible')) room.api?.face({ kind: 'back', index: i });
                    }}
                    onBlur={blur}
                  >
                    <bdi dir="auto" className="pp-home-title">
                      {b.title}
                    </bdi>
                  </SheetLink>
                </li>
              ))}
              {place.prev ? (
                <li className="pp-home-sheet">
                  <SheetLink target={{ kind: 'href', href: place.prev.href }} className="pp-home-face" onFocus={pagerOn('prev')} onBlur={blur} onClick={() => room.api?.intend({ kind: 'sheet', id: 'pager:prev' })}>
                    <span className="pp-home-typed">
                      <span className="pp-home-kind">{t('pp-previous', { defaultValue: 'Previous' })}</span>
                    </span>
                    <bdi dir="auto" className="pp-home-title">
                      {place.prev.title}
                    </bdi>
                  </SheetLink>
                </li>
              ) : null}
              {place.next ? (
                <li className="pp-home-sheet">
                  <SheetLink target={{ kind: 'href', href: place.next.href }} className="pp-home-face" onFocus={pagerOn('next')} onBlur={blur} onClick={() => room.api?.intend({ kind: 'sheet', id: 'pager:next' })}>
                    <span className="pp-home-typed">
                      <span className="pp-home-kind">{t('pp-next', { defaultValue: 'Next' })}</span>
                    </span>
                    <bdi dir="auto" className="pp-home-title">
                      {place.next.title}
                    </bdi>
                  </SheetLink>
                </li>
              ) : null}
            </Rows>
          </div>
        </nav>
      ) : null}
      {scene ? null : extra}
    </SheetBody>
  );
}
