/**
 * The room's slot in the Research layout (Layout.tsx): the element the scene's canvas mounts in, behind every sheet,
 * and the context that says where the current sheet is. The layout writes the phase on `.rr[data-room-phase]`;
 * room.css hides fixed layers and the dock whenever the phase is not `held`. Until the room is mounted here the
 * phase is always `held`, which is also what the server sends: the page is a sheet in flow on the room's ground.
 */
import { createContext, useContext } from 'react';

/** Where the sheet is: on the wall (`room`), on its way, or held in front of the reader. */
export type RoomPhase = 'room' | 'leaving' | 'turning' | 'arriving' | 'held';

export interface RoomState {
  phase: RoomPhase;
}

export const RoomContext = createContext<RoomState>({ phase: 'held' });

export function useRoom(): RoomState {
  return useContext(RoomContext);
}

/** The positioned, empty element the room draws in. It takes no pointer and no room in the layout. */
export function RoomHost() {
  return <div className="room-host" aria-hidden="true" data-rr-noprint="" />;
}
