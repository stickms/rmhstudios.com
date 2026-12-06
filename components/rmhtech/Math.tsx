/**
 * Equations in native MathML (no library, no layout script): `<Eq>` wraps a
 * display equation with an accessible label, `<Mi>`/`<Mn>`/`<Mo>` keep the
 * markup short. The browser draws it; server HTML already contains it.
 */
import type { ReactNode } from 'react';

export function Eq({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="k-eq" role="group" aria-label={label}>
      <math display="block" xmlns="http://www.w3.org/1998/Math/MathML">
        <mrow>{children}</mrow>
      </math>
    </div>
  );
}

export const Mi = ({ c }: { c: string }) => <mi>{c}</mi>;
export const Mn = ({ c }: { c: string | number }) => <mn>{c}</mn>;
export const Mo = ({ c }: { c: string }) => <mo>{c}</mo>;

/** A subscripted identifier: `<Sub b="V" s="th" />` is V_th. */
export const Sub = ({ b, s }: { b: string; s: string }) => (
  <msub>
    <mi>{b}</mi>
    <mi>{s}</mi>
  </msub>
);

/** A derivative d(top)/dt as a fraction. */
export const Ddt = ({ of }: { of: ReactNode }) => (
  <mfrac>
    <mrow>
      <mi>d</mi>
      {of}
    </mrow>
    <mrow>
      <mi>d</mi>
      <mi>t</mi>
    </mrow>
  </mfrac>
);
