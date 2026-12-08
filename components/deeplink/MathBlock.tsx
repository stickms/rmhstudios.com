/**
 * Equations, in native MathML (see mathml.d.ts). Each is a function component so a page can place it beside the prose
 * that explains it; `MathBlock` frames one as an engraved cartouche with its caption.
 */
import type { ReactNode } from 'react';
import { Scroller } from './pieces';

/**
 * `narrow` is the same equation broken into aligned rows. Both forms are in the page; the figure is a size container
 * and shows the broken one below 440px (`styles/figures.css`), so a phone reads the formula without panning it. The
 * other form is `display: none`, which also removes it from the accessibility tree.
 */
export function MathBlock({ children, caption, label, narrow }: { children: ReactNode; caption?: ReactNode; label: string; narrow?: ReactNode }) {
  return (
    <figure className="dl-eq" aria-label={label} data-narrow={narrow ? '' : undefined}>
      <Scroller className="dl-eq-body" label={label}>
        <math display="block" className="dl-eq-wide">
          {children}
        </math>
        {narrow ? (
          <math display="block" className="dl-eq-narrow">
            {narrow}
          </math>
        ) : null}
      </Scroller>
      {caption ? <figcaption className="dl-eq-caption">{caption}</figcaption> : null}
    </figure>
  );
}

const Log2 = () => (
  <msub>
    <mi>log</mi>
    <mn>2</mn>
  </msub>
);

/** Wolpaw et al. 2002: bits per selection. */
export const WolpawItr = () => (
  <mrow>
    <mi>B</mi>
    <mo>=</mo>
    <Log2 />
    <mi>N</mi>
    <mo>+</mo>
    <mi>P</mi>
    <Log2 />
    <mi>P</mi>
    <mo>+</mo>
    <mo stretchy="false">(</mo>
    <mn>1</mn>
    <mo>−</mo>
    <mi>P</mi>
    <mo stretchy="false">)</mo>
    <Log2 />
    <mrow>
      <mo>(</mo>
      <mfrac>
        <mrow>
          <mn>1</mn>
          <mo>−</mo>
          <mi>P</mi>
        </mrow>
        <mrow>
          <mi>N</mi>
          <mo>−</mo>
          <mn>1</mn>
        </mrow>
      </mfrac>
      <mo>)</mo>
    </mrow>
  </mrow>
);

/** Bits per minute from bits per selection and seconds per selection. */
export const ItrRate = () => (
  <mrow>
    <mi>R</mi>
    <mo>=</mo>
    <mfrac>
      <mrow>
        <mn>60</mn>
        <mi>B</mi>
      </mrow>
      <mi>T</mi>
    </mfrac>
    <mspace width="0.4em" />
    <mtext>bits min</mtext>
    <msup>
      <mrow />
      <mrow>
        <mo>−</mo>
        <mn>1</mn>
      </mrow>
    </msup>
  </mrow>
);

const Hat = ({ children }: { children: ReactNode }) => (
  <mover>
    {children}
    <mo>^</mo>
  </mover>
);
const Sub = ({ base, sub }: { base: ReactNode; sub: ReactNode }) => (
  <msub>
    {base}
    {sub}
  </msub>
);
const T = () => <mi>t</mi>;
const Tm1 = () => (
  <mrow>
    <mi>t</mi>
    <mo>−</mo>
    <mn>1</mn>
  </mrow>
);
const Minus = () => (
  <mrow>
    <mo>−</mo>
  </mrow>
);
const Tr = ({ children }: { children: ReactNode }) => (
  <msup>
    {children}
    <mi mathvariant="normal">T</mi>
  </msup>
);

/** The state-space model the Kalman decoder assumes. */
export const KalmanModel = () => (
  <mtable columnalign="right left">
    <mtr>
      <mtd>
        <Sub base={<mi>x</mi>} sub={<T />} />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <mi>A</mi>
          <Sub base={<mi>x</mi>} sub={<Tm1 />} />
          <mo>+</mo>
          <Sub base={<mi>w</mi>} sub={<T />} />
          <mo>,</mo>
          <mspace width="1em" />
          <Sub base={<mi>w</mi>} sub={<T />} />
          <mo>∼</mo>
          <mi mathvariant="script">N</mi>
          <mo stretchy="false">(</mo>
          <mn>0</mn>
          <mo>,</mo>
          <mi>W</mi>
          <mo stretchy="false">)</mo>
        </mrow>
      </mtd>
    </mtr>
    <mtr>
      <mtd>
        <Sub base={<mi>y</mi>} sub={<T />} />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <mi>H</mi>
          <Sub base={<mi>x</mi>} sub={<T />} />
          <mo>+</mo>
          <Sub base={<mi>q</mi>} sub={<T />} />
          <mo>,</mo>
          <mspace width="1em" />
          <Sub base={<mi>q</mi>} sub={<T />} />
          <mo>∼</mo>
          <mi mathvariant="script">N</mi>
          <mo stretchy="false">(</mo>
          <mn>0</mn>
          <mo>,</mo>
          <mi>Q</mi>
          <mo stretchy="false">)</mo>
        </mrow>
      </mtd>
    </mtr>
  </mtable>
);

const XPrior = () => (
  <msubsup>
    <Hat>
      <mi>x</mi>
    </Hat>
    <T />
    <Minus />
  </msubsup>
);
const PPrior = () => (
  <msubsup>
    <mi>P</mi>
    <T />
    <Minus />
  </msubsup>
);

/** Kalman predict and update. */
export const KalmanSteps = () => (
  <mtable columnalign="right left">
    <mtr>
      <mtd>
        <XPrior />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <mi>A</mi>
          <Sub base={<Hat><mi>x</mi></Hat>} sub={<Tm1 />} />
        </mrow>
      </mtd>
    </mtr>
    <mtr>
      <mtd>
        <PPrior />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <mi>A</mi>
          <Sub base={<mi>P</mi>} sub={<Tm1 />} />
          <Tr>
            <mi>A</mi>
          </Tr>
          <mo>+</mo>
          <mi>W</mi>
        </mrow>
      </mtd>
    </mtr>
    <mtr>
      <mtd>
        <Sub base={<mi>K</mi>} sub={<T />} />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <PPrior />
          <Tr>
            <mi>H</mi>
          </Tr>
          <msup>
            <mrow>
              <mo>(</mo>
              <mi>H</mi>
              <PPrior />
              <Tr>
                <mi>H</mi>
              </Tr>
              <mo>+</mo>
              <mi>Q</mi>
              <mo>)</mo>
            </mrow>
            <mrow>
              <mo>−</mo>
              <mn>1</mn>
            </mrow>
          </msup>
        </mrow>
      </mtd>
    </mtr>
    <mtr>
      <mtd>
        <Sub base={<Hat><mi>x</mi></Hat>} sub={<T />} />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <XPrior />
          <mo>+</mo>
          <Sub base={<mi>K</mi>} sub={<T />} />
          <mo stretchy="false">(</mo>
          <Sub base={<mi>y</mi>} sub={<T />} />
          <mo>−</mo>
          <mi>H</mi>
          <XPrior />
          <mo stretchy="false">)</mo>
        </mrow>
      </mtd>
    </mtr>
    <mtr>
      <mtd>
        <Sub base={<mi>P</mi>} sub={<T />} />
      </mtd>
      <mtd>
        <mrow>
          <mo>=</mo>
          <mo stretchy="false">(</mo>
          <mi>I</mi>
          <mo>−</mo>
          <Sub base={<mi>K</mi>} sub={<T />} />
          <mi>H</mi>
          <mo stretchy="false">)</mo>
          <PPrior />
        </mrow>
      </mtd>
    </mtr>
  </mtable>
);

/** Nyquist–Shannon sampling criterion. */
export const Nyquist = () => (
  <mrow>
    <Sub base={<mi>f</mi>} sub={<mi>s</mi>} />
    <mo>&gt;</mo>
    <mn>2</mn>
    <Sub base={<mi>f</mi>} sub={<mtext>max</mtext>} />
  </mrow>
);

/** Where a tone at f lands after sampling at fs. */
export const AliasFold = () => (
  <mrow>
    <Sub base={<mi>f</mi>} sub={<mtext>alias</mtext>} />
    <mo>=</mo>
    <mrow>
      <mo>|</mo>
      <mi>f</mi>
      <mo>−</mo>
      <Sub base={<mi>f</mi>} sub={<mi>s</mi>} />
      <mspace width="0.15em" />
      <mtext>round</mtext>
      <mo stretchy="false">(</mo>
      <mi>f</mi>
      <mo>/</mo>
      <Sub base={<mi>f</mi>} sub={<mi>s</mi>} />
      <mo stretchy="false">)</mo>
      <mo>|</mo>
    </mrow>
  </mrow>
);

/** SNR in decibels, as amplitudes and as powers. */
export const SnrDb = () => (
  <mrow>
    <Sub base={<mtext>SNR</mtext>} sub={<mtext>dB</mtext>} />
    <mo>=</mo>
    <mn>20</mn>
    <Sub base={<mi>log</mi>} sub={<mn>10</mn>} />
    <mfrac>
      <Sub base={<mi>A</mi>} sub={<mtext>signal</mtext>} />
      <Sub base={<mi>A</mi>} sub={<mtext>noise</mtext>} />
    </mfrac>
    <mo>=</mo>
    <mn>10</mn>
    <Sub base={<mi>log</mi>} sub={<mn>10</mn>} />
    <mfrac>
      <Sub base={<mi>P</mi>} sub={<mtext>signal</mtext>} />
      <Sub base={<mi>P</mi>} sub={<mtext>noise</mtext>} />
    </mfrac>
  </mrow>
);

/** Johnson–Nyquist noise of a resistance. */
export const ThermalNoise = () => (
  <mrow>
    <Sub base={<mi>v</mi>} sub={<mtext>rms</mtext>} />
    <mo>=</mo>
    <msqrt>
      <mn>4</mn>
      <Sub base={<mi>k</mi>} sub={<mi>B</mi>} />
      <mi>T</mi>
      <mi>R</mi>
      <mi mathvariant="normal">Δ</mi>
      <mi>f</mi>
    </msqrt>
  </mrow>
);

/** Ideal ADC quantisation SNR. */
export const QuantisationSnr = () => (
  <mrow>
    <Sub base={<mtext>SNR</mtext>} sub={<mtext>q</mtext>} />
    <mo>≈</mo>
    <mn>6.02</mn>
    <mi>N</mi>
    <mo>+</mo>
    <mn>1.76</mn>
    <mspace width="0.3em" />
    <mtext>dB</mtext>
  </mrow>
);

/** Quiroga et al. 2004 robust noise estimate. */
export const MedianNoise = () => (
  <mrow>
    <Sub base={<mi>σ</mi>} sub={<mi>n</mi>} />
    <mo>=</mo>
    <mtext>median</mtext>
    <mrow>
      <mo>(</mo>
      <mfrac>
        <mrow>
          <mo>|</mo>
          <mi>x</mi>
          <mo>|</mo>
        </mrow>
        <mn>0.6745</mn>
      </mfrac>
      <mo>)</mo>
    </mrow>
  </mrow>
);

/** Cosine tuning (Georgopoulos et al. 1986). */
export const CosineTuning = () => (
  <mrow>
    <Sub base={<mi>λ</mi>} sub={<mi>i</mi>} />
    <mo stretchy="false">(</mo>
    <mi mathvariant="bold">v</mi>
    <mo stretchy="false">)</mo>
    <mo>=</mo>
    <Sub base={<mi>b</mi>} sub={<mi>i</mi>} />
    <mo>+</mo>
    <Sub base={<mi>m</mi>} sub={<mi>i</mi>} />
    <mspace width="0.15em" />
    <mi mathvariant="bold">v</mi>
    <mo>·</mo>
    <Sub base={<mi mathvariant="bold">d</mi>} sub={<mi>i</mi>} />
  </mrow>
);

/** Wilson score interval. */
export const WilsonInterval = () => (
  <mrow>
    <mfrac>
      <mrow>
        <mover>
          <mi>p</mi>
          <mo>^</mo>
        </mover>
        <mo>+</mo>
        <mfrac>
          <msup>
            <mi>z</mi>
            <mn>2</mn>
          </msup>
          <mrow>
            <mn>2</mn>
            <mi>n</mi>
          </mrow>
        </mfrac>
        <mo>±</mo>
        <mi>z</mi>
        <msqrt>
          <mfrac>
            <mrow>
              <mover>
                <mi>p</mi>
                <mo>^</mo>
              </mover>
              <mo stretchy="false">(</mo>
              <mn>1</mn>
              <mo>−</mo>
              <mover>
                <mi>p</mi>
                <mo>^</mo>
              </mover>
              <mo stretchy="false">)</mo>
            </mrow>
            <mi>n</mi>
          </mfrac>
          <mo>+</mo>
          <mfrac>
            <msup>
              <mi>z</mi>
              <mn>2</mn>
            </msup>
            <mrow>
              <mn>4</mn>
              <msup>
                <mi>n</mi>
                <mn>2</mn>
              </msup>
            </mrow>
          </mfrac>
        </msqrt>
      </mrow>
      <mrow>
        <mn>1</mn>
        <mo>+</mo>
        <msup>
          <mi>z</mi>
          <mn>2</mn>
        </msup>
        <mo>/</mo>
        <mi>n</mi>
      </mrow>
    </mfrac>
  </mrow>
);

/** Binomial chance threshold (Combrisson & Jerbi 2015). */
export const ChanceThreshold = () => (
  <mrow>
    <Sub base={<mi>k</mi>} sub={<mi>α</mi>} />
    <mo>=</mo>
    <mi>min</mi>
    <mrow>
      <mo>{'{'}</mo>
      <mi>k</mi>
      <mo>:</mo>
      <munderover>
        <mo>∑</mo>
        <mrow>
          <mi>j</mi>
          <mo>=</mo>
          <mi>k</mi>
        </mrow>
        <mi>n</mi>
      </munderover>
      <mrow>
        <mo>(</mo>
        <mfrac linethickness="0">
          <mi>n</mi>
          <mi>j</mi>
        </mfrac>
        <mo>)</mo>
      </mrow>
      <msup>
        <mi>p</mi>
        <mi>j</mi>
      </msup>
      <msup>
        <mrow>
          <mo stretchy="false">(</mo>
          <mn>1</mn>
          <mo>−</mo>
          <mi>p</mi>
          <mo stretchy="false">)</mo>
        </mrow>
        <mrow>
          <mi>n</mi>
          <mo>−</mo>
          <mi>j</mi>
        </mrow>
      </msup>
      <mo>≤</mo>
      <mi>α</mi>
      <mo>{'}'}</mo>
    </mrow>
    <mo>,</mo>
    <mspace width="0.6em" />
    <mi>p</mi>
    <mo>=</mo>
    <mfrac>
      <mn>1</mn>
      <mi>c</mi>
    </mfrac>
  </mrow>
);

/** Coefficient of determination. */
export const RSquared = () => (
  <mrow>
    <msup>
      <mi>R</mi>
      <mn>2</mn>
    </msup>
    <mo>=</mo>
    <mn>1</mn>
    <mo>−</mo>
    <mfrac>
      <mrow>
        <munder>
          <mo>∑</mo>
          <mi>t</mi>
        </munder>
        <msup>
          <mrow>
            <mo stretchy="false">(</mo>
            <Sub base={<mi>x</mi>} sub={<mi>t</mi>} />
            <mo>−</mo>
            <Sub base={<Hat><mi>x</mi></Hat>} sub={<mi>t</mi>} />
            <mo stretchy="false">)</mo>
          </mrow>
          <mn>2</mn>
        </msup>
      </mrow>
      <mrow>
        <munder>
          <mo>∑</mo>
          <mi>t</mi>
        </munder>
        <msup>
          <mrow>
            <mo stretchy="false">(</mo>
            <Sub base={<mi>x</mi>} sub={<mi>t</mi>} />
            <mo>−</mo>
            <mover>
              <mi>x</mi>
              <mo>¯</mo>
            </mover>
            <mo stretchy="false">)</mo>
          </mrow>
          <mn>2</mn>
        </msup>
      </mrow>
    </mfrac>
  </mrow>
);

/** Fitts index of difficulty, Shannon formulation. */
export const FittsIndex = () => (
  <mrow>
    <mtext>ID</mtext>
    <mo>=</mo>
    <Log2 />
    <mrow>
      <mo>(</mo>
      <mfrac>
        <mi>D</mi>
        <mi>W</mi>
      </mfrac>
      <mo>+</mo>
      <mn>1</mn>
      <mo>)</mo>
    </mrow>
    <mo>,</mo>
    <mspace width="0.6em" />
    <mtext>TP</mtext>
    <mo>=</mo>
    <mfrac>
      <mtext>ID</mtext>
      <Sub base={<mi>t</mi>} sub={<mtext>acq</mtext>} />
    </mfrac>
  </mrow>
);

/** Exponentially weighted parameter update used by batch closed-loop decoder adaptation (SmoothBatch, Orsborn et al.). */
export const SmoothBatch = () => (
  <mrow>
    <Sub base={<mi>θ</mi>} sub={<mrow><mi>k</mi><mo>+</mo><mn>1</mn></mrow>} />
    <mo>=</mo>
    <mi>α</mi>
    <mspace width="0.1em" />
    <Sub base={<mi>θ</mi>} sub={<mi>k</mi>} />
    <mo>+</mo>
    <mo stretchy="false">(</mo>
    <mn>1</mn>
    <mo>−</mo>
    <mi>α</mi>
    <mo stretchy="false">)</mo>
    <mspace width="0.1em" />
    <Sub base={<Hat><mi>θ</mi></Hat>} sub={<mtext>batch</mtext>} />
  </mrow>
);

/* Broken forms of the equations that outgrow a phone. Each is an `mtable` with the continuation aligned under the
   first line's operator, so the sum still reads down the left edge. */
const Row2 = ({ lead, children }: { lead?: ReactNode; children: ReactNode }) => (
  <mtr>
    <mtd>{lead ?? <mrow />}</mtd>
    <mtd>
      <mrow>{children}</mrow>
    </mtd>
  </mtr>
);

export const WolpawItrNarrow = () => (
  <mtable columnalign="right left" columnspacing="0.3em">
    <Row2 lead={<mi>B</mi>}>
      <mo>=</mo>
      <Log2 />
      <mi>N</mi>
      <mo>+</mo>
      <mi>P</mi>
      <Log2 />
      <mi>P</mi>
    </Row2>
    <Row2>
      <mo>+</mo>
      <mo stretchy="false">(</mo>
      <mn>1</mn>
      <mo>−</mo>
      <mi>P</mi>
      <mo stretchy="false">)</mo>
      <Log2 />
      <mrow>
        <mo>(</mo>
        <mfrac>
          <mrow>
            <mn>1</mn>
            <mo>−</mo>
            <mi>P</mi>
          </mrow>
          <mrow>
            <mi>N</mi>
            <mo>−</mo>
            <mn>1</mn>
          </mrow>
        </mfrac>
        <mo>)</mo>
      </mrow>
    </Row2>
  </mtable>
);

export const SnrDbNarrow = () => (
  <mtable columnalign="right left" columnspacing="0.3em">
    <Row2 lead={<Sub base={<mtext>SNR</mtext>} sub={<mtext>dB</mtext>} />}>
      <mo>=</mo>
      <mn>20</mn>
      <Sub base={<mi>log</mi>} sub={<mn>10</mn>} />
      <mfrac>
        <Sub base={<mi>A</mi>} sub={<mtext>signal</mtext>} />
        <Sub base={<mi>A</mi>} sub={<mtext>noise</mtext>} />
      </mfrac>
    </Row2>
    <Row2>
      <mo>=</mo>
      <mn>10</mn>
      <Sub base={<mi>log</mi>} sub={<mn>10</mn>} />
      <mfrac>
        <Sub base={<mi>P</mi>} sub={<mtext>signal</mtext>} />
        <Sub base={<mi>P</mi>} sub={<mtext>noise</mtext>} />
      </mfrac>
    </Row2>
  </mtable>
);

export const ChanceThresholdNarrow = () => (
  <mtable columnalign="right left" columnspacing="0.3em">
    <Row2 lead={<Sub base={<mi>k</mi>} sub={<mi>α</mi>} />}>
      <mo>=</mo>
      <mi>min</mi>
      <mo stretchy="false">{'{'}</mo>
      <mi>k</mi>
      <mo>:</mo>
    </Row2>
    <Row2>
      <munderover>
        <mo>∑</mo>
        <mrow>
          <mi>j</mi>
          <mo>=</mo>
          <mi>k</mi>
        </mrow>
        <mi>n</mi>
      </munderover>
      <mrow>
        <mo>(</mo>
        <mfrac linethickness="0">
          <mi>n</mi>
          <mi>j</mi>
        </mfrac>
        <mo>)</mo>
      </mrow>
      <msup>
        <mi>p</mi>
        <mi>j</mi>
      </msup>
      <msup>
        <mrow>
          <mo stretchy="false">(</mo>
          <mn>1</mn>
          <mo>−</mo>
          <mi>p</mi>
          <mo stretchy="false">)</mo>
        </mrow>
        <mrow>
          <mi>n</mi>
          <mo>−</mo>
          <mi>j</mi>
        </mrow>
      </msup>
      <mo>≤</mo>
      <mi>α</mi>
      <mo stretchy="false">{'}'}</mo>
    </Row2>
    <Row2 lead={<mi>p</mi>}>
      <mo>=</mo>
      <mfrac>
        <mn>1</mn>
        <mi>c</mi>
      </mfrac>
    </Row2>
  </mtable>
);

export const KalmanModelNarrow = () => (
  <mtable columnalign="right left" columnspacing="0.3em">
    <Row2 lead={<Sub base={<mi>x</mi>} sub={<T />} />}>
      <mo>=</mo>
      <mi>A</mi>
      <Sub base={<mi>x</mi>} sub={<Tm1 />} />
      <mo>+</mo>
      <Sub base={<mi>w</mi>} sub={<T />} />
    </Row2>
    <Row2 lead={<Sub base={<mi>w</mi>} sub={<T />} />}>
      <mo>∼</mo>
      <mi mathvariant="script">N</mi>
      <mo stretchy="false">(</mo>
      <mn>0</mn>
      <mo>,</mo>
      <mi>W</mi>
      <mo stretchy="false">)</mo>
    </Row2>
    <Row2 lead={<Sub base={<mi>y</mi>} sub={<T />} />}>
      <mo>=</mo>
      <mi>H</mi>
      <Sub base={<mi>x</mi>} sub={<T />} />
      <mo>+</mo>
      <Sub base={<mi>q</mi>} sub={<T />} />
    </Row2>
    <Row2 lead={<Sub base={<mi>q</mi>} sub={<T />} />}>
      <mo>∼</mo>
      <mi mathvariant="script">N</mi>
      <mo stretchy="false">(</mo>
      <mn>0</mn>
      <mo>,</mo>
      <mi>Q</mi>
      <mo stretchy="false">)</mo>
    </Row2>
  </mtable>
);
