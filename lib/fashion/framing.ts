/**
 * How the studio's camera frames a figure, in numbers the page around the stage can use too (the dimension lines on
 * `/rmh-fashion/studio` are drawn from them). The camera is fixed on the tallest figure so the height slider moves a
 * person against a fixed frame; `components/rmhfashion/fashion-scene.ts` places the camera from these same values.
 */
export const FOV = 26;
/** How much of the stage the figure fills. */
export const FIT = 0.86;
/** The tallest a figure can be, so the camera does not jump when height changes. */
export const FRAME_HEIGHT = 2.1;

/**
 * Where a figure of `heightM` metres stands in the stage, at the home elevation, as fractions of the stage height
 * measured from its top edge: the crown, and the floor.
 */
export function figureSpan(heightM: number): { top: number; floor: number } {
  const aim = FRAME_HEIGHT * 0.48;
  const visible = (2 * FRAME_HEIGHT * 0.52) / FIT; // metres of the figure's plane the stage shows from top to bottom
  const topEdge = aim + visible / 2;
  return { top: (topEdge - heightM) / visible, floor: topEdge / visible };
}
