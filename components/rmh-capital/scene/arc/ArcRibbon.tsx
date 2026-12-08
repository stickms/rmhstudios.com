/**
 * The arc scene, ready to place: `<Scene name="arc">` with its still. Three-free (the scene loads lazily).
 *
 * ```tsx
 * <ArcRibbon stackId="firm-arc" current={stack.current} className="rc-scene--fill" />
 * <ArcRibbon stackId="our-businesses" current={stack.current} span={3.2} />  // rides a stack in a pinned aside
 * ```
 *
 * The station names are not drawn: put them in the page (a list beside or under the ribbon, or the stack's index).
 */
import { Scene } from '../Scene';
import { ArcStill } from './ArcStill';
import type { ArcSceneProps } from './ArcScene';

const loadArc = () => import('./ArcScene');

export interface ArcRibbonProps extends Omit<ArcSceneProps, 'sceneName'> {
  className?: string;
}

export function ArcRibbon({ className = '', stackId, current, p, distance, span }: ArcRibbonProps) {
  return (
    <Scene
      name="arc"
      className={className}
      still={<ArcStill current={current} span={span} />}
      load={loadArc}
      sceneProps={{ stackId, current, p, distance, span }}
    />
  );
}
