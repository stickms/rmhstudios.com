/**
 * A paper in a citation graph, as the pure r-index rules read it (`r-index.ts`). The live researchers' numbers are
 * measured from OpenAlex counts instead (`scholar/r-index.server.ts`); this shape serves the rules' tests and the
 * worked example on the r-index page, whose papers are labelled P1, P2 and so on.
 */
export interface Paper {
  id: string;
  /** Author ids; two papers sharing one are not independent. */
  authors: readonly string[];
  year: number;
  /** Any field key: a citation from a paper with a different key is carried. */
  field: string;
  /** Ids of the papers in the same graph this one cites. */
  refs: readonly string[];
}
