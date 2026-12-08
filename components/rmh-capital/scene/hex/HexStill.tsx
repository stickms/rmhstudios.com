/** The hexagon mark, flat: the still under the 3D mark, and the mark itself wherever the scene does not run. */
import { HEX_DOT_R, HEX_RING_PATH } from './hex-shape';

export interface HexStillProps {
  tone?: 'paper' | 'deep';
  className?: string;
}

export function HexStill({ tone = 'paper', className = '' }: HexStillProps) {
  return (
    <svg
      className={`rc-scene-svg rc-hex-still ${className}`.trim()}
      data-tone={tone}
      viewBox="-4 -4 108 108"
      aria-hidden="true"
      focusable="false"
    >
      <path d={HEX_RING_PATH} fillRule="evenodd" className="rc-hex-still-ring" />
      <circle cx="50" cy="50" r={HEX_DOT_R} className="rc-hex-still-dot" />
    </svg>
  );
}
