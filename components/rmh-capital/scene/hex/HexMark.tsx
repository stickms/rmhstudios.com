/**
 * The firm's mark in 3D, ready to place: `<Scene name="hex">` with the flat mark as its still. Three-free.
 *
 * ```tsx
 * <HexMark tone="deep" className="rc-scene--square" />            // decorative beside the wordmark
 * <HexMark tone="paper" label="RMH Capital" />                    // standing for the firm on its own
 * ```
 */
import { Scene } from '../Scene';
import { HexStill } from './HexStill';

const loadHex = () => import('./HexScene');

export interface HexMarkProps {
  tone?: 'paper' | 'deep';
  className?: string;
  /** The accessible name when the mark stands alone; leave out when it sits beside the name it repeats. */
  label?: string;
}

export function HexMark({ tone = 'paper', className = '', label }: HexMarkProps) {
  return (
    <Scene
      name="hex"
      className={`rc-scene--square ${className}`.trim()}
      still={<HexStill tone={tone} />}
      load={loadHex}
      sceneProps={{ tone }}
      label={label}
    />
  );
}
