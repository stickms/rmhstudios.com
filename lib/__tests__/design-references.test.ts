import { describe, it, expect } from 'vitest';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { designUnits } from './design-units';

/**
 * Design references (SR1, stated in docs/design-sources.md, section 1).
 *
 * A redesign or a new full-screen screen names at least three references and says what it takes from each. This gate
 * makes the naming a file that has to exist.
 *
 * The design units are defined in `design-units.ts` (features, components with their own route, and the
 * `ROUTE_UNITS` alias table). Each unit needs a `REFERENCES.md` in one of its directories, `features/<name>/` or a
 * `components/<folder>/` it owns. The filename is case-sensitive: `references.md` fails with "rename to REFERENCES.md".
 *
 * A `REFERENCES.md` passes when at least three of its list items each hold an https link and each say what was taken
 * (the word "taken", "takes" or "took", in any case, in the text outside the URL), and the good items link at least
 * three distinct sites. A list item starts with `-`, `*`, `+`, `1.` or `1)`, optionally indented, so a nested list
 * under a heading item gives each nested line its own item. An item continues on indented lines that are not themselves
 * markers, also after a blank line (a loose list). A non-indented line ends the item. Sites are compared by an
 * approximation of the registrable domain: the host is lowercased, a leading `www.` and a trailing `.` are dropped, and
 * the last two labels are kept, so `www.Linear.app` and `linear.app` are one site. Fenced code blocks and HTML comments
 * are ignored, so an example in a fence does not count:
 *
 *      # References
 *
 *      - [Linear](https://linear.app/): takes the dense table rows and the quiet row hover.
 *      - [Stripe Press](https://press.stripe.com/): the type pairing is taken from its book pages.
 *      - [Bloomberg Terminal](https://www.bloomberg.com/professional/products/bloomberg-terminal/): took the
 *        number-first layout of the quote strip.
 *
 * Units that had no `REFERENCES.md` on 2026-12-08, the day this gate was added, are in
 * `design-references-baseline.json`. The list only shrinks:
 *  - a unit without a `REFERENCES.md` that is not listed fails: add the file;
 *  - a listed unit that has gained a `REFERENCES.md` fails until its name is deleted from the baseline;
 *  - a listed unit that is gone fails until its name is deleted from the baseline.
 * A `REFERENCES.md` that exists but fails the shape above always fails. The baseline cannot excuse it.
 */
const root = join(__dirname, '..', '..');
const BASELINE = 'lib/__tests__/design-references-baseline.json';
const FILE = 'REFERENCES.md';
const MIN_REFERENCES = 3;
const MIN_HOSTS = 3;

/** List items of a markdown text, each joined with its indented continuation lines. Fences and comments are dropped. */
function listItems(markdown: string): string[] {
  const text = markdown
    .replace(/<!--[\s\S]*?(?:-->|$)/g, '')
    .replace(/^ {0,3}(`{3,}|~{3,})[^\n]*\n[\s\S]*?(?:^ {0,3}\1[`~]*[ \t]*$|(?![\s\S]))/gm, '');
  const items: string[] = [];
  let open = false;
  for (const line of text.split(/\r?\n/)) {
    if (/^\s*(?:[-*+]|\d+[.)])\s/.test(line)) {
      items.push(line.trim());
      open = true;
    } else if (!line.trim()) {
      // A blank line keeps the item open: an indented line after it still continues it.
    } else if (open && /^\s/.test(line)) items[items.length - 1] += ` ${line.trim()}`;
    else open = false;
  }
  return items;
}

const urlsOf = (item: string) => item.match(/https:\/\/[^\s)>\]]+/g) ?? [];
const hostOf = (url: string) => {
  try {
    const labels = new URL(url).hostname
      .toLowerCase()
      .replace(/^www\./, '')
      .replace(/\.$/, '')
      .split('.');
    return labels.slice(-2).join('.');
  } catch {
    return '';
  }
};

/** Why a markdown text fails the shape check, or null when it passes. */
function shapeProblemOf(markdown: string): string | null {
  const good = listItems(markdown).filter((item) => {
    const urls = urlsOf(item).filter((u) => hostOf(u));
    if (urls.length === 0) return false;
    const prose = item.replace(/https?:\/\/\S+/g, ' ');
    return /\b(taken|takes|took)\b/i.test(prose);
  });
  const hosts = new Set(good.flatMap((i) => urlsOf(i).map(hostOf)).filter(Boolean));
  if (good.length < MIN_REFERENCES)
    return (
      `${good.length} usable reference(s), need ${MIN_REFERENCES}. Each is a list item ("- ", "* ", "+ ", "1. ", "1) ") ` +
      `with an https link and the word "taken", "takes" or "took" in its own words saying what it gave the design.`
    );
  if (hosts.size < MIN_HOSTS)
    return `${hosts.size} distinct host(s) among the references, need ${MIN_HOSTS}. Name three different sources.`;
  return null;
}

const exists = (rel: string) => existsSync(join(root, rel));
const UNITS = designUnits(root);
const unitNames = () => UNITS.map((u) => u.name);

/** The REFERENCES.md paths that exist for a unit, plus names that differ from REFERENCES.md only in case. */
function referenceFiles(name: string): { found: string[]; wrongCase: string[] } {
  const found: string[] = [];
  const wrongCase: string[] = [];
  for (const dir of UNITS.find((u) => u.name === name)!.dirs) {
    if (!exists(dir)) continue;
    const entries = readdirSync(join(root, dir));
    if (entries.includes(FILE)) found.push(`${dir}/${FILE}`);
    for (const e of entries) if (e !== FILE && e.toLowerCase() === FILE.toLowerCase()) wrongCase.push(`${dir}/${e}`);
  }
  return { found, wrongCase };
}

/** Where a unit's REFERENCES.md can go, from its real directories. */
const missingMessage = (name: string) =>
  `${name}: add ${FILE} in one of ${UNITS.find((u) => u.name === name)!.dirs.join(', ')}`;

const shapeProblem = (file: string) => {
  const p = shapeProblemOf(readFileSync(join(root, file), 'utf8'));
  return p && `${file}: ${p}`;
};

describe('SR1 parser', () => {
  const link = (n: number) => `[R${n}](https://host${n}.example/x)`;
  it('reads "- " items', () => {
    const md = [1, 2, 3].map((n) => `- ${link(n)}: takes the row rhythm.`).join('\n');
    expect(shapeProblemOf(md)).toBeNull();
  });
  it('reads 1./2./3. items and "1)" and "*" markers', () => {
    expect(shapeProblemOf([1, 2, 3].map((n) => `${n}. ${link(n)}: took the grid.`).join('\n'))).toBeNull();
    expect(shapeProblemOf(`1) ${link(1)} takes a.\n* ${link(2)} takes b.\n+ ${link(3)} took c.`)).toBeNull();
  });
  it('joins indented continuation lines', () => {
    const md = [1, 2, 3].map((n) => `- ${link(n)}:\n  it takes the\n  quiet hover.`).join('\n');
    expect(shapeProblemOf(md)).toBeNull();
  });
  it('ignores a fenced example and HTML comments', () => {
    const fenced = ['```md', ...[1, 2, 3].map((n) => `- ${link(n)}: takes x.`), '```'].join('\n');
    expect(shapeProblemOf(fenced)).toMatch(/0 usable/);
    const commented = `<!--\n${[1, 2, 3].map((n) => `- ${link(n)}: takes x.`).join('\n')}\n-->`;
    expect(shapeProblemOf(commented)).toMatch(/0 usable/);
    const mixed = `${fenced}\n- ${link(4)}: takes y.`;
    expect(shapeProblemOf(mixed)).toMatch(/1 usable/);
  });
  it('does not count a word that is only inside the URL', () => {
    const md = [1, 2, 3].map((n) => `- [R](https://host${n}.example/taken/takes/took)`).join('\n');
    expect(shapeProblemOf(md)).toMatch(/0 usable/);
  });
  it('starts an item on an indented marker line (nested list)', () => {
    const md = `- Sources\n${[1, 2, 3].map((n) => `  - ${link(n)}: takes a.`).join('\n')}`;
    expect(shapeProblemOf(md)).toBeNull();
  });
  it('continues an item across a blank line when the next line is indented', () => {
    const md = [1, 2, 3].map((n) => `- ${link(n)}:\n\n  it takes the hover.\n`).join('\n');
    expect(shapeProblemOf(md)).toBeNull();
    const ended = `- ${link(1)}\n\nit takes the hover.`;
    expect(shapeProblemOf(ended)).toMatch(/0 usable/);
  });
  it('compares hosts by registrable domain', () => {
    const md = ['https://www.Linear.app/a', 'https://linear.app./b', 'https://docs.linear.app/c']
      .map((u) => `- [R](${u}): takes a.`)
      .join('\n');
    expect(shapeProblemOf(md)).toMatch(/1 distinct host/);
  });
  it('needs three distinct hosts', () => {
    const md = [1, 2, 3].map((n) => `- [R](https://same.example/p${n}): takes a.`).join('\n');
    expect(shapeProblemOf(md)).toMatch(/1 distinct host/);
  });
  it('needs the link and the word on the same item', () => {
    const md = `- ${link(1)}\n- takes a thing\n- ${link(2)} takes b\n- ${link(3)} takes c`;
    expect(shapeProblemOf(md)).toMatch(/2 usable/);
  });
});

describe('SR1 — every design unit names its references', () => {
  const all = unitNames();
  const baseline: string[] = JSON.parse(readFileSync(join(root, BASELINE), 'utf8')).units;
  const files = Object.fromEntries(all.map((n) => [n, referenceFiles(n)]));
  const withFile = all.filter((n) => files[n].found.length > 0);
  const without = all.filter((n) => files[n].found.length === 0);

  it('finds the units', () => {
    expect(all.length).toBeGreaterThan(15);
    expect(all).toContain('medschools');
  });

  it('the filename is spelled REFERENCES.md', () => {
    const wrong = all.flatMap((n) => files[n].wrongCase.map((f) => `${f}: rename to ${FILE}`));
    expect(wrong).toEqual([]);
  });

  it('every REFERENCES.md names three references and what each gave', () => {
    const bad = withFile
      .flatMap((n) => files[n].found)
      .map(shapeProblem)
      .filter(Boolean);
    expect(
      bad,
      'Fix the file: it is a list of references, each with a link and what the design takes from it.',
    ).toEqual([]);
  });

  it('a unit without a REFERENCES.md is on the baseline', () => {
    const fresh = without.filter((n) => !baseline.includes(n));
    expect(
      fresh.map(missingMessage),
      `These units have no REFERENCES.md (SR1, docs/design-sources.md). Add one with three references and what each ` +
        `gave. The baseline in ${BASELINE} only shrinks.`,
    ).toEqual([]);
  });

  it('a listed unit has not gained a REFERENCES.md', () => {
    const gained = baseline.filter((n) => withFile.includes(n));
    expect(gained, `These units gained a REFERENCES.md: delete the name from ${BASELINE}`).toEqual([]);
  });

  it('a listed unit still exists', () => {
    const gone = baseline.filter((n) => !all.includes(n));
    expect(
      gone,
      `These units are gone: delete the name from ${BASELINE}. ` +
        `If the unit was renamed, the new name needs a REFERENCES.md.`,
    ).toEqual([]);
  });

  it('the baseline is sorted and has no duplicates', () => {
    expect(baseline).toEqual([...new Set(baseline)].sort());
  });
});
