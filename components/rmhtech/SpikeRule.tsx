/**
 * The spike rule under every page title: a 1px line with one action potential near its inline start. On first paint a
 * second spike runs once along the line (CSS only, `.ai-spike-run`); under reduced motion only the rule at rest shows.
 * Drawn in the server HTML. Decorative, so it is hidden from assistive technology.
 */
const SPIKE = 'M0 14 H8 L13 1 L18 14 H40';

export function SpikeRule({ className = '' }: { className?: string }) {
  return (
    <div className={`ai-spike ${className}`.trim()} aria-hidden="true">
      <svg className="ai-spike-rest" viewBox="0 0 40 14" preserveAspectRatio="none">
        <path d={SPIKE} />
      </svg>
      <svg className="ai-spike-run" viewBox="0 0 40 14" preserveAspectRatio="none">
        <path d={SPIKE} />
      </svg>
    </div>
  );
}

/** A framed picture: label above, print on a 1px rule with scale ticks on two edges, one source line below. */
export function PlateFigure({
  label,
  src,
  srcSet,
  alt,
  width,
  height,
  source,
  eager = false,
  className = '',
}: {
  label: string;
  src: string;
  srcSet?: string;
  alt: string;
  width: number;
  height: number;
  source: string;
  eager?: boolean;
  className?: string;
}) {
  return (
    <figure className={`ai-fig ${className}`.trim()}>
      <p className="ai-fig-label">{label}</p>
      <span className="ai-ticks-y" aria-hidden="true" />
      <span className="ai-fig-print">
        <img
          src={src}
          srcSet={srcSet}
          alt={alt}
          width={width}
          height={height}
          {...(eager ? { fetchPriority: 'high' as const } : { loading: 'lazy' as const })}
          decoding="async"
          suppressHydrationWarning
        />
      </span>
      <span className="ai-ticks-x" aria-hidden="true" />
      <figcaption className="ai-fig-src">{source}</figcaption>
    </figure>
  );
}
