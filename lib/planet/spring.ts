/**
 * A spring as a stylesheet's easing, so that what the compositor moves (the names) goes with what the worker moves (the
 * globe's skin) to the pixel: both are the same equation.
 */
export function springEasing(pull: number, drag: number, seconds: number, points = 40): string {
  let [at, speed] = [0, 0];
  const out = ['0'];
  const steps = 60;
  const h = seconds / points / steps;
  for (let i = 1; i <= points; i++) {
    for (let n = 0; n < steps; n++) {
      speed += (pull * (1 - at) - drag * speed) * h;
      at += speed * h;
    }
    out.push(i === points ? '1' : at.toFixed(4));
  }
  return `linear(${out.join(', ')})`;
}
