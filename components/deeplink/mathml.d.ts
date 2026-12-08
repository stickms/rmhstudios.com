/**
 * MathML Core elements for JSX. React renders them as plain elements (it has since 16), and every engine the site
 * supports draws MathML Core natively, but @types/react does not declare them. RMH Deeplink writes its equations in
 * MathML (`components/deeplink/MathBlock.tsx`), so this declares the elements it uses with the attributes it uses.
 */
import 'react';

type MathAttrs = React.HTMLAttributes<HTMLElement> & {
  display?: 'block' | 'inline';
  mathvariant?: string;
  stretchy?: 'true' | 'false';
  form?: 'prefix' | 'infix' | 'postfix';
  fence?: 'true' | 'false';
  separator?: 'true' | 'false';
  lspace?: string;
  rspace?: string;
  linethickness?: string;
  columnalign?: string;
  columnspacing?: string;
  width?: string;
};

declare module 'react' {
  // Module augmentation of React's JSX namespace.
  namespace JSX {
    interface IntrinsicElements {
      math: MathAttrs;
      mrow: MathAttrs;
      mi: MathAttrs;
      mn: MathAttrs;
      mo: MathAttrs;
      mtext: MathAttrs;
      mspace: MathAttrs;
      mfrac: MathAttrs;
      msqrt: MathAttrs;
      mroot: MathAttrs;
      msub: MathAttrs;
      msup: MathAttrs;
      msubsup: MathAttrs;
      munder: MathAttrs;
      mover: MathAttrs;
      munderover: MathAttrs;
      mtable: MathAttrs;
      mtr: MathAttrs;
      mtd: MathAttrs;
      mstyle: MathAttrs;
      semantics: MathAttrs;
      annotation: MathAttrs & { encoding?: string };
    }
  }
}
