/**
 * The editor's keyboard, as a pure map from a key press to an action (null when the key is not ours, so
 * the browser keeps it). The score always reads left to right, so ArrowLeft is always "earlier".
 *
 * Letters A to G write a note; 1 to 7 set the length (1 the shortest, 7 a whole note, as notation editors
 * do); R a rest; T a tie; "." a dot; "#" or "+" a sharp and "-" a flat for the next note; Backspace or
 * Delete removes; ArrowUp and ArrowDown move the selected note a semitone (with Shift, an octave);
 * PageUp and PageDown change the octave new notes land in; "M" adds a measure; Ctrl or Cmd Z, Shift Z and Y
 * undo and redo.
 */
import { DURATION_KEYS, type EditorAction } from './editor';
import type { Pitch } from './editor';

export interface KeyPress {
  key: string;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
}

export function keyToAction(e: KeyPress): EditorAction | null {
  if (e.altKey) return null;
  if (e.ctrlKey || e.metaKey) {
    const k = e.key.toLowerCase();
    if (k === 'z') return { type: e.shiftKey ? 'redo' : 'undo' };
    if (k === 'y') return { type: 'redo' };
    return null;
  }
  const k = e.key;
  if (/^[a-gA-G]$/.test(k)) return { type: 'insertNote', letter: k.toUpperCase() as Pitch['letter'] };
  const dur = DURATION_KEYS[k];
  if (dur) return { type: 'setDuration', dur };
  switch (k) {
    case 'r':
    case 'R':
      return { type: 'insertRest' };
    case 't':
    case 'T':
      return { type: 'toggleTie' };
    case '.':
      return { type: 'toggleDot' };
    case '#':
    case '+':
      return { type: 'setAccidental', alter: 1 };
    case '-':
      return { type: 'setAccidental', alter: -1 };
    case 'Backspace':
    case 'Delete':
      return { type: 'deleteEvent' };
    case 'ArrowLeft':
      return { type: 'moveCursor', delta: -1 };
    case 'ArrowRight':
      return { type: 'moveCursor', delta: 1 };
    case 'ArrowUp':
      return { type: 'shiftPitch', semitones: e.shiftKey ? 12 : 1 };
    case 'ArrowDown':
      return { type: 'shiftPitch', semitones: e.shiftKey ? -12 : -1 };
    case 'PageUp':
      return { type: 'shiftOctave', by: 1 };
    case 'PageDown':
      return { type: 'shiftOctave', by: -1 };
    case 'm':
    case 'M':
      return { type: 'addMeasure' };
    default:
      return null;
  }
}
