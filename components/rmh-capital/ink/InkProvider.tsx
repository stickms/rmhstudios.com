/**
 * Mounted once in the layout: starts the live ink's controller after hydration. The controller decides whether ink
 * may run, loads the field chunk (three and react-three-fiber) after the first idle and only on a page that has ink
 * text, and stops it when nothing needs it. Three-free.
 */
import { useEffect } from 'react';
import { startInk } from './controller';

export function InkProvider() {
  useEffect(() => startInk(), []);
  return null;
}
