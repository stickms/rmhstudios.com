/** "10" with a raised exponent, for an SVG axis label: a tspan, so it works in any face and in any `<text>`. */
export function Pow({ n }: { n: number }) {
  return (
    <>
      10
      <tspan dy="-0.45em" fontSize="0.72em">
        {n}
      </tspan>
    </>
  );
}
