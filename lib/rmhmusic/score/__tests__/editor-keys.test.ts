import { describe, expect, it } from 'vitest';
import { keyToAction, type KeyPress } from '../editor-keys';

const key = (k: string, over: Partial<KeyPress> = {}): KeyPress => ({
  key: k,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  ...over,
});

describe('keyToAction', () => {
  it('writes a note for A to G, either case', () => {
    expect(keyToAction(key('c'))).toEqual({ type: 'insertNote', letter: 'C' });
    expect(keyToAction(key('G'))).toEqual({ type: 'insertNote', letter: 'G' });
  });

  it('sets the length with 1 to 7, the shortest on 1', () => {
    expect(keyToAction(key('1'))).toEqual({ type: 'setDuration', dur: '64' });
    expect(keyToAction(key('5'))).toEqual({ type: 'setDuration', dur: 'q' });
    expect(keyToAction(key('7'))).toEqual({ type: 'setDuration', dur: 'w' });
    expect(keyToAction(key('8'))).toBeNull();
  });

  it('maps the writing keys', () => {
    expect(keyToAction(key('r'))).toEqual({ type: 'insertRest' });
    expect(keyToAction(key('t'))).toEqual({ type: 'toggleTie' });
    expect(keyToAction(key('.'))).toEqual({ type: 'toggleDot' });
    expect(keyToAction(key('#'))).toEqual({ type: 'setAccidental', alter: 1 });
    expect(keyToAction(key('-'))).toEqual({ type: 'setAccidental', alter: -1 });
    expect(keyToAction(key('m'))).toEqual({ type: 'addMeasure' });
    expect(keyToAction(key('Backspace'))).toEqual({ type: 'deleteEvent' });
  });

  it('moves the cursor and the pitch with the arrows, an octave with Shift', () => {
    expect(keyToAction(key('ArrowLeft'))).toEqual({ type: 'moveCursor', delta: -1 });
    expect(keyToAction(key('ArrowRight'))).toEqual({ type: 'moveCursor', delta: 1 });
    expect(keyToAction(key('ArrowUp'))).toEqual({ type: 'shiftPitch', semitones: 1 });
    expect(keyToAction(key('ArrowDown', { shiftKey: true }))).toEqual({ type: 'shiftPitch', semitones: -12 });
    expect(keyToAction(key('PageUp'))).toEqual({ type: 'shiftOctave', by: 1 });
  });

  it('undoes and redoes with Ctrl or Cmd', () => {
    expect(keyToAction(key('z', { ctrlKey: true }))).toEqual({ type: 'undo' });
    expect(keyToAction(key('z', { metaKey: true, shiftKey: true }))).toEqual({ type: 'redo' });
    expect(keyToAction(key('y', { ctrlKey: true }))).toEqual({ type: 'redo' });
  });

  it('leaves every other chord and Alt key to the browser', () => {
    expect(keyToAction(key('c', { ctrlKey: true }))).toBeNull();
    expect(keyToAction(key('a', { altKey: true }))).toBeNull();
    expect(keyToAction(key('Tab'))).toBeNull();
    expect(keyToAction(key('Escape'))).toBeNull();
  });
});
