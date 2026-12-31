import { describe, expect, it, vi } from 'vitest';
import { applyChanges } from '../ai-core';
import { AnimController } from '../anim/controller';
import { parseAnimScript } from '../anim/parse';
import { emSize, fontFamilyFor, fontStatus, isBuiltInFont } from '../assets/fonts';
import { validateForCloud } from '../cloud';
import { interpretCommand } from '../play/commands';
import { BaseCache } from '../project/base';
import { textContent } from '../project/model';
import { maxSizeText } from '../project/paths';
import { embeddedFileFor, layoutFileFor } from '../scene/build';
import { EMPTY_SCHEME } from '../scheme/scheme';
import { validateFiles } from '../validate';

const NAMES = ['constructor', 'toString', '__proto__', 'hasOwnProperty'];

describe('files that nobody would write', () => {
  it.each(['\f', '\v', '\u00a0', '\u2003', '\ufeff'])('an animation script with %j between words ends', (blank) => {
    const script = parseAnimScript(`event${blank}A${blank}{ RunEvent B 1 }`);
    expect(script.events.get('a')?.commands).toEqual([{ t: 'run', event: 'B', start: 1 }]);
  });

  it.each(['RunEvent', 'StopEvent', 'RunEventChild', 'StopAnimation', 'StopPanelAnimations', 'SetVisible'])(
    'a script cut off after %s still runs',
    (word) => {
      const ctl = new AnimController(parseAnimScript(`event A { ${word}`), {
        base: () => undefined,
        color: () => undefined,
      });
      ctl.fire('A', 0);
      expect(() => ctl.advance(1)).not.toThrow();
    },
  );

  it.each(NAMES)('%s is a name like any other', (name) => {
    expect(parseAnimScript(`event A { ${name} Animate P Alpha 1 ${name} 0 1 }`).events.get('a')?.commands).toEqual([]);
    expect(interpretCommand(name)).toEqual({ type: 'unknown', raw: name });
    expect(interpretCommand(`select ${name}`).type).toBe('unknown');
    expect(fontFamilyFor(name)).toBe(`"${name}", Verdana, sans-serif`);
    expect(emSize(name, 115)).toBeCloseTo(100);
    expect(isBuiltInFont(name)).toBe(false);
    expect(fontStatus(name, () => false)).toBe('missing');
    expect(applyChanges({}, [{ file: name, op: 'set', path: ['a'], value: '1' }]).rejected).toHaveLength(1);
    expect(embeddedFileFor(name, name)).toBeUndefined();
    expect(typeof layoutFileFor(name)).toBe('string');
  });

  it('an animation script is no KeyValues, and the list of them is', () => {
    const issues = (path: string) =>
      validateFiles({
        scope: [path],
        readText: () => 'event A\n{\n Animate P Alpha "1" Linear 0 1\n',
        size: () => undefined,
        exists: () => true,
        scheme: EMPTY_SCHEME,
      }).length;
    expect(issues('scripts/hudanimations_tf.txt')).toBe(0);
    expect(issues('scripts/hudanimations_manifest.txt')).toBeGreaterThan(0);
  });

  it('a limit under a megabyte is said in kilobytes', () => {
    expect([maxSizeText('a.vmt'), maxSizeText('a.vtf')]).toEqual(['64 KB', '4 MB']);
    expect(validateForCloud(new Map([['materials/a.vmt', textContent('x'.repeat(70_000))]]))).toContain('64 KB');
  });

  it('a base file that cannot be had does not hold back the others', async () => {
    const paths = Array.from({ length: 30 }, (_, i) => `resource/${i}.res`);
    const file = vi.fn(async (path: string) => {
      if (path.endsWith('/1.res')) throw new Error('503');
      return new Uint8Array([65]);
    });
    const cache = new BaseCache({ manifest: async () => ({ source: {}, files: paths.map((p) => [p, 1, 'x']) }), file });
    await expect(cache.ensure(paths)).rejects.toThrow('503');
    expect(paths.filter((p) => cache.getText(p) === undefined)).toEqual(['resource/1.res']);
  });
});
