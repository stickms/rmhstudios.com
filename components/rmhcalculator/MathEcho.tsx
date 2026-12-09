/**
 * MathEcho: an expression set as mathematics in STIX Two Math, from `lib/rmhcalculator/typeset.ts` (spec
 * docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.6).
 *
 * What a screen reader gets depends on where it is:
 *  - `decorative`: the echo under the expression field, which holds the same text. The whole echo is `aria-hidden`.
 *  - otherwise (the exact form, the plot legend, a shared graph's functions): the `<math>` is `aria-hidden` and a
 *    visually hidden plain-text twin carries the source string, because MathML support differs from reader to reader.
 *
 * When `typeset` cannot set the source with confidence it renders nothing, or, with `fallback`, the source as written
 * in the mono face, isolated left to right so `= 9` never reads `9 =` in Arabic.
 */
import { Fragment, useMemo, type ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { typeset, type MathNode } from '@/lib/rmhcalculator/typeset';

function render(n: MathNode): ReactNode {
  switch (n.t) {
    case 'mn':
      return <mn>{n.v}</mn>;
    case 'mi':
      return <mi>{n.v}</mi>;
    case 'mo':
      return n.fence ? (
        <mo fence="true" stretchy="false">
          {n.v}
        </mo>
      ) : (
        <mo>{n.v}</mo>
      );
    case 'mrow':
      // The keys sit on fragments: the MathML element types (components/deeplink/mathml.d.ts) take no `key`.
      return (
        <mrow>
          {n.c.map((c, i) => (
            <Fragment key={i}>{render(c)}</Fragment>
          ))}
        </mrow>
      );
    case 'mfrac':
      return (
        <mfrac>
          {render(n.n)}
          {render(n.d)}
        </mfrac>
      );
    case 'msup':
      return (
        <msup>
          {render(n.b)}
          {render(n.e)}
        </msup>
      );
    case 'msqrt':
      return <msqrt>{render(n.c)}</msqrt>;
  }
}

export function MathEcho({
  source,
  decorative = false,
  fallback = false,
  className,
}: {
  source: string;
  decorative?: boolean;
  /** Show the source in the mono face when it cannot be typeset (the default shows nothing). */
  fallback?: boolean;
  className?: string;
}) {
  const tree = useMemo(() => typeset(source), [source]);

  if (!tree) {
    if (!fallback || !source.trim()) return null;
    return (
      <bdi
        dir="ltr"
        className={cn('rmhcalc-echo rmhcalc-echo--plain', className)}
        aria-hidden={decorative || undefined}
      >
        {source}
      </bdi>
    );
  }

  const math = (
    <math dir="ltr" className={cn('rmhcalc-echo', className)} aria-hidden="true">
      {render(tree)}
    </math>
  );
  if (decorative) return math;
  return (
    <>
      {math}
      <span className="sr-only">{source}</span>
    </>
  );
}
