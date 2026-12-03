/**
 * useScoreEditor — the editor's state: `lib/rmhmusic/score/editor.ts` (the pure rules) in a reducer.
 * Returns the score, the cursor, the input choices and what the toolbar needs to enable or disable.
 */
import { useMemo, useReducer } from 'react';
import {
  flaggedMeasures,
  initialState,
  reduce,
  type EditorAction,
  type EditorState,
} from '@/lib/rmhmusic/score/editor';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';

export interface ScoreEditor {
  state: EditorState;
  doc: ScoreDoc;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** Measures that do not add up to the meter, for the status line. */
  flagged: number[];
  dispatch: (action: EditorAction) => void;
}

export function useScoreEditor(initial: ScoreDoc): ScoreEditor {
  const [state, dispatch] = useReducer(reduce, initial, initialState);
  const flagged = useMemo(() => flaggedMeasures(state.doc), [state.doc]);
  return {
    state,
    doc: state.doc,
    dirty: state.doc !== state.saved,
    canUndo: state.past.length > 0,
    canRedo: state.future.length > 0,
    flagged,
    dispatch,
  };
}
